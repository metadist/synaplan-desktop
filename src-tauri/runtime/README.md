# Included Python

The desktop app ships a CPython 3.12 tree so the included skills can create a
website, a Word document, a spreadsheet or slides on a computer that has no
Python of its own. Node.js is not included: no included skill runs it.

The trees are not in git. The pin is `python.lock.json` (version, download
name, SHA-256) for each of:

| App | Tree |
| --- | ---- |
| Windows x64 | `python/x86_64-pc-windows-msvc/` |
| Windows ARM | `python/aarch64-pc-windows-msvc/` |
| Mac Intel | `python/x86_64-apple-darwin/` |
| Mac Apple silicon | `python/aarch64-apple-darwin/` |
| Linux x64 | `python/x86_64-unknown-linux-gnu/` |
| Linux ARM | `python/aarch64-unknown-linux-gnu/` |

A universal Mac installer contains both Mac trees. The running app uses the
one that matches its own architecture.

```bash
node scripts/python-runtime.mjs fetch
```

`npm run tauri build` refuses to package an installer until the tree for the
Tauri target is present. The bundle hook passes that target as
`TAURI_ENV_TARGET_TRIPLE`; `universal-apple-darwin` requires both Mac slices.
On a Mac release build, set
`SYNAPLAN_PYTHON_TRIPLES=aarch64-apple-darwin,x86_64-apple-darwin` as well.

The builds are the `install_only_stripped` archives from
[python-build-standalone](https://github.com/astral-sh/python-build-standalone),
CPython under the PSF license. Each archive carries its own license file.
Linux builds need glibc 2.17 or newer, which covers the app's Ubuntu 22.04
baseline.
