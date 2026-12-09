# `_extras/` — vendored reference material and test reports

This directory holds **read-only reference copies** of material that lives in
other repositories, so a developer working in `synaplan-desktop` has the context
they need without switching repos, plus dated **release test reports** under
`testing/` (e.g. `testing/20260916-release-use-cases/` — three use cases
executed end to end with transcripts, renders and the debug log).

## `planning/20260829-desktop-agent-client/`

A vendored copy of the desktop-agent-client **plan of record**, copied from the
`synaplan` repository at `_devextras/planning/20260829-desktop-agent-client/`
(source commit `cd8b1a5`).

- **This is a reference, not the source of truth.** The authoritative plan lives
  in the `synaplan` repo. If the two ever disagree, the `synaplan` copy wins.
- Read `00_master_plan.md` first, then the sprint file for the step you are on.
  Phase B (`DC*` steps) is this repository; Phase A (`DS*`) is the server and is
  already merged.
- Do not treat edits here as changing the plan — propose plan changes in the
  `synaplan` repo.

Refresh it when the plan advances:

```bash
cp -r ../synaplan/_devextras/planning/20260829-desktop-agent-client \
      _extras/planning/
```

## `planning/20261209-desktop-wow/`

The plan for the usability round after version 1.0: the steps of a turn in
the chat, readable model facts and the parrot, the thinking level, websites
of several pages, a guided project start, and the local gateway for Claude
Code. **This one is written here.** It is not a copy, and this folder is its
source of truth. Read `00_master_plan.md` first; `STATUS.md` is the step log.
