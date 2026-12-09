# Platforms

Windows, macOS, and Linux are **all Tier 1**: a red platform blocks a release,
and unit tests (including, from Sprint B2, the path-confinement corpus) run on
all three in every PR. A release tag builds installers only for a commit that
is already on `main` and whose latest push to `main` has a green **All Checks
Passed** job.

| OS | Minimum | Architectures | Installer (Sprint B6) |
| -- | ------- | ------------- | --------------------- |
| Windows | 10 22H2 / 11 | x64 (arm64 build-only) | Signed MSI or NSIS |
| macOS | 13 Ventura | universal (arm64 + x64) | Signed + notarized `.dmg` |
| Linux | glibc 2.31+ (Ubuntu 22.04 baseline) | x64 (arm64 build-only) | AppImage + `.deb` |

Each installer also carries CPython 3.12 for its own architecture (both slices
on the universal Mac build). The included skills run on that copy. See
`src-tauri/runtime/README.md`.

Windows-on-ARM and Linux-on-ARM build in CI but are **not** part of the manual
acceptance matrix in v1.

## Build prerequisites

Handled by the setup scripts (`scripts/setup-*.{sh,ps1}`); listed here for
reference.

### Windows

- **MSVC C++ build tools** ("Desktop development with C++").
- **WebView2 runtime** (Evergreen; bundled into the installer for end users).
- Node 22+, Rust stable.

### macOS

- **Xcode Command Line Tools** (C toolchain + WebKit headers).
- Rust targets `aarch64-apple-darwin` and `x86_64-apple-darwin` for a universal
  release build.
- Node 22+.

### Linux (Ubuntu/Debian names; the script maps them for dnf/pacman)

- `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`,
  `patchelf`, `libxdo-dev`, `libssl-dev`, `libdbus-1-dev`, `pkg-config`,
  `build-essential`.
- Node 22+, Rust stable.

The platform-independent core (`synaplan-core`) needs only `libdbus-1-dev` +
`pkg-config` (for the Secret Service backend) and a C compiler on Linux — no
webview libraries — so its unit tests are cheap to run anywhere.

## Canonical directories

All paths come from one module (`synaplan-core::platform::app_dirs`); no other
code expands a home directory.

| Purpose | Windows | macOS | Linux |
| ------- | ------- | ----- | ----- |
| Config | `%APPDATA%\Synaplan\Desktop\config.toml` | `~/Library/Application Support/com.synaplan.desktop/config.toml` | `$XDG_CONFIG_HOME/synaplan-desktop/config.toml` |
| Skills | `%LOCALAPPDATA%\Synaplan\Desktop\skills\` | `~/Library/Application Support/com.synaplan.desktop/skills/` | `$XDG_DATA_HOME/synaplan-desktop/skills/` |
| Out-box | `%USERPROFILE%\Synaplan\out\` | `~/Synaplan/out/` | `~/Synaplan/out/` |
| Projects | `%USERPROFILE%\Synaplan\projects\{slug}\` | `~/Synaplan/projects/{slug}/` | `~/Synaplan/projects/{slug}/` |
| Project metadata | `%APPDATA%\Synaplan\Desktop\projects\` | `~/Library/Application Support/com.synaplan.desktop/projects/` | `$XDG_CONFIG_HOME/synaplan-desktop/projects/` |
| Audit log | `%LOCALAPPDATA%\Synaplan\Desktop\logs\audit.log` | `~/Library/Logs/com.synaplan.desktop/audit.log` | `$XDG_STATE_HOME/synaplan-desktop/audit.log` |

The out-box and the projects folder deliberately sit in the user's home on all
three so a generated file or a project's Markdown notes are findable in
Explorer/Finder. Each project owns `notes/` and `out/` under its slug; the
project index, per-project TOML, and chat transcripts live in the metadata tree
next to `config.toml` (app-only, never offered as a write folder). The bundle
identifier `com.synaplan.desktop` and the Windows vendor path `Synaplan\Desktop`
are **permanent** — changing them orphans an existing install.

## Secret storage

| OS | Backend |
| -- | ------- |
| Windows | Credential Manager (generic credential `Synaplan Desktop`, DPAPI) |
| macOS | login Keychain (item `com.synaplan.desktop`; ACL is bound to the signing identity — re-verify after signing lands in Sprint B6) |
| Linux | Secret Service (`libsecret` via GNOME Keyring / KWallet) |

Headless Linux has no Secret Service. The app fails with a named error unless
`SYNAPLAN_DESKTOP_ALLOW_PLAINTEXT_KEY=1` is set, which opts into a `0600`
plaintext file, warns at every start, and is refused by the unattended poll
loop. A silent downgrade to plaintext is a bug.

Autostart is **opt-in** in the app (This computer). The installer never
enables it. Turning the toggle off removes the OS login entry. On **unsigned
macOS**, Login Items may show a warning — do not claim a silent notarized
login item until signing (B6) lands.

## Signing & distribution (Sprint B6 — GA blocker)

The release workflow still publishes **unsigned** installers. No download link
goes on the website until a signed one exists. An unsigned Windows installer
stops at SmartScreen, and an unnotarized Mac app does not open.

Signing is done on the machine that holds the certificates, never in the
public repository:

- **Windows:** from the repository root, `npm run tauri build` signs with
  Azure Artifact Signing when `.signing/secrets.env` is filled in. The sign
  hook (`scripts/sign-windows.ps1`) signs the program after the bundle patch
  and before NSIS or WiX copies it into the installer, then signs the
  installer and checks the program inside it with 7-Zip. Signing the loose
  program after the installer exists does not change that copy, so the script
  refuses to sign both in one run. Without the secrets file the hook leaves
  the build unsigned. The private key stays at Microsoft. The script refuses
  to create a self-signed certificate, because that still shows "Unknown
  publisher" and does not get past SmartScreen.
- **macOS:** `scripts/sign-macos.sh` runs on a Mac. It signs with the
  Developer ID, notarizes, and staples a `.dmg`. The hardened runtime uses
  `src-tauri/Entitlements.plist`, which includes the microphone entitlement
  dictation needs (`NSMicrophoneUsageDescription` is already in
  `src-tauri/Info.plist`).
- **Linux:** a detached signature needs a publishing GPG key this repository
  does not hold. Publish a SHA-256 checksum with the `.deb` and the AppImage.

### Microphone (dictation) per platform

| Platform | Who asks the user | Where it is wired |
| -------- | ----------------- | ----------------- |
| Windows | WebView2's own prompt on the first take | nothing to do |
| macOS | The system prompt (TCC) | `src-tauri/Info.plist` usage string; `src-tauri/Entitlements.plist` at signing time |
| Linux | Nobody — WebKitGTK denies an unhandled request | `src-tauri/src/microphone.rs` grants audio-only requests; the mic-button click is the consent |

A denied microphone surfaces as the `microphone_denied` error in the UI, never a
crash.

Certificate procurement has weeks of lead time and is a Phase A-era task
(`P0`). No download link goes near the Synaplan UI/docs until an installer is
signed.

The actual certificates, keys, and passwords are kept **locally, never
committed**, in the gitignored `.signing/` directory — see
[`.signing/README.md`](../.signing/README.md) for the expected layout and how it
maps to the release workflow's GitHub Actions secrets (`DC28`).
