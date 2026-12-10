//! The on-disk configuration (`config.toml`). It stores the paired instance's
//! base URL and the device id — and deliberately NOT the API key, which lives in
//! the OS secret store (see [`crate::platform::secret_store`]).

use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not read config: {0}")]
    Read(String),
    #[error("could not write config: {0}")]
    Write(String),
    #[error("config is not valid TOML: {0}")]
    Parse(String),
}

/// Optional absolute paths the user configured for local tools.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolsConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub python: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub libreoffice: Option<String>,
}

impl ToolsConfig {
    pub fn is_empty(&self) -> bool {
        self.python.is_none() && self.node.is_none() && self.libreoffice.is_none()
    }
}

/// How the user likes the window: interface language and which columns are
/// folded. Kept across sign-out — it is about the person, not the pairing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiPrefs {
    /// Interface language (`en`, `de`, …); `None` follows the system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// The navigation column folded to an icon rail.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sidebar_collapsed: bool,
    /// The chat history column folded to a date rail.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub history_collapsed: bool,
    /// Closing the window hides it and leaves jobs running. Off until the
    /// person chooses that on the first close.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub close_hides: bool,
    /// A website a turn finished stays closed until the person opens it from
    /// its card. Off: the browser opens it by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sites_stay_closed: bool,
}

impl UiPrefs {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Only known interface languages are stored; anything else means "system".
    pub fn sanitized(mut self) -> Self {
        const KNOWN: [&str; 5] = ["en", "de", "es", "fr", "tr"];
        self.language = self.language.filter(|l| KNOWN.contains(&l.as_str()));
        self
    }
}

/// Persistent, non-secret desktop configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopConfig {
    /// The paired Synaplan instance base URL (e.g. `https://web.synaplan.com`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_base_url: Option<String>,
    /// The last paired address, kept after sign-out so Pair again can pre-fill it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_api_base_url: Option<String>,
    /// The address the browser was sent to for "Connect this computer". Where
    /// the web app and the API have addresses of their own it differs from
    /// `api_base_url`, which the server names. Kept after sign-out, so
    /// connecting again opens the same page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connect_url: Option<String>,
    /// The server-assigned device id from pairing (absent for a pasted-key
    /// recovery pairing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<i64>,
    /// Email of the Synaplan account this computer is paired with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// Optional user-configured interpreter paths (step 1 of doctor discovery).
    #[serde(default, skip_serializing_if = "ToolsConfig::is_empty")]
    pub tools: ToolsConfig,
    /// Last model id the user picked in the chat dropdown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_chat_model: Option<String>,
    /// Up to five skill names shown as empty-chat example tiles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub studio_tiles: Vec<String>,
    /// Window preferences (language, folded columns).
    #[serde(default, skip_serializing_if = "UiPrefs::is_default")]
    pub ui: UiPrefs,
    /// Write the opt-in debug log (`logs/desktop-debug.log`). Off by default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub debug_log: bool,
}

/// How many example tiles an empty chat shows (mirrors `STUDIO_TILE_LIMIT`
/// in the webview).
pub const STUDIO_TILE_LIMIT: usize = 5;

/// Keep at most [`STUDIO_TILE_LIMIT`] unique, non-empty skill names.
pub fn sanitize_studio_tiles<I>(names: I) -> Vec<String>
where
    I: IntoIterator<Item = String>,
{
    let mut out: Vec<String> = Vec::new();
    for raw in names {
        let name = raw.trim();
        if name.is_empty() || out.iter().any(|n| n == name) {
            continue;
        }
        out.push(name.to_string());
        if out.len() == STUDIO_TILE_LIMIT {
            break;
        }
    }
    out
}

impl DesktopConfig {
    /// Load config from `path`, returning defaults if the file does not exist.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(contents) => {
                toml::from_str(&contents).map_err(|e| ConfigError::Parse(e.to_string()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(ConfigError::Read(e.to_string())),
        }
    }

    /// Write config to `path`, creating parent directories as needed.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| ConfigError::Write(e.to_string()))?;
        }
        let toml = toml::to_string_pretty(self).map_err(|e| ConfigError::Write(e.to_string()))?;
        std::fs::write(path, toml).map_err(|e| ConfigError::Write(e.to_string()))
    }

    /// Remove the config file (used on sign-out / 401). A missing file is fine.
    pub fn clear(path: &Path) -> Result<(), ConfigError> {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(ConfigError::Write(e.to_string())),
        }
    }

    /// Forget the pairing but keep the window preferences and the last address:
    /// a sign-out should not reset the interface language, and Pair again
    /// should not make the person retype the server address.
    pub fn forget_pairing(path: &Path) -> Result<(), ConfigError> {
        let prev = Self::load(path).unwrap_or_default();
        let last_api_base_url = prev
            .api_base_url
            .filter(|u| !u.is_empty())
            .or(prev.last_api_base_url);
        let next = DesktopConfig {
            ui: prev.ui,
            debug_log: prev.debug_log,
            last_api_base_url,
            connect_url: prev.connect_url.filter(|u| !u.is_empty()),
            ..Self::default()
        };
        if next.ui.is_default()
            && !next.debug_log
            && next.last_api_base_url.is_none()
            && next.connect_url.is_none()
        {
            return Self::clear(path);
        }
        next.save(path)
    }

    /// True when this install has been paired (has a base URL).
    pub fn is_paired(&self) -> bool {
        self.api_base_url
            .as_deref()
            .map(|u| !u.is_empty())
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = DesktopConfig::load(&dir.path().join("config.toml")).unwrap();
        assert_eq!(cfg, DesktopConfig::default());
        assert!(!cfg.is_paired());
    }

    #[test]
    fn roundtrip_and_clear() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("config.toml");
        let cfg = DesktopConfig {
            api_base_url: Some("https://web.synaplan.com".to_string()),
            device_id: Some(7),
            tools: ToolsConfig::default(),
            last_chat_model: Some("claude-fable-5-1".to_string()),
            studio_tiles: vec!["email-draft".into(), "vcard".into()],
            ui: UiPrefs::default(),
            debug_log: false,
            account: Some("owner@example.com".into()),
            ..DesktopConfig::default()
        };
        cfg.save(&path).unwrap();
        let loaded = DesktopConfig::load(&path).unwrap();
        assert_eq!(loaded, cfg);
        assert!(loaded.is_paired());
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("last_chat_model"));

        // The key must never be serialised into the config file.
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(
            !raw.contains("sk_"),
            "config file must not contain an API key"
        );

        DesktopConfig::clear(&path).unwrap();
        assert_eq!(
            DesktopConfig::load(&path).unwrap(),
            DesktopConfig::default()
        );
    }

    #[test]
    fn default_config_does_not_enable_autostart() {
        let raw = toml::to_string(&DesktopConfig::default()).unwrap();
        assert!(
            !raw.to_ascii_lowercase().contains("autostart"),
            "the installer must not write an autostart preference"
        );
        assert!(
            !raw.contains("last_chat_model"),
            "an empty last-model pick must not be written"
        );
        assert!(
            !raw.contains("studio_tiles"),
            "empty example tiles must not be written"
        );
        assert!(
            !raw.contains("[ui]"),
            "default window prefs must not be written"
        );
    }

    #[test]
    fn window_prefs_survive_forgetting_the_pairing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let cfg = DesktopConfig {
            api_base_url: Some("https://web.synaplan.com".to_string()),
            device_id: Some(7),
            ui: UiPrefs {
                language: Some("de".into()),
                sidebar_collapsed: true,
                history_collapsed: false,
                close_hides: false,
                sites_stay_closed: true,
            },
            ..DesktopConfig::default()
        };
        cfg.save(&path).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("sidebarCollapsed = true"));
        assert!(raw.contains("sitesStayClosed = true"));
        assert!(!raw.contains("historyCollapsed"));

        DesktopConfig::forget_pairing(&path).unwrap();
        let after = DesktopConfig::load(&path).unwrap();
        assert!(!after.is_paired());
        assert_eq!(after.device_id, None);
        assert_eq!(after.ui, cfg.ui);
        assert_eq!(
            after.last_api_base_url.as_deref(),
            Some("https://web.synaplan.com")
        );

        // Without prefs there is nothing worth keeping: the file goes.
        DesktopConfig::default().save(&path).unwrap();
        DesktopConfig::forget_pairing(&path).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn forget_pairing_keeps_the_address_the_browser_was_sent_to() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        // The web app and the API on addresses of their own.
        let cfg = DesktopConfig {
            api_base_url: Some("http://localhost:8000".into()),
            connect_url: Some("http://localhost:5173".into()),
            device_id: Some(3),
            ..DesktopConfig::default()
        };
        cfg.save(&path).unwrap();

        DesktopConfig::forget_pairing(&path).unwrap();
        let after = DesktopConfig::load(&path).unwrap();

        assert!(!after.is_paired());
        assert_eq!(after.connect_url.as_deref(), Some("http://localhost:5173"));
        assert_eq!(
            after.last_api_base_url.as_deref(),
            Some("http://localhost:8000")
        );
    }

    #[test]
    fn unknown_interface_language_means_system() {
        let prefs = UiPrefs {
            language: Some("xx".into()),
            ..UiPrefs::default()
        }
        .sanitized();
        assert_eq!(prefs.language, None);
        let de = UiPrefs {
            language: Some("de".into()),
            ..UiPrefs::default()
        }
        .sanitized();
        assert_eq!(de.language.as_deref(), Some("de"));
    }

    #[test]
    fn studio_tiles_keep_five_unique_names() {
        assert_eq!(
            sanitize_studio_tiles([
                " email-draft ".into(),
                "email-draft".into(),
                "".into(),
                "vcard".into(),
                "slides".into(),
                "invoice".into(),
                "docx".into(),
                "xlsx".into(),
                "pptx".into(),
            ]),
            vec!["email-draft", "vcard", "slides", "invoice", "docx"]
        );
    }
}
