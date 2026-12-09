//! Tauri command surface. This module is *wiring only*: it maps `#[tauri::command]`
//! entry points to `synaplan-core` functions, holds shared state, and emits chat
//! stream events. No business logic and no platform branch lives here — those
//! are in `synaplan-core` (and, for OS differences, `synaplan-core::platform`).

pub mod connect;
pub mod dictation;
pub mod files;
pub mod generation;
pub mod parrot;
pub mod projects;
pub mod research;
pub mod site;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use synaplan_core::agent::{self, AgentEvent};
pub(crate) use synaplan_core::agent_tools::{
    build_system_prompt, build_tool_policy, dispatch_tool, list_files_tool, read_file_tool,
    run_program_tool, write_file_tool, PromptContext,
};
use synaplan_core::agent_tools::{
    file_exists_in, files_written_since, prompt_today_local, snapshot_files, tool_log_line,
    tool_start_summary, tool_step_detail,
};
use synaplan_core::catalog;
use synaplan_core::config::{DesktopConfig, UiPrefs};
use synaplan_core::debuglog::DebugLog;
use synaplan_core::filesystem::{FilesystemPolicy, FsPolicyError};
use synaplan_core::install::{self, InstallError, InstallPreview};
use synaplan_core::messages::{self, ChatError, ChatMessage, ModelInfo};
use synaplan_core::pairing::{self, PairError};
use synaplan_core::platform::app_dirs::AppDirs;
use synaplan_core::platform::doctor;
use synaplan_core::platform::secret_store::SecretStore;
use synaplan_core::poll::PollStatus;
use synaplan_core::skills::{self, Skill, SkillSource};
use synaplan_core::speed::{SpeedBook, SpeedFigures, SpeedMeter, SpeedSample};
use synaplan_core::sse::ChatEvent;
use synaplan_core::steps::{StepTracker, StreamSignal, TurnStep};
use synaplan_core::{hostname, url as core_url};
use tauri::{AppHandle, Emitter, Manager, State};

/// Process-wide state shared by every command.
pub struct AppState {
    pub app_dirs: AppDirs,
    pub secret: Arc<dyn SecretStore>,
    /// Set to true by `cancel_chat` to stop an in-flight streaming turn.
    pub cancel: Arc<AtomicBool>,
    /// Bumped at the start of every turn and on cancel so late events from an
    /// obsolete stream are dropped instead of landing in the next view.
    pub turn_gen: Arc<AtomicU64>,
    pub poll_stop: Arc<AtomicBool>,
    pub poll_running: Arc<AtomicBool>,
    pub poll_status: Arc<Mutex<PollStatus>>,
    /// Opt-in "what did the app do" log (Settings → Debugging).
    pub debug_log: DebugLog,
    /// The connect-from-the-browser attempt that is waiting, if any.
    pub connect: synaplan_core::connect::Attempts,
    /// `runtime/` directory that holds the Python shipped with this app.
    /// Filled in `setup` once the resource path is known. `None` in a dev
    /// build that has not downloaded it; discovery then uses a system Python.
    pub bundled_runtime: Mutex<Option<PathBuf>>,
}

impl AppState {
    /// The included-Python directory, if this build has one.
    pub(crate) fn bundled_root(&self) -> Option<PathBuf> {
        self.bundled_runtime
            .lock()
            .ok()
            .and_then(|slot| slot.clone())
    }
}

/// A serialisable error the frontend maps to a localized message by `code`.
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }

    fn not_paired() -> Self {
        Self::new("not_paired", "This computer is not paired yet.")
    }

    /// Another way in was asked for, or everything was cancelled, before
    /// this one was done. Nothing it got is kept.
    pub(crate) fn superseded() -> Self {
        Self::new(
            "connect_superseded",
            "This connect attempt was given up on before it was done.",
        )
    }
}

impl From<PairError> for CommandError {
    fn from(e: PairError) -> Self {
        CommandError::new(e.code(), e.to_string())
    }
}

impl From<ChatError> for CommandError {
    fn from(e: ChatError) -> Self {
        CommandError::new(e.code(), e.to_string())
    }
}

impl From<synaplan_core::platform::secret_store::SecretStoreError> for CommandError {
    fn from(e: synaplan_core::platform::secret_store::SecretStoreError) -> Self {
        use synaplan_core::platform::secret_store::SecretStoreError as E;
        let code = match e {
            E::Unavailable => "secret_store_unavailable",
            _ => "secret_store",
        };
        CommandError::new(code, e.to_string())
    }
}

impl From<synaplan_core::config::ConfigError> for CommandError {
    fn from(e: synaplan_core::config::ConfigError) -> Self {
        CommandError::new("config", e.to_string())
    }
}

impl From<FsPolicyError> for CommandError {
    fn from(e: FsPolicyError) -> Self {
        CommandError::new("filesystem", e.to_string())
    }
}

impl From<InstallError> for CommandError {
    fn from(e: InstallError) -> Self {
        CommandError::new(e.code(), e.to_string())
    }
}

/// The paired/unpaired status the UI renders on start.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusDto {
    pub paired: bool,
    pub api_base_url: Option<String>,
    /// Last server address, kept after disconnect so the pairing form can pre-fill it.
    pub last_api_base_url: Option<String>,
    /// The address the browser was last sent to for "Connect this computer".
    pub last_connect_url: Option<String>,
    pub device_id: Option<i64>,
    pub account: Option<String>,
    pub key_backend: String,
    pub key_is_plaintext: bool,
}

pub(crate) fn status_of(state: &AppState) -> Result<StatusDto, CommandError> {
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    let has_key = state.secret.get().unwrap_or(None).is_some();
    let last_api_base_url = cfg.last_api_base_url.clone().or(cfg.api_base_url.clone());
    Ok(StatusDto {
        paired: cfg.is_paired() && has_key,
        api_base_url: cfg.api_base_url,
        last_api_base_url,
        last_connect_url: cfg.connect_url,
        device_id: cfg.device_id,
        account: cfg.account,
        key_backend: state.secret.backend_name().to_string(),
        key_is_plaintext: state.secret.is_plaintext(),
    })
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> Result<StatusDto, CommandError> {
    status_of(&state)
}

#[tauri::command]
pub fn default_device_name() -> String {
    let raw = gethostname::gethostname().to_string_lossy().to_string();
    hostname::sanitize_device_name(&raw)
}

#[tauri::command]
pub fn validate_base_url(url: String) -> Result<String, CommandError> {
    core_url::validate_base_url(&url).map_err(|e| CommandError::new("invalid_url", e.to_string()))
}

#[tauri::command]
pub async fn pair(
    app: AppHandle,
    state: State<'_, AppState>,
    base_url: String,
    code: String,
    device_name: String,
) -> Result<StatusDto, CommandError> {
    let base = core_url::validate_base_url(&base_url)
        .map_err(|e| CommandError::new("invalid_url", e.to_string()))?;
    let device_name = hostname::sanitize_device_name(&device_name);

    // Named before the server is asked: a browser attempt that still waits
    // is over, and this code keeps its key only while nothing replaced it.
    let way_in = state.connect.begin_direct();
    let paired = pairing::pair(&base, code.trim(), &device_name)
        .await
        .map_err(CommandError::from);
    state
        .connect
        .finish_direct(&way_in, || {
            paired.and_then(|device| remember_pairing(&app, &state, device, None))
        })
        .unwrap_or_else(|| Err(CommandError::superseded()))
}

/// Keep what a pairing returned: the key in the OS secret store, the address
/// and the device in the config file. Starts the check-in loop.
///
/// `connect_url` is the address the browser was sent to when the pairing came
/// from "Connect this computer", and `None` for a typed code, whose address
/// may be the API's own.
pub(crate) fn remember_pairing(
    app: &AppHandle,
    state: &AppState,
    device: pairing::PairedDevice,
    connect_url: Option<String>,
) -> Result<StatusDto, CommandError> {
    state.secret.set(&device.key)?;
    let mut cfg = DesktopConfig::load(&state.app_dirs.config_file()).unwrap_or_default();
    cfg.api_base_url = Some(device.api_base_url);
    cfg.connect_url = connect_url;
    cfg.device_id = device.device_id;
    cfg.account = device.account;
    cfg.save(&state.app_dirs.config_file())?;
    let _ = state.project_store().clear_assistant_bindings();

    let status = status_of(state)?;
    crate::poll_loop::start_if_paired(app);
    Ok(status)
}

/// Recovery / dev path: store a scoped key pasted by the user after verifying it
/// works against the instance. No device row is created server-side.
#[tauri::command]
pub async fn pair_with_key(
    app: AppHandle,
    state: State<'_, AppState>,
    base_url: String,
    key: String,
) -> Result<StatusDto, CommandError> {
    let base = core_url::validate_base_url(&base_url)
        .map_err(|e| CommandError::new("invalid_url", e.to_string()))?;
    let key = key.trim().to_string();
    if key.is_empty() {
        return Err(CommandError::new("invalid_key", "Enter a scoped API key."));
    }

    let way_in = state.connect.begin_direct();
    let verified = pairing::verify_key(&base, &key)
        .await
        .map_err(CommandError::from);
    state
        .connect
        .finish_direct(&way_in, || {
            verified.and_then(|()| remember_key(&app, &state, base, &key))
        })
        .unwrap_or_else(|| Err(CommandError::superseded()))
}

/// Keep a pasted key and the address it was checked against. The server has
/// no device for it. Starts the check-in loop.
fn remember_key(
    app: &AppHandle,
    state: &AppState,
    base: String,
    key: &str,
) -> Result<StatusDto, CommandError> {
    state.secret.set(key)?;
    let mut cfg = DesktopConfig::load(&state.app_dirs.config_file()).unwrap_or_default();
    cfg.api_base_url = Some(base);
    cfg.connect_url = None;
    cfg.device_id = None;
    cfg.account = None;
    cfg.save(&state.app_dirs.config_file())?;
    let _ = state.project_store().clear_assistant_bindings();

    let status = status_of(state)?;
    crate::poll_loop::start_if_paired(app);
    Ok(status)
}

#[tauri::command]
pub fn sign_out(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError> {
    // A way in that is still under way must not keep a key after this.
    state.connect.cancel(None);
    crate::poll_loop::stop(&app);
    let _ = state.project_store().clear_assistant_bindings();
    state.secret.delete()?;
    DesktopConfig::forget_pairing(&state.app_dirs.config_file())?;
    Ok(())
}

#[tauri::command]
pub async fn list_models(state: State<'_, AppState>) -> Result<Vec<ModelInfo>, CommandError> {
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    let base = cfg.api_base_url.ok_or_else(CommandError::not_paired)?;
    let key = state.secret.get()?.ok_or_else(CommandError::not_paired)?;
    Ok(messages::list_models(&base, &key).await?)
}

/// Stop an in-flight streaming chat turn (the Stop button).
#[tauri::command]
pub fn cancel_chat(state: State<'_, AppState>) {
    state.cancel.store(true, Ordering::Relaxed);
    state.turn_gen.fetch_add(1, Ordering::SeqCst);
}

/// Open an http(s) URL in the user's default browser (used for "Learn more"
/// documentation links). Only web links are allowed.
#[tauri::command]
pub fn open_url(url: String) -> Result<(), CommandError> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(CommandError::new(
            "invalid_url",
            "Only http(s) links can be opened.",
        ));
    }
    open::that(&url).map_err(|e| CommandError::new("open_failed", e.to_string()))
}

/// Open a local file or folder with its default application (e.g. an artifact
/// card). A missing path is a named error so a click never fails silently.
#[tauri::command]
pub fn open_path(path: String) -> Result<(), CommandError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(CommandError::new(
            "path_missing",
            "There is nothing to open.",
        ));
    }
    if !std::path::Path::new(trimmed).exists() {
        return Err(CommandError::new(
            "path_missing",
            "That file no longer exists on this computer.",
        ));
    }
    open::that(trimmed).map_err(|e| CommandError::new("open_failed", e.to_string()))
}

/// Reveal a local folder/file in the OS file manager (e.g. the out-box). A file
/// is highlighted inside its folder; a folder is opened. A missing path is a
/// named error so "Show in folder" never fails silently.
#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), CommandError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(CommandError::new(
            "path_missing",
            "There is no location to show.",
        ));
    }
    match synaplan_core::platform::reveal::reveal(std::path::Path::new(trimmed)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(CommandError::new(
            "path_missing",
            "That location no longer exists on this computer.",
        )),
        Err(e) => Err(CommandError::new("open_failed", e.to_string())),
    }
}

/// The filesystem allowlist as shown on the "This computer" screen.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesystemPolicyDto {
    pub read: Vec<String>,
    pub outbox: String,
    pub deny: Vec<String>,
    pub max_file_bytes: u64,
}

impl AppState {
    fn filesystem_policy_path(&self) -> std::path::PathBuf {
        self.app_dirs.config_dir.join("filesystem.toml")
    }

    pub(crate) fn load_policy(&self) -> Result<FilesystemPolicy, CommandError> {
        let mut policy = FilesystemPolicy::load(&self.filesystem_policy_path())?;
        policy.ensure_outbox(&self.app_dirs.outbox_dir);
        policy.save(&self.filesystem_policy_path())?;
        Ok(policy)
    }

    fn policy_dto(&self, policy: FilesystemPolicy) -> FilesystemPolicyDto {
        FilesystemPolicyDto {
            read: policy.read,
            outbox: self.app_dirs.outbox_dir.to_string_lossy().to_string(),
            deny: policy.deny,
            max_file_bytes: policy.max_file_bytes,
        }
    }
}

#[tauri::command]
pub fn get_filesystem_policy(
    state: State<'_, AppState>,
) -> Result<FilesystemPolicyDto, CommandError> {
    let policy = state.load_policy()?;
    Ok(state.policy_dto(policy))
}

#[tauri::command]
pub fn add_read_folder(
    state: State<'_, AppState>,
    path: String,
) -> Result<FilesystemPolicyDto, CommandError> {
    let mut policy = state.load_policy()?;
    policy.add_read(path.trim())?;
    policy.save(&state.filesystem_policy_path())?;
    Ok(state.policy_dto(policy))
}

#[tauri::command]
pub fn remove_read_folder(
    state: State<'_, AppState>,
    path: String,
) -> Result<FilesystemPolicyDto, CommandError> {
    let mut policy = state.load_policy()?;
    policy.remove_read(&path);
    policy.save(&state.filesystem_policy_path())?;
    Ok(state.policy_dto(policy))
}

pub(crate) fn listed_skills(state: &AppState) -> Vec<Skill> {
    let mut skills = skills::load_skills(&state.app_dirs.skills_dir);
    let cfg = DesktopConfig::load(&state.app_dirs.config_file()).unwrap_or_default();
    let imports: Vec<String> = skills
        .iter()
        .flat_map(|s| s.python_imports.iter().cloned())
        .collect();
    let bundled = state.bundled_root();
    let snapshot = doctor::runtime_snapshot(&cfg.tools, &imports, bundled.as_deref());
    skills::apply_runtime_blocks(&mut skills, &snapshot);
    skills
}

#[tauri::command]
pub fn list_skills(state: State<'_, AppState>) -> Vec<Skill> {
    listed_skills(&state)
}

/// Probe the local tools skills rely on (Python/Node/LibreOffice). Runs on a
/// blocking thread because it spawns short `--version` subprocesses.
#[tauri::command]
pub async fn run_doctor(
    state: State<'_, AppState>,
) -> Result<Vec<synaplan_core::platform::doctor::Tool>, CommandError> {
    let tools = DesktopConfig::load(&state.app_dirs.config_file())
        .map(|cfg| cfg.tools)
        .unwrap_or_default();
    let bundled = state.bundled_root();
    let found = tauri::async_runtime::spawn_blocking(move || {
        doctor::detect_all_with(&tools, bundled.as_deref())
    })
    .await
    .unwrap_or_default();
    Ok(found)
}

#[tauri::command]
pub fn set_skill_enabled(
    state: State<'_, AppState>,
    name: String,
    enabled: bool,
) -> Result<Vec<Skill>, CommandError> {
    skills::set_enabled(&state.app_dirs.skills_dir, &name, enabled)
        .map_err(|e| CommandError::new("skills", e.to_string()))?;
    state
        .debug_log
        .log("skills", &format!("{name} enabled={enabled}"));
    Ok(listed_skills(&state))
}

#[tauri::command]
pub fn set_skill_unattended(
    state: State<'_, AppState>,
    name: String,
    allow: bool,
) -> Result<Vec<Skill>, CommandError> {
    skills::set_allow_unattended(&state.app_dirs.skills_dir, &name, allow)
        .map_err(|e| CommandError::new("skills", e.to_string()))?;
    Ok(listed_skills(&state))
}

#[tauri::command]
pub fn preview_skill_folder(folder: String) -> Result<InstallPreview, CommandError> {
    Ok(install::preview_folder(Path::new(folder.trim()))?)
}

#[tauri::command]
pub fn preview_skill_zip(zip_path: String) -> Result<InstallPreview, CommandError> {
    Ok(install::preview_zip(Path::new(zip_path.trim()))?)
}

#[tauri::command]
pub async fn preview_skill_url(
    state: State<'_, AppState>,
    url: String,
) -> Result<InstallPreview, CommandError> {
    Ok(install::preview_url(url.trim(), &state.app_dirs.skills_dir).await?)
}

#[tauri::command]
pub fn install_skill_from_folder(
    state: State<'_, AppState>,
    folder: String,
) -> Result<Vec<Skill>, CommandError> {
    let name = install::install_folder(
        Path::new(folder.trim()),
        &state.app_dirs.skills_dir,
        SkillSource::Folder,
        None,
        None,
    )?;
    install::strip_quarantine(&state.app_dirs.skills_dir.join(&name));
    Ok(listed_skills(&state))
}

#[tauri::command]
pub fn install_skill_from_zip(
    state: State<'_, AppState>,
    zip_path: String,
) -> Result<Vec<Skill>, CommandError> {
    let name = install::install_zip(
        Path::new(zip_path.trim()),
        &state.app_dirs.skills_dir,
        SkillSource::Zip,
        None,
        None,
        None,
    )?;
    install::strip_quarantine(&state.app_dirs.skills_dir.join(&name));
    Ok(listed_skills(&state))
}

#[tauri::command]
pub async fn install_skill_from_url(
    state: State<'_, AppState>,
    url: String,
    cache_path: Option<String>,
) -> Result<Vec<Skill>, CommandError> {
    let name = if let Some(cache) = cache_path.filter(|s| !s.is_empty()) {
        install::install_cached_zip(
            Path::new(&cache),
            &state.app_dirs.skills_dir,
            Some(url.trim()),
            None,
        )?
    } else {
        install::install_url(url.trim(), &state.app_dirs.skills_dir).await?
    };
    install::strip_quarantine(&state.app_dirs.skills_dir.join(&name));
    Ok(listed_skills(&state))
}

#[tauri::command]
pub fn remove_skill(state: State<'_, AppState>, name: String) -> Result<Vec<Skill>, CommandError> {
    install::remove_skill(&state.app_dirs.skills_dir, name.trim())?;
    state
        .debug_log
        .log("skills", &format!("{} removed", name.trim()));
    Ok(listed_skills(&state))
}

#[tauri::command]
pub fn skills_dir(state: State<'_, AppState>) -> String {
    state.app_dirs.skills_dir.to_string_lossy().to_string()
}

/// The payload for a `chat://error` event.
#[derive(Debug, Clone, Serialize)]
struct StreamError {
    code: String,
    message: String,
}

/// Tell the window the steps of the running turn, in order (`turn://step`).
fn emit_steps(app: &AppHandle, steps: Vec<TurnStep>) {
    for step in steps {
        let _ = app.emit("turn://step", step);
    }
}

/// Pass on what a stream says besides text. The words of the thinking go to
/// the window as they arrive (`turn://thinking`) and are kept nowhere.
fn emit_signal(app: &AppHandle, tracker: &mut StepTracker, signal: StreamSignal) {
    if let StreamSignal::ThinkingText(text) = &signal {
        let _ = app.emit("turn://thinking", text);
    }
    emit_steps(app, tracker.on_signal(&signal));
}

/// Stream one assistant turn inside `project_id`, emitting `chat://token`,
/// `turn://step`, `chat://done`, and `chat://error` events. The body model is always the
/// project's Chat model (C15); the send is refused when none is set. On 401
/// the stored key + config are wiped so the UI returns to the pairing screen.
#[tauri::command]
pub async fn send_chat(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    messages: Vec<ChatMessage>,
    assistant_id: Option<i64>,
) -> Result<(), CommandError> {
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    let base = cfg.api_base_url.ok_or_else(CommandError::not_paired)?;
    let key = state.secret.get()?.ok_or_else(CommandError::not_paired)?;
    let project = state.project_store().get_project(&project_id)?;
    let mut ctx = projects::turn_context_for(&project, assistant_id)?;
    let web_search = project.web_search;
    let tools: Option<Vec<serde_json::Value>> = web_search.then(|| {
        agent::web_server_tools()
            .into_iter()
            .map(|t| t.to_declaration())
            .collect()
    });

    // The turn starts before the first wait, so a Stop that comes while it is
    // prepared is a Stop of this turn and is not cleared by its own start.
    let turn = state.begin_turn();
    // A catalog miss keeps the turn going at the unknown budget (8,192) and
    // without a thinking level: a level is sent only when the catalog lists it.
    // Stop ends the lookup too: a workspace that stalls here must not hold
    // the turn.
    let catalog = catalog::fetch_catalog_unless_cancelled(&base, &key, &state.cancel)
        .await
        .and_then(Result::ok);
    let advertised = catalog
        .as_ref()
        .and_then(|catalog| catalog.max_output_for(&project.models.chat));
    let max_tokens = messages::plain_chat_max_tokens(advertised);
    ctx.effort = catalog.as_ref().and_then(|catalog| {
        catalog.effort_for(&project.models.chat, project.thinking_effort.as_deref())
    });
    if !turn.is_live() {
        state.debug_log.log(
            "chat",
            &format!("turn stopped before it was sent project={project_id}"),
        );
        return Ok(());
    }

    state.debug_log.log(
        "chat",
        &format!(
            "turn start project={project_id} model={} assistant={} web={web_search} effort={} max={max_tokens} messages={}",
            ctx.model.as_deref().unwrap_or("-"),
            ctx.agent_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "-".into()),
            ctx.effort.as_deref().unwrap_or("-"),
            messages.len()
        ),
    );

    let emitter = app.clone();
    let turn_for_emit = turn.clone();
    let mut tracker = StepTracker::new();
    emit_steps(&app, tracker.begin());
    // How fast this model answers here. A turn with web search is slower for
    // another reason than the model, so it is not measured at all.
    let mut meter = SpeedMeter::start(Instant::now());
    if web_search {
        meter.discount();
    }
    let meter_in_stream = &mut meter;
    let result = messages::stream_chat(
        &base,
        &key,
        &ctx,
        &messages,
        max_tokens,
        tools.as_deref(),
        &state.cancel,
        // stream_chat surfaces provider/SSE errors as Err (handled below).
        move |event| {
            if !turn_for_emit.is_live() {
                return;
            }
            match event {
                ChatEvent::Token(text) => {
                    meter_in_stream.on_text(&text, Instant::now());
                    emit_steps(&emitter, tracker.on_text(&text));
                    let _ = emitter.emit("chat://token", text);
                }
                ChatEvent::Signal(signal) => {
                    // Thinking, or a call by the workspace: not the model's
                    // plain speed.
                    meter_in_stream.discount();
                    emit_signal(&emitter, &mut tracker, signal);
                }
                ChatEvent::Truncated => {
                    let _ = emitter.emit("chat://truncated", ());
                }
                ChatEvent::Done | ChatEvent::Error(_) => {
                    let _ = emitter.emit("chat://done", ());
                }
            }
        },
    )
    .await;

    if let Err(err) = result {
        // A chat 401 is ambiguous: the desktop key could be revoked, OR the
        // gateway's upstream provider rejected the request with a valid key.
        // Only wipe local credentials when the desktop key itself no longer
        // authenticates (re-checked against /v1/models). A 403 (gateway
        // disabled / scope) is never a wipe.
        let (code, message) = classify_turn_error(&app, &state, &base, &key, err).await;
        state.debug_log.log(
            "chat",
            &format!("turn error code={code} message=\"{message}\""),
        );
        if turn.is_live() {
            let _ = app.emit(
                "chat://error",
                StreamError {
                    code: code.clone(),
                    message: message.clone(),
                },
            );
        }
        return Err(CommandError::new(&code, message));
    }

    // A stopped turn says nothing about speed: it ended when the person chose.
    if turn.is_live() {
        if let Some(sample) = meter.finish() {
            state.record_speed(&project.models.chat, sample);
        }
    }
    state
        .debug_log
        .log("chat", &format!("turn done project={project_id}"));
    Ok(())
}

impl AppState {
    /// Keep one measured turn. The file is rewritten whole; a write that
    /// fails loses that one measurement and nothing else.
    fn record_speed(&self, model: &str, sample: SpeedSample) {
        let path = self.app_dirs.speed_file();
        let mut book = SpeedBook::load(&path);
        book.record(model, sample);
        if let Err(err) = book.save(&path) {
            self.debug_log
                .log("speed", &format!("not saved: {}", err.kind()));
        }
    }
}

/// How fast each model answered on this computer, by catalog key. A model
/// that has no counted turn yet is not in the list.
#[tauri::command]
pub fn get_model_speed(state: State<'_, AppState>) -> BTreeMap<String, SpeedFigures> {
    SpeedBook::load(&state.app_dirs.speed_file()).figures()
}

/// Map a turn error to `(code, message)`, wiping credentials only on a genuine
/// revoked-key 401 (re-verified against `/v1/models`). Shared by chat + agent.
pub(crate) async fn classify_turn_error(
    app: &AppHandle,
    state: &AppState,
    base: &str,
    key: &str,
    err: ChatError,
) -> (String, String) {
    if matches!(err, ChatError::Unauthorized) {
        if state.wipe_if_key_revoked(app, base, key).await {
            ("unauthorized".to_string(), err.to_string())
        } else {
            ("server".to_string(), err.to_string())
        }
    } else {
        (err.code().to_string(), err.to_string())
    }
}

/// Identifies one streaming turn so events from a cancelled or superseded
/// turn are not emitted into the next view.
#[derive(Clone)]
struct TurnGuard {
    gen: Arc<AtomicU64>,
    mine: u64,
}

impl TurnGuard {
    fn is_live(&self) -> bool {
        self.gen.load(Ordering::Relaxed) == self.mine
    }
}

impl AppState {
    fn begin_turn(&self) -> TurnGuard {
        let mine = self.turn_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.cancel.store(false, Ordering::SeqCst);
        TurnGuard {
            gen: self.turn_gen.clone(),
            mine,
        }
    }

    fn execution_consent_path(&self) -> PathBuf {
        self.app_dirs.config_dir.join("execution-consent")
    }

    pub(crate) fn has_execution_consent(&self) -> bool {
        self.execution_consent_path().exists()
    }
}

/// Whether the user has granted this install permission to run installed skills.
#[tauri::command]
pub fn get_execution_consent(state: State<'_, AppState>) -> bool {
    state.execution_consent_path().exists()
}

/// Grant execution consent (after the first-run confirmation dialog). Persisted
/// as a marker file so it is asked only once per install.
#[tauri::command]
pub fn set_execution_consent(state: State<'_, AppState>) -> Result<(), CommandError> {
    std::fs::create_dir_all(&state.app_dirs.config_dir)
        .map_err(|e| CommandError::new("consent", e.to_string()))?;
    std::fs::write(state.execution_consent_path(), b"1")
        .map_err(|e| CommandError::new("consent", e.to_string()))?;
    Ok(())
}

/// The payload for the `agent://*` events the run activity UI renders.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentToolEvent {
    phase: String,
    name: String,
    summary: String,
    ok: bool,
    artifact: Option<String>,
}

/// The window's local day and IANA zone; validated in `prompt_today_local`.
#[derive(Debug, Deserialize)]
pub struct LocalDay {
    today: String,
    timezone: String,
}

/// Run one agentic turn with the skill tools (Read/Write/Bash). Emits
/// `agent://text`, `turn://step`, `agent://done`, `agent://error`, and for one
/// more release `agent://tool`, which the window no longer reads. Programs are
/// only offered to the model when `allow_exec` is true (execution consent given).
#[tauri::command]
pub async fn send_agent_chat(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    messages: Vec<ChatMessage>,
    allow_exec: bool,
    assistant_id: Option<i64>,
    local_day: Option<LocalDay>,
) -> Result<(), CommandError> {
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    let base = cfg.api_base_url.ok_or_else(CommandError::not_paired)?;
    let key = state.secret.get()?.ok_or_else(CommandError::not_paired)?;
    let store = state.project_store();
    let project = store.get_project(&project_id)?;
    let mut ctx = projects::turn_context_for(&project, assistant_id)?;

    // The turn starts before the first wait, so a Stop that comes while it is
    // prepared is a Stop of this turn and is not cleared by its own start.
    let turn = state.begin_turn();

    // The catalog is asked only when the project has a level: it alone says
    // whether the Chat model takes it. Without an answer no level is sent.
    // Stop ends the lookup too.
    if let Some(wanted) = project.thinking_effort.as_deref() {
        ctx.effort = catalog::fetch_catalog_unless_cancelled(&base, &key, &state.cancel)
            .await
            .and_then(Result::ok)
            .and_then(|catalog| catalog.effort_for(&project.models.chat, Some(wanted)));
    }

    // The project's `out/` is the write root and artifact folder for this turn
    // (never the computer-level outbox, which web-queued jobs keep using).
    store.create_dirs(&project)?;
    let mut fs_policy = state.load_policy()?;
    let skills_dir = state.app_dirs.skills_dir.clone();
    let outbox = store.out_dir(&project);
    fs_policy.ensure_outbox(&outbox);
    // The project's own folder is readable for this project's turns: a file the
    // person drops next to `notes/` and `out/` is meant for this project. Writes
    // still only go to `out/`.
    if let Ok(project_dir) = store.contained_project_dir(&project) {
        let dir = project_dir.to_string_lossy().to_string();
        if !fs_policy.read.contains(&dir) {
            fs_policy.read.push(dir);
        }
    }
    let mut loaded = skills::load_skills(&skills_dir);
    let imports: Vec<String> = loaded
        .iter()
        .flat_map(|s| s.python_imports.iter().cloned())
        .collect();
    let bundled = state.bundled_root();
    let snapshot = doctor::runtime_snapshot(&cfg.tools, &imports, bundled.as_deref());
    skills::apply_runtime_blocks(&mut loaded, &snapshot);
    // Only the skills this project enabled — a project narrows the computer's set.
    let enabled: Vec<Skill> = skills::project_overlay(loaded, &project.enabled_skills);

    // Interpreter allowlist (blocking discovery on a worker thread).
    let tools_cfg = cfg.tools.clone();
    let bundled = state.bundled_root();
    let programs = tauri::async_runtime::spawn_blocking(move || {
        doctor::allowlisted_programs_with(&tools_cfg, bundled.as_deref())
    })
    .await
    .unwrap_or_default();
    let allow_exec =
        allow_exec && state.has_execution_consent() && !programs.is_empty() && !enabled.is_empty();

    let policy = build_tool_policy(&fs_policy, &skills_dir, &outbox, programs)
        .map_err(|e| CommandError::new("filesystem", e))?;

    let (today, timezone) = prompt_today_local(
        local_day.as_ref().map(|d| d.today.as_str()),
        local_day.as_ref().map(|d| d.timezone.as_str()),
    );
    let system = build_system_prompt(
        &enabled,
        &skills_dir,
        &outbox,
        &fs_policy.read,
        &PromptContext {
            allow_exec,
            web: project.web_search,
            knowledge: !project.knowledge_folder.is_empty(),
            today: &today,
            timezone: &timezone,
        },
    );
    let mut tools = vec![list_files_tool(), read_file_tool(), write_file_tool()];
    if allow_exec {
        tools.push(run_program_tool());
    }
    if project.web_search {
        tools.extend(agent::web_server_tools());
    }

    let log = &state.debug_log;
    log.log(
        "agent",
        &format!(
            "turn start project={} model={} assistant={} effort={} skills=[{}] exec={} web={} messages={}",
            project.id,
            ctx.model.as_deref().unwrap_or("-"),
            ctx.agent_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "-".into()),
            ctx.effort.as_deref().unwrap_or("-"),
            enabled
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(","),
            allow_exec,
            project.web_search,
            messages.len()
        ),
    );

    let msgs: Vec<Value> = messages
        .iter()
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect();

    // Stop came while the turn was prepared: nothing is asked, nothing runs.
    if !turn.is_live() {
        log.log(
            "agent",
            &format!("turn stopped before it was sent project={}", project.id),
        );
        return Ok(());
    }

    let emitter = app.clone();
    let outbox_for_dispatch = outbox.clone();
    let turn_for_emit = turn.clone();
    let before_out = snapshot_files(&outbox);
    let mut tracker = StepTracker::new();
    emit_steps(&app, tracker.begin());
    let result = agent::run_agent_turn(
        &base,
        &key,
        &ctx,
        &system,
        msgs,
        &tools,
        &state.cancel,
        |name: &str| file_exists_in(&outbox, &fs_policy.read, name),
        |name, input| {
            log.log("tool", &format!("start {}", tool_log_line(name, input)));
            let result = dispatch_tool(&policy, &outbox_for_dispatch, name, input);
            log.log(
                "tool",
                &format!(
                    "end {name} ok={} summary=\"{}\"{}",
                    !result.is_error,
                    result.summary,
                    result
                        .artifact
                        .as_deref()
                        .map(|a| format!(" artifact={a}"))
                        .unwrap_or_default()
                ),
            );
            result
        },
        |event| {
            if let AgentEvent::Text(text) = &event {
                log.log("agent", &format!("text chars={}", text.chars().count()));
            }
            if turn_for_emit.is_live() {
                emit_agent_event(&emitter, &mut tracker, event);
            }
        },
    )
    .await;

    if result.is_ok() {
        // New *and* rewritten files: a rerun that overwrites report.docx must
        // reach the workspace copy too.
        let written: Vec<PathBuf> = files_written_since(&before_out, &outbox)
            .into_iter()
            .map(PathBuf::from)
            .filter(|path| {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or_default();
                synaplan_core::artifacts::is_supported(ext)
            })
            .collect();
        if turn.is_live() {
            publish_out_files(&app, &state, &base, &key, &project, &written).await;
        } else if !written.is_empty() {
            // The person pressed Stop: the chat is theirs again at once. What
            // the turn had written still reaches the workspace, without the
            // composer waiting for it.
            let app = app.clone();
            let base = base.clone();
            let key = key.clone();
            let project = project.clone();
            tauri::async_runtime::spawn(async move {
                let state = app.state::<AppState>();
                publish_out_files(&app, &state, &base, &key, &project, &written).await;
            });
        }
    }

    if let Err(err) = result {
        let (code, message) = classify_turn_error(&app, &state, &base, &key, err).await;
        log.log(
            "agent",
            &format!("turn error code={code} message=\"{message}\""),
        );
        if turn.is_live() {
            let _ = app.emit(
                "agent://error",
                StreamError {
                    code: code.clone(),
                    message: message.clone(),
                },
            );
        }
        return Err(CommandError::new(&code, message));
    }

    log.log("agent", &format!("turn done project={}", project.id));
    Ok(())
}

/// Give the files a skill turn wrote their copy in the workspace. A file that
/// could not be sent stays in the project folder, where the turn wrote it.
async fn publish_out_files(
    app: &AppHandle,
    state: &AppState,
    base: &str,
    key: &str,
    project: &synaplan_core::projects::Project,
    written: &[PathBuf],
) {
    for path in written {
        let _ = generation::publish_out_file(app, state, base, key, project, path).await;
    }
}

fn emit_agent_event(app: &AppHandle, tracker: &mut StepTracker, event: AgentEvent) {
    match event {
        AgentEvent::Text(text) => {
            emit_steps(app, tracker.on_text(&text));
            let _ = app.emit("agent://text", text);
        }
        AgentEvent::Signal(signal) => emit_signal(app, tracker, signal),
        AgentEvent::ToolStart { name, input } => {
            emit_steps(
                app,
                tracker.on_tool_start(&name, tool_step_detail(&name, &input)),
            );
            let _ = app.emit(
                "agent://tool",
                AgentToolEvent {
                    phase: "start".to_string(),
                    summary: tool_start_summary(&name, &input),
                    name,
                    ok: true,
                    artifact: None,
                },
            );
        }
        AgentEvent::ToolEnd { name, result } => {
            emit_steps(
                app,
                tracker.on_tool_end(&name, !result.is_error, result.artifact.clone()),
            );
            let _ = app.emit(
                "agent://tool",
                AgentToolEvent {
                    phase: "end".to_string(),
                    name,
                    summary: result.summary,
                    ok: !result.is_error,
                    artifact: result.artifact,
                },
            );
        }
        AgentEvent::Cancelled | AgentEvent::Done => {
            let _ = app.emit("agent://done", ());
        }
    }
}

#[tauri::command]
pub fn get_poll_status(state: State<'_, AppState>) -> PollStatus {
    state
        .poll_status
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|e| e.into_inner().clone())
}

#[tauri::command]
pub fn get_last_chat_model(state: State<'_, AppState>) -> Result<Option<String>, CommandError> {
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    Ok(cfg.last_chat_model)
}

#[tauri::command]
pub fn set_last_chat_model(state: State<'_, AppState>, model: String) -> Result<(), CommandError> {
    let mut cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    let trimmed = model.trim();
    cfg.last_chat_model = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    };
    cfg.save(&state.app_dirs.config_file())?;
    Ok(())
}

#[tauri::command]
pub fn get_studio_tiles(state: State<'_, AppState>) -> Result<Vec<String>, CommandError> {
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    Ok(cfg.studio_tiles)
}

#[tauri::command]
pub fn set_studio_tiles(
    state: State<'_, AppState>,
    tiles: Vec<String>,
) -> Result<Vec<String>, CommandError> {
    let mut cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    cfg.studio_tiles = synaplan_core::config::sanitize_studio_tiles(tiles);
    cfg.save(&state.app_dirs.config_file())?;
    Ok(cfg.studio_tiles)
}

#[tauri::command]
pub fn get_ui_prefs(state: State<'_, AppState>) -> Result<UiPrefs, CommandError> {
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    Ok(cfg.ui)
}

#[tauri::command]
pub fn set_ui_prefs(state: State<'_, AppState>, prefs: UiPrefs) -> Result<UiPrefs, CommandError> {
    let mut cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    cfg.ui = prefs.sanitized();
    cfg.save(&state.app_dirs.config_file())?;
    Ok(cfg.ui)
}

/// Where this install keeps things, for the Settings page. Read-only: the
/// layout is fixed once installed (see `platform::app_dirs`).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfoDto {
    pub projects_dir: String,
    pub outbox_dir: String,
    pub skills_dir: String,
    pub config_dir: String,
}

#[tauri::command]
pub fn get_storage_info(state: State<'_, AppState>) -> StorageInfoDto {
    let d = &state.app_dirs;
    StorageInfoDto {
        projects_dir: d.projects_dir.to_string_lossy().to_string(),
        outbox_dir: d.outbox_dir.to_string_lossy().to_string(),
        skills_dir: d.skills_dir.to_string_lossy().to_string(),
        config_dir: d.config_dir.to_string_lossy().to_string(),
    }
}

/// The debug-log switch as Settings shows it: on/off plus where the file is.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugLogDto {
    pub enabled: bool,
    pub path: String,
}

fn debug_log_dto(state: &AppState) -> DebugLogDto {
    DebugLogDto {
        enabled: state.debug_log.is_enabled(),
        path: state.debug_log.path().to_string_lossy().to_string(),
    }
}

#[tauri::command]
pub fn get_debug_log(state: State<'_, AppState>) -> DebugLogDto {
    debug_log_dto(&state)
}

/// Turn the debug log on or off; persisted in `config.toml` so it survives a
/// restart. Turning it on writes a first line so the file exists right away.
#[tauri::command]
pub fn set_debug_log(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<DebugLogDto, CommandError> {
    let mut cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    cfg.debug_log = enabled;
    cfg.save(&state.app_dirs.config_file())?;
    if enabled {
        state.debug_log.set_enabled(true);
        state.debug_log.log("app", "debug log turned on");
    } else {
        state.debug_log.log("app", "debug log turned off");
        state.debug_log.set_enabled(false);
    }
    Ok(debug_log_dto(&state))
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> Result<bool, CommandError> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch()
        .is_enabled()
        .map_err(|e| CommandError::new("autostart", e.to_string()))
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, CommandError> {
    use tauri_plugin_autostart::ManagerExt;
    let mgr = app.autolaunch();
    if enabled {
        mgr.enable()
            .map_err(|e| CommandError::new("autostart", e.to_string()))?;
    } else {
        mgr.disable()
            .map_err(|e| CommandError::new("autostart", e.to_string()))?;
    }
    mgr.is_enabled()
        .map_err(|e| CommandError::new("autostart", e.to_string()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayCopyDto {
    pub connected: String,
    pub not_connected: String,
    pub last_checkin: String,
    pub no_checkin: String,
    pub no_jobs: String,
    pub jobs_waiting: String,
    pub quit: String,
}

#[tauri::command]
pub fn set_tray_copy(app: AppHandle, copy: TrayCopyDto) {
    crate::tray::set_labels(crate::tray::TrayLabels {
        connected: copy.connected,
        not_connected: copy.not_connected,
        last_checkin: copy.last_checkin,
        no_checkin: copy.no_checkin,
        no_jobs: copy.no_jobs,
        jobs_waiting: copy.jobs_waiting,
        quit: copy.quit,
    });
    let state = app.state::<AppState>();
    let status = state
        .poll_status
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|e| e.into_inner().clone());
    crate::tray::refresh(&app, &status);
}

#[tauri::command]
pub fn hide_main_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    crate::tray::begin_quit();
    app.exit(0);
}
