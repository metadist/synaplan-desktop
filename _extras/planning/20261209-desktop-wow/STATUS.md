# Desktop WOW — status

Every result here names the command and the commit it came from. A walk is a
dated entry, not a chat message.

| Step | State | Pull request | Note |
| ---- | ----- | ------------ | ---- |
| W0 | in review | [#58](https://github.com/metadist/synaplan-desktop/pull/58) | This plan |
| SV1 | in review | [synaplan#3620](https://github.com/metadist/synaplan/pull/3620) | Model facts in the desktop catalog (synaplan) |
| SV2 | planned | — | Opt-in activity events (synaplan) |
| W1 | in review | [#60](https://github.com/metadist/synaplan-desktop/pull/60) | Steps of a turn and the receipt |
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

## 2026-12-09 — SV1 after its review

Three points of the review of synaplan#3620 changed what the catalog says
(`02` §1): a model on an OpenAI-compatible endpoint is `local` only when its
row says so; `description` falls back to the text seeded with the catalog;
`effortDefault` is listed only where the gateway itself chooses the level a
request without one runs at, which is OpenAI. For Anthropic and Gemini the
field is absent, and W2 shows "not set" without a level name.

## 2026-12-09 — W1 built and walked

What a turn does is now on screen while it runs, and stays under the answer
as one line. `02` §3 says what the app sends and what is kept.

Walked in Chromium against the dev server with the demo stand-in
(`tests/demo/fake-tauri.js`), in English and in German, 16 s each:

1. A plain question with thinking: "Sending your question to the model",
   then "Thinking it through" with the latest words of the thinking under
   it, then "Writing the answer". The old waiting card is not shown beside
   it. Afterwards one line: model, seconds, "Thought it through"; a click
   opens and closes the list; the thinking is gone.
2. A web turn with two searches, one of them failing, and a page read: each
   step names what it looks for, "Working on it" stands between two steps,
   the line says "Searched the web ×2 · Read a web page", and the opened
   list names the search that did not work.
3. A skill turn that lists, reads and writes: the file names stand beside
   the steps, the written file is a card under the answer.
4. Stop during a search in the project files: no spinner stays, the line
   says "Stopped", and the search is listed as "Searching your project
   files · stopped", not as done.
5. A turn that loses the connection after a search that worked: the line
   says "Searched the web · Did not finish" with the failed mark, and the
   error with "Send again" stands under it.
6. A new chat, then the first one again from the history: all five lines are
   back as they were, nothing spins.

The walk found three things, repaired in this step: a stopped turn was shown
as if its last step had finished; a turn that failed between two steps had
the mark of a turn that went well; and text the model wrote after a step ran
on from the sentence before it.

Seen on the way and left for W5, because it is not about steps:

- A file name in an answer (`summary.md`) is drawn as a web link to
  `http://summary.md`.
- In German the person's own messages are labelled "Sie" while the rest of
  the app says "du".

Not in this step: the server does not send activity events yet (SV2). Until
it does, a search by the workspace is listed once the answer names it, and
is not seen while it runs. The app already asks for the events and shows
them when they come.
