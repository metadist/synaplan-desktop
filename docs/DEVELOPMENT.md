# Development

## Prerequisites

Run the setup script for your OS once (installs the Tauri build prerequisites,
Rust, and JS dependencies):

| OS | Script |
| -- | ------ |
| Linux | `bash scripts/setup-linux.sh` |
| macOS | `bash scripts/setup-macos.sh` |
| Windows (PowerShell) | `./scripts/setup-windows.ps1` |

You need **Node 22+** and the **Rust stable** toolchain. Per-OS system libraries
are listed in [`PLATFORMS.md`](./PLATFORMS.md).

## Dev loop

```bash
./start-linux.sh      # or ./start-macos.command / ./start-windows.ps1
npm run tauri dev     # the same without the toolchain check
```

The start scripts verify Node 22+, Rust (MSVC host on Windows), the platform
prerequisites (WebKitGTK & friends via `pkg-config`, Xcode Command Line Tools,
MSVC build tools + WebView2) and `node_modules`, print what is missing together
with the command that fixes it, and only then start Vite + the Tauri window.
`--check` (Windows: `-Check`) stops after the checks.

On Windows, if you opened the repo through WSL (`\\wsl.localhost\...` in
Explorer / PowerShell), `.\start-windows.ps1` maps that UNC share to a drive
letter first. `cmd.exe` / `npm.cmd` cannot use a UNC current directory and
would otherwise silently run in `C:\Windows`. Vite is switched to polling
watchers on that filesystem (`fs.watch` reports `EISDIR` there), and Cargo
artifacts go to `%LOCALAPPDATA%\Synaplan\Desktop\cargo-target` because
incremental lock files fail on the WSL drive. Unexpected errors always print
the reason; the scripts do not exit silently.

- The frontend runs on `http://localhost:1420` (fixed port; Tauri loads it).
- Rust changes rebuild the native binary; Vue changes hot-reload.

Frontend-only work (no native window) can use `npm run dev` and a browser, but
the `@tauri-apps/api` calls only resolve inside the Tauri window (or the mock
below).

## Run without a server (mock)

```bash
npm run mock-server   # http://localhost:8788: connect page, pair, models, streamed chat, research, 403 /admin
```

In the app choose *Use another server*, enter `http://localhost:8788` and press
*Connect this computer*: the mock serves a stand-in for the web app's
`/connect/desktop` page whose button hands a code back to the app. *Enter a
pairing code instead* works with any code. `PAIR_REFUSE=plan` or
`PAIR_REFUSE=email` makes pairing answer the `403` of an account without a
plan or a confirmed address. This is the same idea as the server repo's
`_devextras/testing/messages-gateway/`. The mock also serves `/v1/research*`.
Set `RESEARCH_OFF=1` and the capabilities route answers 404, which hides the
research control.

## Run against a real Synaplan

1. On the Synaplan instance, enable `DESKTOP_AGENT.ENABLED` (see the server
   repo's `docs/DESKTOP.md`).
2. In the app: *Use another server*, enter the address you open Synaplan at in
   the browser, and press *Connect this computer*. Sign in on the page that
   opens and press the button there.

For quick iteration, set `VITE_SYNAPLAN_DEV_URL` in a local `.env.local` to
pre-fill the server (dev-only; the address the app works with afterwards
always comes from pairing):

```
VITE_SYNAPLAN_DEV_URL=http://localhost:5173
```

*Connect this computer* needs the **web** address, because the connect page
is part of the web app: `http://localhost:5173` for the dev stack. Its dev
server passes `/api` on to the backend, and pairing answers with the backend
address the app uses from then on. A **pairing code** (*Apps → Synaplan
Desktop → Pair this computer*) or a pasted key is entered with the **backend**
address instead (`http://localhost:8000` for the dev stack).

How the hand-over works and what protects it is described at the top of
`src-tauri/synaplan-core/src/connect.rs`.

The instance needs `DESKTOP_AGENT.ENABLED` on; enable it in dev with:

```sql
INSERT INTO BCONFIG (BOWNERID, BGROUP, BSETTING, BVALUE)
VALUES (0,'DESKTOP_AGENT','ENABLED','1')
ON DUPLICATE KEY UPDATE BVALUE='1';
```

and make sure the server migrations have run (`make -C backend migrate` in the
`synaplan` repo) — without the `BDESKTOPDEVICES` table, pairing 500s.

## Headless Linux / WSL (no system keyring)

The API key is stored in the OS secret store. Headless Linux and WSL usually
have **no Secret Service** (`org.freedesktop.secrets`), so key storage fails and
pairing cannot complete. The app never silently downgrades; instead, opt into a
local `0600` key file for development:

```bash
./start-linux.sh --plaintext-key
# equivalent without the start script:
SYNAPLAN_DESKTOP_ALLOW_PLAINTEXT_KEY=1 npm run tauri dev
```

`start-linux.sh` checks for a Secret Service on the session bus before it
launches and refuses to start without one (or the flag), because the first
failed pairing would already consume the one-time code.

The app then shows a "key stored in a plaintext file" warning (expected), and
the key lives at `$XDG_CONFIG_HOME/synaplan-desktop/key.plaintext`. This fallback
is dev-only and is refused by the unattended poll loop (Sprint B5). On a normal
desktop (GNOME/KDE/macOS/Windows) you do not need this — the OS keyring is used.

> Pairing codes are **one-time**. If an attempt fails (e.g. missing keyring), the
> code is already consumed — generate a fresh one for the next try.

## Recorded business demos

Three scripted walks of the real UI (estate agent, solicitor, electrician)
live in [`demos/README.md`](./demos/README.md), with the films beside them.
They need no paired account and no Rust build:

```bash
npm run demo:record    # Playwright, a few minutes
npm run demo:videos    # optional: .webm to .mp4 (needs ffmpeg)
```

## Use-case runner

The harness in `src-tauri/synaplan-core/examples/usecases` talks to a paired
local Synaplan. Credentials stay in `/tmp/synaplan-desktop-harness.creds`.

```bash
cd src-tauri
cargo run -p synaplan-core --example usecases -- --quick
cargo run -p synaplan-core --example usecases -- --research-corpus /path/to/corpus.json
```

`--research-corpus` answers the `smoke: true` items and writes
`_extras/planning/20260917-desktop-use-case-test-plan/runs/b1-<runId>.json`
as `{ "items": [ { "id", "text" } ] }`. Web search is on, no skill is enabled,
and the model is the workspace default chat model. The research-quality plan
is vendored at `_extras/planning/20261017-research-quality/`; the source of
truth stays in the Synaplan repo.

## The gate

**All Checks Passed** on the pull request is the final gate and the one full
run. Before a push, run formatting and lints on what you changed (`AGENTS.md`,
"Before the push"); the tests and the builds run on GitHub. The whole local
mirror of CI is for a red run that a narrow command does not reproduce:

```bash
make ci-local
```

Individual pieces:

```bash
make lint            # ESLint + Prettier
make type-check      # vue-tsc
make test            # Vitest
make guard-no-shell  # C12 guard
make rust-fmt        # cargo fmt --check
make rust-lint       # clippy (core)
make rust-test       # cargo test (core)
make build           # frontend build + workspace clippy + cargo build
make format          # auto-fix JS + Rust formatting
```

Rust core tests run without the webview toolchain, so `cargo test -p
synaplan-core` is fast on any machine. The full app build (`cargo build` in
`src-tauri`) needs the per-OS system libraries.

## Icons

Placeholder icons are generated from a source PNG:

```bash
node scripts/generate-icon.mjs        # writes src-tauri/icons/source.png
npx tauri icon src-tauri/icons/source.png   # expands to the platform icon set
```

Real branding replaces these before GA (Sprint B6).

## Tests

- **Rust:** `src-tauri/synaplan-core/src/**` (`#[cfg(test)]` modules) — paths,
  secret store, URL validation, hostname sanitisation, SSE parsing, frozen
  contract + checksums.
- **Frontend:** `tests/unit/**` (Vitest) — i18n parity, the Tauri service
  wrappers, and the Pair/Chat views with a mocked Rust side.
- All tests run offline and point every home-ish env var at a tempdir; a
  developer's real installation is never touched.
