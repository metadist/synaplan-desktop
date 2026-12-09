//! The Python interpreter that ships inside the app.
//!
//! Each installer carries one CPython tree per architecture it can run. The
//! doctor prefers that tree, so a new Windows, Mac or Linux computer can run
//! the included skills without a separate Python install. The bytes are not in
//! git: `scripts/python-runtime.mjs` downloads the pin in
//! `src-tauri/runtime/python.lock.json` into `runtime/python/<target>/`.

use std::path::{Path, PathBuf};

/// LLVM target triple of this process. A universal macOS app picks the slice
/// that matches the running architecture.
pub fn host_triple() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("windows", "aarch64") => "aarch64-pc-windows-msvc",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        _ => "unsupported",
    }
}

/// `python.exe` or `bin/python3` inside a runtime root, if that file exists.
///
/// The root is the directory that contains `python/<triple>/`, both in a dev
/// checkout (`src-tauri/runtime`) and in the installed app's resource folder.
pub fn bundled_python(runtime_root: &Path) -> Option<PathBuf> {
    let dir = runtime_root.join("python").join(host_triple());
    let relative: &[&str] = if cfg!(windows) {
        &["python.exe"]
    } else {
        &["bin/python3", "bin/python"]
    };
    relative
        .iter()
        .map(|rel| dir.join(rel))
        .find(|path| path.is_file())
}

/// The first root that actually contains this machine's interpreter.
pub fn find_python_root(roots: &[PathBuf]) -> Option<PathBuf> {
    roots
        .iter()
        .find(|root| bundled_python(root).is_some())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_triple_matches_this_process() {
        let triple = host_triple();
        assert!(triple.contains(std::env::consts::ARCH) || triple == "unsupported");
        assert_ne!(
            triple, "unsupported",
            "this OS and CPU need a bundled Python"
        );
    }

    #[test]
    fn bundled_python_is_the_file_for_this_machine() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let exe = if cfg!(windows) {
            root.join("python").join(host_triple()).join("python.exe")
        } else {
            root.join("python")
                .join(host_triple())
                .join("bin")
                .join("python3")
        };
        assert!(bundled_python(root).is_none());
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"").unwrap();
        assert_eq!(bundled_python(root).as_deref(), Some(exe.as_path()));
        assert_eq!(
            find_python_root(&[root.to_path_buf()]).as_deref(),
            Some(root)
        );
    }

    #[test]
    fn a_root_for_another_machine_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let other = root.join("python").join("no-such-triple").join("bin");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("python3"), b"").unwrap();
        assert!(bundled_python(root).is_none());
        assert!(find_python_root(&[root.to_path_buf()]).is_none());
    }
}
