//! The project's `out/` folder — what skills produced for this project.
//!
//! Read-only listing for the In/Out board. Files only, newest first; the path
//! is handed to the webview solely so "Show in folder" can reveal it. HTML
//! in that folder can also be read back for the offline page preview.

use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::ids::iso8601_from_unix;
use super::{ProjectError, ProjectStore};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutFile {
    pub name: String,
    pub size: u64,
    pub modified_at: String,
    /// Platform-native absolute path, for reveal only.
    pub path: String,
}

impl ProjectStore {
    /// Files in the project's `out/` folder, newest first. Sub-folders and
    /// hidden files are skipped; a missing folder is an empty list.
    pub fn list_out_files(&self, project_id: &str) -> Result<Vec<OutFile>, ProjectError> {
        let project = self.get_project(project_id)?;
        let dir = self.out_dir(&project);
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(ProjectError::Read(e.to_string())),
        };
        let mut out: Vec<(u64, OutFile)> = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if !meta.is_file() || meta.file_type().is_symlink() {
                continue;
            }
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            out.push((
                modified,
                OutFile {
                    name,
                    size: meta.len(),
                    modified_at: iso8601_from_unix(modified),
                    path: entry.path().to_string_lossy().to_string(),
                },
            ));
        }
        out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        Ok(out.into_iter().map(|(_, f)| f).collect())
    }

    /// UTF-8 text of a regular HTML file inside some project's `out/` folder.
    ///
    /// Symlinks are refused, and the canonical path has to stay under that
    /// folder. The preview uses this; Open still launches the original file.
    pub fn read_out_html(&self, path: &Path) -> Result<String, ProjectError> {
        const MAX_BYTES: u64 = 1_500_000;
        if !is_html(path) {
            return Err(ProjectError::UnsafePath(
                "only an HTML page can be previewed".into(),
            ));
        }
        let meta = std::fs::symlink_metadata(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                ProjectError::NotFound(path.to_string_lossy().into_owned())
            } else {
                ProjectError::Read(e.to_string())
            }
        })?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(ProjectError::UnsafePath(
                "only a regular file in the out folder can be previewed".into(),
            ));
        }
        if meta.len() > MAX_BYTES {
            return Err(ProjectError::UnsafePath(
                "that page is too large to preview".into(),
            ));
        }
        let canon = std::fs::canonicalize(path).map_err(|e| ProjectError::Read(e.to_string()))?;
        let inside = self.list_projects()?.iter().any(|project| {
            std::fs::canonicalize(self.out_dir(project))
                .map(|root| canon.starts_with(&root))
                .unwrap_or(false)
        });
        if !inside {
            return Err(ProjectError::UnsafePath(
                "that page is not in a project out folder".into(),
            ));
        }
        let bytes = std::fs::read(&canon).map_err(|e| ProjectError::Read(e.to_string()))?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

fn is_html(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase())
            .as_deref(),
        Some("html" | "htm")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::PersonalSeed;

    fn store() -> (tempfile::TempDir, ProjectStore, String) {
        let dir = tempfile::tempdir().unwrap();
        let s = ProjectStore::with_roots(
            dir.path().join("config").join("projects"),
            dir.path().join("Synaplan").join("projects"),
        );
        let index = s.ensure_personal(&PersonalSeed::default()).unwrap();
        (dir, s, index.personal_id)
    }

    #[test]
    fn lists_only_plain_files_newest_first() {
        let (_tmp, store, id) = store();
        let project = store.get_project(&id).unwrap();
        let dir = store.out_dir(&project);
        std::fs::write(dir.join("older.txt"), "a").unwrap();
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join(".hidden"), "x").unwrap();
        let older = std::time::SystemTime::now() - std::time::Duration::from_secs(120);
        // Windows needs write access on the handle to change the timestamp.
        std::fs::OpenOptions::new()
            .write(true)
            .open(dir.join("older.txt"))
            .unwrap()
            .set_modified(older)
            .unwrap();
        std::fs::write(dir.join("newer.pptx"), "bbb").unwrap();

        let files = store.list_out_files(&id).unwrap();
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["newer.pptx", "older.txt"]);
        assert_eq!(files[0].size, 3);
        assert!(files[0].path.ends_with("newer.pptx"));
        assert!(!files[0].modified_at.is_empty());
    }

    #[test]
    fn reads_html_in_the_out_folder_and_refuses_anything_else() {
        let (tmp, store, id) = store();
        let project = store.get_project(&id).unwrap();
        let page = store.out_dir(&project).join("site.html");
        std::fs::write(&page, "<p>Hello</p>").unwrap();
        assert_eq!(store.read_out_html(&page).unwrap(), "<p>Hello</p>");

        let outside = tmp.path().join("secret.html");
        std::fs::write(&outside, "nope").unwrap();
        assert!(store.read_out_html(&outside).is_err());

        let notes = store.out_dir(&project).join("notes.txt");
        std::fs::write(&notes, "nope").unwrap();
        assert!(store.read_out_html(&notes).is_err());
    }

    #[test]
    fn a_missing_out_folder_is_an_empty_list() {
        let (_tmp, store, id) = store();
        let project = store.get_project(&id).unwrap();
        std::fs::remove_dir_all(store.out_dir(&project)).unwrap();
        assert!(store.list_out_files(&id).unwrap().is_empty());
    }
}
