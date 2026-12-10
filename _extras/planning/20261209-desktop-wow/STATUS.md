# Desktop WOW — status

Every result here names the command and the commit it came from. A walk is a
dated entry, not a chat message.

| Step | State | Pull request | Note |
| ---- | ----- | ------------ | ---- |
| W0 | in review | [#58](https://github.com/metadist/synaplan-desktop/pull/58) | This plan |
| SV1 | in review | [synaplan#3620](https://github.com/metadist/synaplan/pull/3620) | Model facts in the desktop catalog (synaplan) |
| SV2 | planned | — | Opt-in activity events (synaplan) |
| W1 | planned | — | Steps of a turn and the receipt |
| W2 | planned | — | Model facts, picker, thinking level, measured speed |
| W3 | planned | — | The parrot |
| W4 | planned | — | Website of several pages, opened in the browser |
| W5 | planned | — | Guided start and a more comfortable chat |
| W6 | planned | — | Local gateway for Claude Code |

---

## 2026-12-09 — plan written

Read at `synaplan-desktop` `d54ad19` and `synaplan` `ddd3da2b0`. Findings are
in `01_findings.md`. No product code changed.

## 2026-12-09 — the unit test job that failed now and then

`Unit tests` failed on #58 (macOS) and before that on `main` (run
48055345170, Ubuntu), both in `ChatView.spec.ts`. The cause was in the
tests: no view was unmounted, a timer of an earlier test's view fired during
a later test, and its render moved the active Pinia. Repaired in
[#59](https://github.com/metadist/synaplan-desktop/pull/59) and merged into
this branch so every step of the plan starts from a job that holds.

- Before, on a busy machine: 2 of 14 runs of
  `npx vitest run tests/unit/views/ChatView.spec.ts` failed, with the two CI
  failures. After, at `7426af3`: 0 of 16.
- `make ci-local` at `7426af3`: green, 284 unit tests in 41 files.

## 2026-12-09 — SV1 opened, and the plan after its first review

SV1 is [synaplan#3620](https://github.com/metadist/synaplan/pull/3620). On
the local stack, `GET /v1/models/catalog` gave 69 chat models: 61 name a
country, 3 are marked local, 19 list thinking levels. `02` §1 now says what
the server sends: `priceKnown` always, a unit beside each price, `local` and
`country` together where the row names both, and the list order as the
ranking.

From the review of #58: the speed file stores the last 20 measurements and
no mean (`02` §4). A site is held offline by a scan of markup, styles and
script and by a policy line the app writes into every page, and one rule,
`may_open`, decides for opening by itself and for the card's Open button
(`02` §6, `00` §7, `03` W4).
