# Desktop WOW — status

Every result here names the command and the commit it came from. A walk is a
dated entry, not a chat message.

| Step | State | Pull request | Note |
| ---- | ----- | ------------ | ---- |
| W0 | in review | [#58](https://github.com/metadist/synaplan-desktop/pull/58) | This plan |
| SV1 | in review | [synaplan#3620](https://github.com/metadist/synaplan/pull/3620) | Model facts in the desktop catalog (synaplan) |
| SV2 | in review | [synaplan#3629](https://github.com/metadist/synaplan/pull/3629) | Opt-in activity events (synaplan) |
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

## 2026-12-09 — W1 after its review, and SV2 opened

Four points of the review of #60, all repaired in `7ce5352`:

- Stop. The app drops every event of a turn from the click on Stop, its end
  included (`cancel_chat` moves the turn counter, and has done so since
  #22). The window waited for an end that never came. The walk above had
  not seen it, because the stand-in sent the end anyway. The window now
  ends a stopped turn when its send command returns, the app notices the
  click within 150 ms also while no byte arrives, and the stand-in behaves
  like the app. Walked again in Chromium: Stop during a 30 s search, the
  line says "Stopped" 0.1 s after the click, the composer is free, and the
  next question runs to its end.
- The receipt counted a step that failed as done ("Searched the web ×2" for
  one search that worked and one that did not; "Wrote a file" for a write
  that failed). It now names only work that was done and adds "Did not
  work: n".
- One line break before a step did not make a paragraph. The answer gets
  the blank line it lacks.
- A send the app refused was closed on screen and not saved. It is saved.

Commands at `7ce5352`: `npx vitest run` 326 tests in 45 files;
`cargo test -p synaplan-core` 315 tests; `cargo clippy --workspace
--all-targets -- -D warnings`; `make guard-no-shell`.

SV2 is [synaplan#3629](https://github.com/metadist/synaplan/pull/3629). The
event of `read_document` carries no detail: the call names a file by its
number (`02` §2). Once the workspace runs it, a search or a page read by the
workspace is listed while it runs; nothing in the app changes for that.

## 2026-12-09 — W1, second review of #60

Four more points, all about Stop and the words of thinking:

- A second stretch of thinking showed the words of the first until its own
  arrived, and for good when the model kept its words to itself. A `think`
  step now starts with no words.
- Stop while the question was saved and read was lost: the app clears the
  Stop of the turn before when it starts one. The window now sends nothing
  after such a click and ends the turn as stopped. In the app a plain chat
  turn starts before it asks for the model list, and both kinds of turn ask
  nothing when they were stopped while they were prepared.
- Stop waited for a workspace that took the connection and did not answer.
  The wait for the first answer looks at the Stop flag like the read of the
  stream does (`http::unless_cancelled`), for plain chat and skill turns.
- A stopped skill turn that had written a file held the composer until the
  file had its copy in the workspace. That copy is now made after the send
  command has returned.

Held by tests: `ChatView.spec.ts` (Stop before a question and before a
picture went out; each stretch of thinking with its own words), `http.rs`,
`messages.rs` and `agent.rs` (Stop against a server that never answers).
Not walked in the browser: the stand-in has no slow preparation and no
silent server, and what the person sees is the "Stopped" line walked before.

A third look at #60 found the wait this left open: the request for the model
list at the start of a plain chat turn did not look at the Stop flag. It
does now (`fetch_catalog_unless_cancelled`), held by a test against a server
that never answers.

A fourth look asked for the thinking of a round to go back to the model
with the result of a local step. It does not, and that is now written down
and held by a test (`echo_leaves_every_thinking_block_out`): a signed block
holds for the conversation its provider saw, the workspace runs rounds of
its own inside one answer, and the app never receives them. The comment in
the stream reader that said the block is sent back was wrong and is
corrected.

Open, for the workspace: a model loses its earlier reasoning when a local
step ends a round, and a model with a fixed thinking budget answers the
rest of that turn without thinking. To send thinking back, the workspace
has to keep the conversation the block was made in, or tell the provider
to drop a block that no longer fits. Not a change for this app alone.
