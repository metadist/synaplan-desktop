//! A website a turn writes, the check of it, and the way it opens. Wiring
//! only: the folder, the instruction, the scan and the seal live in
//! `synaplan_core::site`.
//!
//! A site turn is a skill turn with the file tools and no program: it needs
//! no consent. One rule decides whether a site opens, `SiteReport::may_open`,
//! and every way to open one asks it here.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde_json::{json, Value};
use synaplan_core::agent::{self, AgentEvent, TurnExtras};
use synaplan_core::agent_tools::{
    build_folder_tool_policy, file_exists_in, files_written_since, prompt_today_local,
    snapshot_files, tool_log_line, FileSnapshot,
};
use synaplan_core::catalog;
use synaplan_core::config::DesktopConfig;
use synaplan_core::messages::ChatMessage;
use synaplan_core::site::{self, SiteReport};
use synaplan_core::steps::StepTracker;
use tauri::{AppHandle, Emitter, State};

use super::{
    build_system_prompt, classify_turn_error, dispatch_tool, emit_agent_event, emit_steps,
    list_files_tool, read_file_tool, write_file_tool, AppState, CommandError, LocalDay,
    PromptContext, StreamError,
};

/// The name the check goes by in the steps of a turn.
const CHECK_STEP: &str = "check_site";
/// The path is in no project's `out/sites`, or the site is gone.
const SITE_MISSING: &str = "site_missing";
const SITES_FOLDER_ELSEWHERE: &str = "site_folder_elsewhere";
/// Every folder name a new site of this name could take is in use.
const SITE_NAMES_USED_UP: &str = "site_names_used_up";

/// A site as the window shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteView {
    /// The folder of the site.
    pub folder: String,
    /// The app's one rule, said here so the window never works it out itself.
    pub may_open: bool,
    #[serde(flatten)]
    pub report: SiteReport,
}

fn view(folder: &Path, report: SiteReport) -> SiteView {
    SiteView {
        folder: folder.to_string_lossy().into_owned(),
        may_open: report.may_open(),
        report,
    }
}

/// The site a path belongs to. Only a path inside a project's `out/sites`
/// names one, whatever the window sends. A project whose folder or whose
/// `out` is a link to another place has no site: reading, sealing and opening
/// all start here, so none of them reaches through such a link.
fn site_of(state: &AppState, path: &str) -> Result<PathBuf, CommandError> {
    let store = state.project_store();
    let out_dirs: Vec<PathBuf> = store
        .list_projects()?
        .iter()
        .filter_map(|project| store.own_out_dir(project))
        .collect();
    site::site_folder(&out_dirs, Path::new(path.trim())).ok_or_else(|| {
        CommandError::new(
            SITE_MISSING,
            "That website is no longer in the project's folder.",
        )
    })
}

/// The project's folder for websites, or the folder of this turn in it, is a
/// link to another place.
fn sites_folder_elsewhere() -> CommandError {
    CommandError::new(
        SITES_FOLDER_ELSEWHERE,
        "The websites folder of this project leads to another place on this computer. The app \
builds a site only inside the project's own folder.",
    )
}

/// A new site finds no folder: the name and every numbered one are taken.
fn site_names_used_up() -> CommandError {
    CommandError::new(
        SITE_NAMES_USED_UP,
        "This project already holds as many websites of this name as it can. Describe the site \
with other words, or remove one of the old ones from the project's folder.",
    )
}

/// The site as it is on disk now: its pages, and what keeps it from opening.
/// Nothing is changed.
#[tauri::command]
pub fn read_site(state: State<'_, AppState>, path: String) -> Result<SiteView, CommandError> {
    let folder = site_of(&state, &path)?;
    Ok(view(&folder, site::check_site(&folder)))
}

/// The index with the site's own style sheets written into it, for the small
/// preview in the chat. The window filters it again before it draws it.
#[tauri::command]
pub fn read_site_preview(state: State<'_, AppState>, path: String) -> Result<String, CommandError> {
    let folder = site_of(&state, &path)?;
    site::preview_html(&folder)
        .ok_or_else(|| CommandError::new(SITE_MISSING, "That website has no first page."))
}

/// Open a site in the browser. The files are sealed and read again as they
/// are on disk now, so a page changed after the turn does not slip through.
/// The site opens only when the app's rule holds; the answer says whether it
/// did (`mayOpen`) and what is in the way.
#[tauri::command]
pub fn open_site(state: State<'_, AppState>, path: String) -> Result<SiteView, CommandError> {
    let folder = site_of(&state, &path)?;
    let report = site::seal_and_check(&folder);
    if report.may_open() {
        if let Some(index) = &report.index {
            open::that(index).map_err(|e| CommandError::new("open_failed", e.to_string()))?;
        }
    }
    state.debug_log.log(
        "site",
        &format!(
            "open may_open={} pages={} broken={} remote={} sealed={}",
            report.may_open(),
            report.pages.len(),
            report.broken.len(),
            report.remote.len(),
            report.sealed
        ),
    );
    Ok(view(&folder, report))
}

/// The folder a turn works in: the site this chat built, when the window
/// names one that is still in this project, or a new one named after the
/// request. `true` when it is a site that was there before.
fn turn_folder(
    state: &AppState,
    sites: &Path,
    outbox: &Path,
    request: &str,
    named: Option<&str>,
) -> Option<(PathBuf, bool)> {
    let earlier = named
        .and_then(|path| site_of(state, path).ok())
        .filter(|folder| folder.parent() == Some(sites));
    match earlier {
        Some(folder) => Some((folder, true)),
        None => site::new_folder(outbox, request).map(|folder| (folder, false)),
    }
}

/// The steps of the turn. Both the stream and the check write them, one at a
/// time; a step list is still good after a writer that panicked.
fn steps(tracker: &Mutex<StepTracker>) -> MutexGuard<'_, StepTracker> {
    tracker.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the turn wrote, sealed and read. `None` when the turn wrote nothing
/// into the folder: the model asked back, or answered something else.
fn finished(folder: &Path, before: &FileSnapshot) -> Option<SiteReport> {
    if files_written_since(before, folder).is_empty() {
        return None;
    }
    Some(site::seal_and_check(folder))
}

/// Run one turn that builds a website, or changes the one this chat built
/// (`site`, the path of its card). Emits what a skill turn emits
/// (`agent://text`, `turn://step`, `agent://done`, `agent://error`) and, when
/// the turn wrote pages, `turn://site` with the checked site before the end.
///
/// The model has the file tools and no program. When it stops, the folder is
/// sealed and read; a missing first page, a broken link or anything that
/// would load from outside goes back to the model, at most twice.
#[tauri::command]
pub async fn send_site_chat(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    messages: Vec<ChatMessage>,
    assistant_id: Option<i64>,
    local_day: Option<LocalDay>,
    site: Option<String>,
) -> Result<(), CommandError> {
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    let base = cfg.api_base_url.ok_or_else(CommandError::not_paired)?;
    let key = state.secret.get()?.ok_or_else(CommandError::not_paired)?;
    let store = state.project_store();
    let project = store.get_project(&project_id)?;
    let mut ctx = super::projects::turn_context_for(&project, assistant_id)?;

    // The turn starts before the first wait, so a Stop that comes while it is
    // prepared is a Stop of this turn.
    let turn = state.begin_turn();

    // The model list says how much the Chat model writes in one round, and
    // whether it takes the project's thinking level. Without an answer the
    // usual budget holds and no level is sent. Stop ends the lookup too.
    let listed = catalog::fetch_catalog_unless_cancelled(&base, &key, &state.cancel)
        .await
        .and_then(Result::ok);
    if let Some(wanted) = project.thinking_effort.as_deref() {
        ctx.effort = listed
            .as_ref()
            .and_then(|catalog| catalog.effort_for(&project.models.chat, Some(wanted)));
    }
    let budget = site::output_budget(
        listed
            .as_ref()
            .and_then(|catalog| catalog.max_output_for(&project.models.chat)),
    );

    store.create_dirs(&project)?;
    let mut fs_policy = state.load_policy()?;
    let skills_dir = state.app_dirs.skills_dir.clone();
    let outbox = store.out_dir(&project);
    fs_policy.ensure_outbox(&outbox);
    if let Ok(project_dir) = store.contained_project_dir(&project) {
        let dir = project_dir.to_string_lossy().to_string();
        if !fs_policy.read.contains(&dir) {
            fs_policy.read.push(dir);
        }
    }
    let request = messages
        .iter()
        .rev()
        .find(|message| message.role == "user")
        .map(|message| message.content.as_str())
        .unwrap_or("");
    // A sites folder that is a link to another place is not the project's:
    // nothing is written, sealed or opened through it.
    let sites = site::sites_root(&outbox).ok_or_else(sites_folder_elsewhere)?;
    // A new site gets a folder of its own, or the turn does not start.
    let (folder, continues) = turn_folder(&state, &sites, &outbox, request, site.as_deref())
        .ok_or_else(site_names_used_up)?;
    std::fs::create_dir_all(&folder).map_err(|e| CommandError::new("project_io", e.to_string()))?;
    // The folder of this turn is a site of this project, and nothing else: a
    // name that is a link out of the sites folder is none.
    if site::site_folder(std::slice::from_ref(&outbox), &folder).as_ref() != Some(&folder) {
        return Err(sites_folder_elsewhere());
    }
    let written_to = std::fs::canonicalize(&folder).unwrap_or_else(|_| folder.clone());
    // The turn writes into its site and nowhere else: a page beside the
    // folder would get a card of its own and open without the seal and the
    // check. What the project may read, and what it denies, stays. No program
    // is on offer: a site is written, not run.
    let policy = match build_folder_tool_policy(&fs_policy, &skills_dir, &outbox, &written_to) {
        Ok(policy) => policy,
        Err(error) => {
            if !continues {
                let _ = std::fs::remove_dir(&folder);
            }
            return Err(CommandError::new("filesystem", error));
        }
    };
    let before = snapshot_files(&folder);

    let (today, timezone) = prompt_today_local(
        local_day.as_ref().map(|d| d.today.as_str()),
        local_day.as_ref().map(|d| d.timezone.as_str()),
    );
    let mut system = build_system_prompt(
        &[],
        &skills_dir,
        &outbox,
        &fs_policy.read,
        &PromptContext {
            allow_exec: false,
            web: project.web_search,
            knowledge: !project.knowledge_folder.is_empty(),
            today: &today,
            timezone: &timezone,
        },
    );
    system.push_str(&if continues {
        site::change_instruction(&folder, &site::check_site(&folder).pages)
    } else {
        site::instruction(&folder)
    });
    let mut tools = vec![list_files_tool(), read_file_tool(), write_file_tool()];
    if project.web_search {
        tools.extend(agent::web_server_tools());
    }

    let log = &state.debug_log;
    log.log(
        "site",
        &format!(
            "turn start project={} model={} effort={} budget={budget} web={} continues={continues} messages={}",
            project.id,
            ctx.model.as_deref().unwrap_or("-"),
            ctx.effort.as_deref().unwrap_or("-"),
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
        if !continues {
            let _ = std::fs::remove_dir(&folder);
        }
        return Ok(());
    }

    let tracker = Mutex::new(StepTracker::new());
    emit_steps(&app, steps(&tracker).begin());

    // When the model stops: seal and read what it wrote, and send it back
    // with the list while something is in the way.
    let mut rounds = 0;
    let mut look = || -> Option<String> {
        if !turn.is_live() {
            return None;
        }
        // Nothing written: there is no site to hold the model to.
        if files_written_since(&before, &folder).is_empty() {
            return None;
        }
        emit_steps(&app, steps(&tracker).on_tool_start(CHECK_STEP, None));
        let report = site::seal_and_check(&folder);
        let fix = report.fix_request(&folder);
        emit_steps(
            &app,
            steps(&tracker).on_tool_end(CHECK_STEP, fix.is_none(), None),
        );
        log.log(
            "site",
            &format!(
                "check round={rounds} pages={} index={} broken={} remote={} sealed={}",
                report.pages.len(),
                report.index.is_some(),
                report.broken.len(),
                report.remote.len(),
                report.sealed
            ),
        );
        if rounds >= site::MAX_FIX_ROUNDS {
            return None;
        }
        rounds += usize::from(fix.is_some());
        fix
    };

    let result = agent::run_agent_turn_with(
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
            let mut result = dispatch_tool(&policy, &outbox, name, input);
            log.log(
                "tool",
                &format!(
                    "end {name} ok={} summary=\"{}\"",
                    !result.is_error, result.summary
                ),
            );
            // A write beside the site was refused: the model is told where
            // this turn writes.
            if name == "write_file" && result.is_error {
                result.content.push_str(&site::only_this_folder(&folder));
            }
            // The pages are shown as one site, not as a card for each file.
            let part_of_the_site = result.artifact.as_deref().is_some_and(|path| {
                Path::new(path).starts_with(&written_to) || Path::new(path).starts_with(&folder)
            });
            if part_of_the_site {
                result.artifact = None;
            }
            result
        },
        |event| {
            if let AgentEvent::Text(text) = &event {
                log.log("site", &format!("text chars={}", text.chars().count()));
            }
            if !turn.is_live() {
                return;
            }
            // The card is in the answer before the answer ends.
            if matches!(event, AgentEvent::Done) {
                if let Some(report) = finished(&folder, &before).filter(|r| !r.pages.is_empty()) {
                    let _ = app.emit("turn://site", view(&folder, report));
                }
            }
            emit_agent_event(&app, &mut steps(&tracker), event);
        },
        TurnExtras {
            max_tokens: Some(budget),
            after_stop: Some(&mut look),
        },
    )
    .await;

    // Whatever the turn left is sealed, also when it was stopped or failed:
    // the folder is the person's, and they can open a page from there by hand.
    if finished(&folder, &before).is_none() && !continues {
        let _ = std::fs::remove_dir(&folder);
    }

    if let Err(err) = result {
        let (code, message) = classify_turn_error(&app, &state, &base, &key, err).await;
        log.log("site", &format!("turn error code={code}"));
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

    log.log("site", &format!("turn done project={}", project.id));
    Ok(())
}
