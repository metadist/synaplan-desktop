//! The Synaplan Desktop Tauri application. This crate is a thin shell: it builds
//! the shared state (resolved [`AppDirs`] + the OS [`SecretStore`]) and registers
//! the commands in [`commands`]. All logic lives in the `synaplan-core` crate.

use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};

use synaplan_core::config::DesktopConfig;
use synaplan_core::debuglog::DebugLog;
use synaplan_core::platform::app_dirs::AppDirs;
use synaplan_core::platform::secret_store::{default_secret_store, SecretStore};
use synaplan_core::poll::PollStatus;
use tauri::{Emitter, Manager};

mod commands;
mod microphone;
mod poll_loop;
mod tray;

use commands::AppState;

/// Remember where the included Python lives. An installed app only trusts
/// its own resources. The checkout tree is a dev fallback: `cfg(dev)` is off
/// for a packaged build, so that absolute build-machine path is not compiled
/// in and cannot be probed on someone else's computer.
fn remember_bundled_runtime(app: &tauri::App) {
    let mut roots = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        roots.push(dir.join("runtime"));
    }
    #[cfg(dev)]
    roots.push(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("runtime"));
    let found = synaplan_core::platform::runtime::find_python_root(&roots);
    let state = app.state::<AppState>();
    if let Some(path) = found.as_ref() {
        state
            .debug_log
            .log("app", &format!("included python root {}", path.display()));
    }
    let mut slot = state
        .bundled_runtime
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    *slot = found;
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_dirs = AppDirs::from_system().expect("failed to resolve application directories");

    // The plaintext fallback (headless Linux only) is opt-in via an env var and
    // is decided inside default_secret_store; everywhere else this is the native
    // OS secret store.
    let secret: Arc<dyn SecretStore> = Arc::from(
        default_secret_store(&app_dirs.config_dir).expect("failed to initialise the secret store"),
    );
    let debug_log_on = DesktopConfig::load(&app_dirs.config_file())
        .map(|c| c.debug_log)
        .unwrap_or(false);
    let debug_log = DebugLog::new(&app_dirs.audit_dir, debug_log_on);
    debug_log.log(
        "app",
        &format!("start version={}", env!("CARGO_PKG_VERSION")),
    );

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            app_dirs,
            secret,
            cancel: Arc::new(AtomicBool::new(false)),
            turn_gen: Arc::new(AtomicU64::new(0)),
            poll_stop: Arc::new(AtomicBool::new(false)),
            poll_running: Arc::new(AtomicBool::new(false)),
            poll_status: Arc::new(Mutex::new(PollStatus::default())),
            debug_log,
            connect: synaplan_core::connect::Attempts::new(),
            bundled_runtime: Mutex::new(None),
        })
        .setup(|app| {
            remember_bundled_runtime(app);
            tray::setup(app)?;
            microphone::setup(app.handle());
            // First-launch Personal project (idempotent). A failure here is
            // surfaced again by the first `list_projects` call with a code.
            if let Err(e) = app.state::<AppState>().ensure_projects() {
                eprintln!("projects: {}", e.message);
            }
            poll_loop::start_if_paired(app.handle());
            if let Some(window) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if tray::is_quitting() {
                            return;
                        }
                        api.prevent_close();
                        let hide = handle
                            .try_state::<AppState>()
                            .and_then(|state| {
                                DesktopConfig::load(&state.app_dirs.config_file()).ok()
                            })
                            .is_some_and(|cfg| cfg.ui.close_hides);
                        if hide {
                            if let Some(window) = handle.get_webview_window("main") {
                                let _ = window.hide();
                            }
                        } else {
                            let _ = handle.emit("window://close-requested", ());
                        }
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::default_device_name,
            commands::validate_base_url,
            commands::pair,
            commands::pair_with_key,
            commands::connect::start_browser_connect,
            commands::connect::cancel_browser_connect,
            commands::sign_out,
            commands::list_models,
            commands::send_chat,
            commands::cancel_chat,
            commands::open_url,
            commands::open_path,
            commands::reveal_path,
            commands::get_filesystem_policy,
            commands::add_read_folder,
            commands::remove_read_folder,
            commands::list_skills,
            commands::set_skill_enabled,
            commands::set_skill_unattended,
            commands::preview_skill_folder,
            commands::preview_skill_zip,
            commands::preview_skill_url,
            commands::install_skill_from_folder,
            commands::install_skill_from_zip,
            commands::install_skill_from_url,
            commands::remove_skill,
            commands::skills_dir,
            commands::run_doctor,
            commands::send_agent_chat,
            commands::get_execution_consent,
            commands::set_execution_consent,
            commands::get_poll_status,
            commands::get_last_chat_model,
            commands::set_last_chat_model,
            commands::get_studio_tiles,
            commands::set_studio_tiles,
            commands::get_ui_prefs,
            commands::set_ui_prefs,
            commands::get_storage_info,
            commands::get_autostart,
            commands::set_autostart,
            commands::hide_main_window,
            commands::quit_app,
            commands::set_tray_copy,
            commands::get_debug_log,
            commands::set_debug_log,
            commands::projects::list_projects,
            commands::projects::get_project,
            commands::projects::get_active_project,
            commands::projects::create_project,
            commands::projects::update_project,
            commands::projects::delete_project,
            commands::projects::set_active_project,
            commands::projects::get_model_catalog,
            commands::get_model_speed,
            commands::parrot::parrot_advise,
            commands::parrot::parrot_ask,
            commands::site::send_site_chat,
            commands::site::read_site,
            commands::site::read_site_preview,
            commands::site::open_site,
            commands::projects::apply_default_models,
            commands::projects::list_assistants,
            commands::projects::list_out_files,
            commands::projects::read_out_html,
            commands::dictation::dictation_start,
            commands::dictation::dictation_chunk,
            commands::dictation::dictation_poll,
            commands::dictation::dictation_commit,
            commands::dictation::dictation_close,
            commands::dictation::dictation_transcribe,
            commands::files::list_project_files,
            commands::files::upload_project_file,
            commands::files::delete_project_file,
            commands::generation::classify_generation,
            commands::generation::generate_and_attach,
            commands::generation::save_text_artifact,
            commands::generation::attach_local_artifact,
            commands::projects::list_notes,
            commands::projects::create_note,
            commands::projects::read_note,
            commands::projects::write_note,
            commands::projects::delete_note,
            commands::projects::list_chats,
            commands::projects::new_chat,
            commands::projects::load_chat,
            commands::projects::save_chat,
            commands::projects::delete_chat,
            commands::research::research_capabilities,
            commands::research::research_start,
            commands::research::research_attach,
            commands::research::research_state,
            commands::research::research_input,
            commands::research::research_cancel,
            commands::research::research_follow_up,
            commands::research::research_list_active,
            commands::research::research_delete,
            commands::research::research_save_report,
            commands::research::research_list_versions,
            commands::research::research_restore_version,
            commands::research::research_walk_folder,
            commands::research::research_notify,
            commands::research::research_take_open,
            commands::research::research_set_tray,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Synaplan Desktop");
}
