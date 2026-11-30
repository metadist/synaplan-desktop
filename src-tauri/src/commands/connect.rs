//! Connect from the browser: wires [`synaplan_core::connect`] to the window.
//!
//! `start_browser_connect` opens the Synaplan web page and waits on loopback
//! for the pairing code that page hands over. The exchange and the stored key
//! are the same as for a typed code ([`super::remember_pairing`]); the window
//! hears about the result through `connect://done` or `connect://failed`.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use synaplan_core::connect::{self, AnswerPages, Listener, Outcome};
use synaplan_core::pairing;
use synaplan_core::{hostname, url as core_url};
use tauri::{AppHandle, Emitter, Manager, State};

use super::{remember_pairing, AppState, CommandError};

/// How long to wait for the system's opener before assuming the browser is
/// on its way. Some launchers only return when the browser closes.
const OPENER_WAIT: Duration = Duration::from_secs(3);

/// One connect attempt in flight. Dropping it stops its listener.
pub struct ConnectSession {
    _listener: Listener,
}

/// The words of the page the browser shows after the hand-over, in the
/// language of the window.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectPagesDto {
    pub title: String,
    pub connected: String,
    pub failed: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserConnectDto {
    /// The address that was opened. The window offers it again as a button
    /// and as a link to copy.
    pub url: String,
    /// False when this computer has nothing that opens a web address.
    pub opened: bool,
}

/// Start waiting for the browser and open the connect page of `base_url`.
/// `nonce` is the value this attempt is recognised by; the window makes it up
/// from the system's random source and it never leaves this computer except
/// in the address that is opened.
#[tauri::command]
pub async fn start_browser_connect(
    app: AppHandle,
    state: State<'_, AppState>,
    base_url: String,
    device_name: String,
    nonce: String,
    pages: ConnectPagesDto,
) -> Result<BrowserConnectDto, CommandError> {
    // A key that cannot be stored would waste the trip to the browser.
    state.secret.get()?;

    let base = core_url::validate_base_url(&base_url)
        .map_err(|e| CommandError::new("invalid_url", e.to_string()))?;
    let device_name = hostname::sanitize_device_name(&device_name);
    if !connect::is_valid_state(&nonce) {
        return Err(CommandError::new(
            "unexpected",
            "The connect attempt has no usable state value.",
        ));
    }

    let exchange_app = app.clone();
    let exchange_base = base.clone();
    let exchange_name = device_name.clone();
    let listener = Listener::start(
        nonce.clone(),
        AnswerPages {
            title: pages.title,
            connected: pages.connected,
            failed: pages.failed,
        },
        move |code| exchange(&exchange_app, &exchange_base, &exchange_name, code),
    )
    .map_err(|e| CommandError::new("connect_listen", e.to_string()))?;

    let url = connect::browser_url(&base, listener.port(), &nonce, &device_name)
        .map_err(|e| CommandError::new("invalid_url", e.to_string()))?;

    // Replacing the slot drops, and so stops, an earlier attempt.
    if let Ok(mut slot) = state.connect.lock() {
        *slot = Some(ConnectSession {
            _listener: listener,
        });
    }

    Ok(BrowserConnectDto {
        opened: open_in_browser(url.clone()).await,
        url,
    })
}

/// Stop waiting for the browser.
#[tauri::command]
pub fn cancel_browser_connect(state: State<'_, AppState>) {
    if let Ok(mut slot) = state.connect.lock() {
        slot.take();
    }
}

/// Hand `url` to the system's opener without holding up the window. False
/// only when the opener itself reported that it could not open anything.
async fn open_in_browser(url: String) -> bool {
    let opener = tauri::async_runtime::spawn_blocking(move || open::that(&url).is_ok());
    match tokio::time::timeout(OPENER_WAIT, opener).await {
        Ok(Ok(opened)) => opened,
        // Still running: the launcher stays with the browser it started.
        _ => true,
    }
}

/// Runs on the listener's thread for each code that arrived with the right
/// state: exchange it, keep the key, tell the window.
fn exchange(app: &AppHandle, base: &str, device_name: &str, code: &str) -> Outcome {
    let state = app.state::<AppState>();
    let paired = tauri::async_runtime::block_on(pairing::pair(base, code, device_name))
        .map_err(CommandError::from)
        .and_then(|device| remember_pairing(app, &state, device));

    let outcome = match paired {
        Ok(status) => {
            if let Ok(mut slot) = state.connect.lock() {
                slot.take();
            }
            let _ = app.emit("connect://done", &status);
            Outcome::Connected
        }
        Err(error) => {
            let _ = app.emit("connect://failed", &error);
            Outcome::Failed
        }
    };
    bring_to_front(app);
    outcome
}

/// The person is looking at the browser; show them where the result is.
fn bring_to_front(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}
