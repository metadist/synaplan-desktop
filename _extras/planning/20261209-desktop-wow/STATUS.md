# Desktop WOW — status

Every result here names the command and the commit it came from. A walk is a
dated entry, not a chat message.

| Step | State | Pull request | Note |
| ---- | ----- | ------------ | ---- |
| W0 | in review | [#58](https://github.com/metadist/synaplan-desktop/pull/58) | This plan |
| SV1 | in review | [synaplan#3620](https://github.com/metadist/synaplan/pull/3620) | Model facts in the desktop catalog (synaplan) |
| SV2 | in review | [synaplan#3629](https://github.com/metadist/synaplan/pull/3629) | Opt-in activity events (synaplan) |
| W1 | in review | [#60](https://github.com/metadist/synaplan-desktop/pull/60) | Steps of a turn and the receipt |
| W2 | in review | [#62](https://github.com/metadist/synaplan-desktop/pull/62) | Model facts, picker, thinking level, measured speed |
| W3 | in review | [#63](https://github.com/metadist/synaplan-desktop/pull/63) | The parrot |
| W4 | in review | [#64](https://github.com/metadist/synaplan-desktop/pull/64) | Website of several pages, opened in the browser |
| W5 | in review, four parts | [#65](https://github.com/metadist/synaplan-desktop/pull/65), [#66](https://github.com/metadist/synaplan-desktop/pull/66), [#67](https://github.com/metadist/synaplan-desktop/pull/67), [#68](https://github.com/metadist/synaplan-desktop/pull/68) | #65: a more comfortable chat (links and sources, calm scrolling, ask again, next steps). #66: the guided start (what a project is for, ideas to start with). #67: Continue for an answer that was cut off. #68: Edit on the last message |
| W6 | not started, two decisions open | — | Local gateway for Claude Code. See "W6: why it has not started" |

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

## 2026-12-09 — W2 built and walked

A model now says where it runs, what it costs, how good it is and how fast
it answered on this computer, or says that the workspace does not publish
it. `02` §4 has the rules: what counts as a measured turn, the "Europe"
list (European Union and European Economic Area, as in §5), the cost of
"ten pages read, one written" and its three bands.

- Models: under each pick stands its card. "Compare models" opens every
  model of that use with the same card, a search by name and the filters
  the facts can feed. The list keeps the workspace's order.
- Chat: the model chip names the place, and the composer has a "Thinking"
  control for a model that takes a level. The level is kept on the project
  and sent with every chat turn and every round of a skill turn, when the
  catalog lists it for the Chat model, as `output_config.effort`.
- Speed: the app measures plain chat turns and keeps the last twenty per
  model in `model-speed.json`, numbers only.

Walked in Chromium against the dev server with the demo stand-in, which now
serves a model list with facts, a speed file and the thinking level:

1. Chat with a model in Germany that takes three levels: the chip says
   "· Germany", the control offers "Model decides, Low, Medium, High". A
   question without a level goes out without one. "High" is set, the next
   question carries it.
2. Models: the card says "Germany", "Medium · about $0.03 to read ten pages
   and write one", "9 of 10", "Fast · about 45 words a second, first word
   after 0.8 s (from 12 answers on this computer)".
3. "Compare models": six filters, four models. "Runs in Europe" leaves
   three, with "Own machines" one. A search that finds nothing says so, and
   "Show all" brings the four back. "Use this model" on the local model
   closes the list, and the slot and its card show it.
4. Back in Chat: no "Thinking" control for that model, the chip says
   "· own machines", and the next question goes out without a level.
5. The first model again: the control is back and not set. The level did
   not return by itself.
6. "High" set, then a model that takes "High" and "Maximum": the level
   stays.
7. The same in German: "Standort Deutschland", "Mittel · etwa 0,03 $, um
   zehn Seiten zu lesen und eine zu schreiben", "Läuft in Europa".
8. A list without facts: the notice, no card, no "Compare models", and the
   pick still changes. No list at all: only the notice that was there
   before.

No error on the console in any of the four runs.

The walk found one thing in the stand-in, repaired here: it handed the
window the objects it keeps, so a change it made later was not drawn. The
real bridge hands out copies, and now the stand-in does too. A test found
one thing in the control: after a save that failed it still showed the
level that was clicked. It now shows the level of the project.

What the walk cannot show: the line of the debug log (`effort=high` in
"turn start") is written by the app itself, which the stand-in replaces.
`messages.rs` and `agent.rs` test that the body carries the level, and
`catalog.rs` that it is sent only when listed.

Commands at the head of this step: `npx vitest run` 387 tests in 49 files;
`cargo test -p synaplan-core` 329 tests; `cargo clippy --workspace
--all-targets -- -D warnings`; `make guard-no-shell`.

## 2026-12-09 — W2 after its review

Five points of the review of #62:

- Stop during the request for the model list was cleared by the start of
  the turn. Both kinds of turn now start before that request (see the second
  review of W1 above, merged in here).
- A price with an amount or a unit missing read "not priced by the amount of
  text". Only a unit that is named and is not `per1M` says that now; an
  incomplete price reads "no price published".
- The comparison was called a dialog and did not hold the keyboard. It does
  now (`useModalFocus`): the page behind it is `inert`, Tab goes round
  inside, and the focus returns to "Compare models" when it closes.
- The Models screen is kept alive and read the speed once. It reads it again
  on every return.
- The stand-in kept the objects the window handed in, so a saved chat could
  not be opened again. Arguments now cross it as a copy, like answers.

Walked in Chromium: a chat is saved, a new one started and the first one
opened again; "Compare models" opened with Enter, fourteen Tabs stay inside
the dialog, Shift+Tab from "Close" lands on the last "Use this model",
Escape closes and the focus is on "Compare models"; with the dialog open the
select behind it takes no focus. No error on the console.

Commands at the head of this step: `npx vitest run` 394 tests in 49 files;
`cargo test -p synaplan-core` 334 tests; `cargo clippy --workspace
--all-targets -- -D warnings`; `make guard-no-shell`.

A second look at #62 added three points, repaired the same way:

- A Chat model with a speed measured here and no published fact had no card,
  so its speed was nowhere. The card is shown for it, in the row and in the
  comparison.
- The chat screen read the model list once per project. A read that failed
  is now repeated when the person comes back to the chat.
- The open comparison made the whole page inert, and with it the question
  the app asks when its window is closed. That question now closes every
  such dialog first (`dismissModals`).

Both requests for the model list at the start of a turn end on Stop (merged
in from W1). `npx vitest run` 398 tests in 49 files; `cargo test -p
synaplan-core` 335 tests.

A third look at #62: with a list that carries no facts, "Compare models"
stayed hidden even when Chat models had a speed measured here, so the
comparison by speed could not be reached. The button is now offered when
any Chat model on the list was measured, the pick or another. Held by a
test in `ModelsView.spec.ts` and walked in the browser: no button with
nothing measured; with one other model measured, compare, filter by "Fast
here", use it, pick the earlier model again.

## 2026-12-09 — W3 built and walked

Models has a card "Help me choose". Three questions (what the project is
for, where the models may run, what matters most) give a team: one model
for each use, with the reasons in words. Nothing changes until "Use this
team", which writes the whole team in one update; "Undo" gives back what
the project held. A question in the person's own words is answered by the
Chat model of the team, and the line under the field names that model and
says what is sent. `02` §5 has the rules as built.

- The rules are the app's (`consultant.rs`): a place the person rules out
  leaves a model out, also when the workspace does not say where it runs,
  and the card says how many were left out for that reason. A use where
  nothing fits is named and not filled with something else.
- A reply of the model can change a pick only to a model that is on the
  list, ready, for that use and inside the chosen place.
- A reason is said only where it is true: "Ranked highest by your
  workspace" is for the first model of the list that fits. A model picked
  from further down because the work needs one that thinks says that.
- The chat's "no Chat model" line has a second link, "Help me choose",
  which opens Models with the card unfolded.
- "Undo" is offered only while the project still holds what the team
  wrote. A model picked by hand afterwards is the newer wish, and Undo
  would write the old models over it.

Walked in Chromium against the dev server with the stand-in, which gives
scripted teams (the rules themselves are held by the tests of
`consultant.rs`):

1. Models: the card is folded and has asked nothing. "Start" shows the
   team the project already uses, and "Use this team" is off.
2. "Legal work", "Only in Europe": Thinker for Chat with "Ranked highest by
   your workspace", "Runs in Europe", "Thinks before it answers"; "Thinking
   level for Chat: High"; "Nothing has changed yet." The Chat slot below
   still shows the earlier model.
3. "Use this team": the slot shows Thinker, the card says the project
   already uses the team. In Chat the chip names Thinker and the level is
   High.
4. "why not the cheaper one?": an answer, and under it "Answered by
   Thinker". The stand-in recorded the three answers, the question and the
   language, and nothing else.
5. Arrow keys move through the choices of a question. A new answer drops
   the reply and gives a team that can be used.
6. "Undo": the earlier model is back and the level is not set.
7. "Only on our own machines": Cellar for Chat, and Documents is named as
   a use where nothing fits.
8. Folded and unfolded again: the answers are kept.
9. In German: questions, reasons and level in German, no key drawn.
10. A list without facts: the workspace's own recommendation with "anywhere";
    "Only in Europe" finds nothing, says that four models were left out
    because the workspace does not say where they run, and has nobody to
    ask.
11. A project without a Chat model: "Help me choose" in Chat opens Models
    with the card unfolded; using the team gives the chat its model.

No error on the console in any of the four runs.

What the walk cannot show: the question as the app sends it, and the check
of the model's reply. `messages.rs` tests the body (the system text, no
tools) and `consultant.rs` the table of facts, the refusal of a pick outside
the place and the reading of the reply.

Commands at the head of this step: `npx vitest run` 427 tests in 52 files;
`cargo test -p synaplan-core` 353 tests; `cargo clippy --workspace
--all-targets -- -D warnings`; `make guard-no-shell`.

## 2026-12-09 — W3 after its review

Four points from the review of #63, all taken.

- **Two saves at once.** The team and a pick made by hand each write the
  whole set of models, so a pick made while the team was on its way could
  be written over, or the other way round. The project store now says
  while a save of the models is on its way. The slot rows, the comparison,
  the research roles, "Use this team" and "Undo" wait for it. The research
  roles had no error line of their own; a save of theirs that fails now
  shows in the line of the screen.
- **A model list that never comes.** The client gives up on a connection
  that does not open, and on nothing after that. The consultant's lookup
  now ends after 30 seconds as a workspace that was not reached, and the
  card offers "Try again".
- **The next question went to the wrong model.** After an answer had moved
  the Chat pick, the line under the field named the new model, and the app
  asked the rules' first one about the rules' first team. A question now
  carries the team on screen. The app checks each of its picks like a pick
  of a model, asks the Chat pick of that team, and tells it that team.
- **Undo gone with the team.** When the team could not be worked out
  again, Undo and the error of a failed save were hidden with it. Both are
  drawn on their own now.

Also: the card kept no distance to the first row under it.

Walked again in Chromium, the eleven steps above and these:

12. An answer moves Chat from Thinker to Swift. The line under the field
    says "Swift answers." The next question goes to Swift, with Swift as
    the Chat model of the team it is told. The project is unchanged.
13. "Use this team" with the save held back: every row and "Compare
    models" are off, and come back when the team is there.
14. A pick by hand with the save held back: "Use this team" is off until
    it is there. Undo is then no longer offered.
15. The team in use, then the workspace out of reach and another answer:
    no team, the error with "Try again", and "Undo", which gives back what
    the project held.

No error on the console in any of the six runs.

A second look at the same point found one writer the guard did not see:
the workspace's defaults for a new project. The app read the project,
waited for the model list, and wrote the models it had read; a team put to
use in between was written over. The defaults now count as a save of the
models in the store, the app reads the project again once the list is here
(`catalog::apply_defaults`), and that lookup ends after 30 seconds too.

A third look found that the question could reach another provider than
the one the card names. The app asked for a model by the provider's id
alone, the middle of its catalog key. A workspace lists the same id under
more than one provider (seen on a real one: one open model at a provider in
the United States and at one in Europe), and its lookup by id takes
whichever row comes first. Every turn was sent that way, not only the
consultant's question.

A model is now asked for by its catalog key, in a chat turn, a skill turn
and the question. The workspace looks a key up first, so the provider is
the one picked. That lookup does not cover a model an admin added, and the
workspace then answers "no such model". Only then the app reads the list
and asks once more by the provider's id, and only when the list holds the
key and shows the id for one provider (`ModelCatalog::bare_id_of`). A
skill turn keeps that name for its later rounds. An id two providers list
is never asked for in place of a key: the refusal stands. The same change
lets a model whose id holds a colon answer at all, because the middle of
its key is not its id.

A question to the consultant with a chosen place is stricter still. The
workspace's operator can point an id at another model, and no list shows
that. Such a question is asked by its key and under no other name; when the
workspace does not know the key, the card says that the model is not
available.

What the app cannot see is a model the workspace holds but does not list.
The whole of this belongs in the workspace: a key should be looked up among
all its models, not only the ones it shipped with. Noted for the owner.

A fourth look was at the note under the question, "Nothing from this
project is sent". The app sent nothing, but a workspace whose operator
turned context on searches the account's files for every call that names
no knowledge folder, and adds the passages it finds to what the model
reads. A project turn names its folder, so only the question was open to
this. It now tells the workspace to add nothing of its own
(`x-synaplan-context: off`, `consultant::question_turn`). The workspace
reads that word before it searches, and then adds nothing.

A fifth look, from the review of the step after this one, was at the
thinking level in an answer. The model is told to leave the level empty
when none should be set, and the app read an empty level as no word at all:
the level of the rules came back. An empty level now takes the team's
level away. A team shown without a level says so with the next question,
so the rules do not bring it in again behind the person. A reply that says
nothing about the level, or names one the Chat model does not take, leaves
the level that was there, as before. `cargo test -p synaplan-core` is at
369 tests with this.

Not walked in the window: nothing on screen changes. Held by tests against
a scripted workspace: the key alone when it is known; the id after a
refusal when one provider lists it; the refusal when two do, when the model
is gone, when the list does not come, when the id is refused too, and when
the turn was promised to one provider; and the later rounds of a skill
turn. Held by tests of the headers: every question carries the word,
whatever the answers are, and a project turn does not.

Commands at the head of this step: `npx vitest run` 436 tests in 52 files;
`cargo test -p synaplan-core` 368 tests; `cargo clippy --workspace
--all-targets -- -D warnings`; `make guard-no-shell`.

## 2026-12-09 — W4 built and walked

"Create a website, that looks like Tiffany.com but sells furniture" now
ends in a site of several pages that opens in the browser by itself. `02`
§6 says what a site turn is, what the check reads and what the window gets.

How it runs. The message is taken as a request for a website by a rule of
words in five languages (`site_request.rs`), or by `/site`. The turn has
the file tools and no program, so it asks for no consent. The pages go to
`out/sites/<name>/` in the project. When the model stops, the app writes
its policy line into every page and reads the folder: a missing first
page, a link that leads nowhere and anything that would load from outside
go back to the model, at most twice. The answer then carries one card for
the whole site, and the app opens the first page in the browser when its
one rule holds (`SiteReport::may_open`).

The policy line was tried with a control in three browsers
(Chromium, Firefox, WebKit, each opening a page from `file://` that asks a
counting server for a style sheet, a picture and a `fetch`): without the
line the server counts three requests, with it none, and the page's own
style sheet and pictures still load. The policy in that control is the
text of `site::POLICY`.

Walked in Chromium against the dev server with the demo stand-in
(`tests/demo/fake-tauri.js`):

1. The sentence above in a new chat. The steps name each page as it is
   written, then "Checking the website". The answer carries one card: the
   title of the site, "3 pages", the pages by title and file, a drawing of
   the first page, and "Checked: every link leads to a page of this site,
   and nothing loads from outside its folder." The app opened the site
   once. No card for a single file.
2. "Add a page about our workshops" in the same chat. The turn went to the
   same site, named by its card. The card shows four pages, and the site
   opened again.
3. "Which fonts did you use?" in the same chat. The answer came from the
   same turn kind, nothing was written: no new card, no browser.
4. "Open in browser" on the card opens through the app; "Show in folder"
   shows the first page in the file manager.
5. Settings, "Open a finished website in the browser" off. A new chat
   built a new site, nothing opened by itself, and the card's button
   opened it.
6. A site with a remote font and a link to a page that is not there. The
   card names both, file by file, under "The app does not open this site
   yet", the button is off, and nothing opened.
7. German: the card and the setting are worded in German.

No error on the console in any of them.

After the walk, a look at the check as a reviewer would read it found a way
around it. A page could link to a file that is on disk and that the check
never read: a hidden file, one in a folder deeper than the app reads, or a
page under another extension (`.xhtml`, a name without one). A link now
leads only to a file the check reads or to one that loads nothing (a
picture, a font, sound, video, plain text). Anything else counts as a link
that leads nowhere, and the card says "not there or cannot be checked". An
`.xml` file is read like a drawing, and the style sheet an XML file asks
for (`<?xml-stylesheet href>`) is read as something it loads. The walk was
run again after that change, with the same result.

Limits, said plainly:

- The rule that takes a message as a request for a website is a rule of
  words. "Make my website faster" in a new chat builds a site. A chat that
  built a site takes its next messages as changes of that site.
- A drawing (`.svg`) or an `.xml` file has no place for the policy line.
  It is held by the scan alone.
- Not walked: a chat opened again after the app was closed. The card reads
  its site from the folder each time it is drawn (`SiteCard.spec.ts`).
- The model cannot remove a file. A file that keeps a site shut and that
  it cannot write again in a better way stays until the person removes it.
- Not run against a real model: the workspace of the test account answers
  that its gateway is off. The turn is held by tests against a scripted
  workspace (`agent.rs`: the fix list goes back, at most twice, and a turn
  without the hook runs as before) and by the walk above.

Commands at the head of this step: `npx vitest run` 461 tests in 53 files;
`npm run lint`; `npm run type-check`; `cargo test -p synaplan-core` 399
tests; `cargo test -p synaplan-desktop` 7 tests; `cargo clippy --workspace
--all-targets -- -D warnings`; `make guard-no-shell`.

## 2026-12-09 — W4 after its review

Six findings on #64, all taken. Three of them were ways around the gate,
so the gate changed, not only its edges. `02` §6 says the rules as they
are now.

**A site runs no script.** The policy let a page's own script run and the
scan looked into it for addresses. No reading of script can tell where it
sends the browser: `location.replace('https:' + '/' + '/…')` passed. The
policy now says `script-src 'none'`. The scan no longer reads what script
says; it names the files that hold any (`SiteReport.script`). That keeps no
site shut: the model is asked to take it out in the fix rounds, and the
card says "Found script in … A site opens with script turned off, so
whatever is built with it does nothing." The instruction asks for menus,
tabs and effects in HTML and CSS.

**The line stands where nothing can hide it.** It was written as the first
element of `<head>`. A page can open something before its head that makes
a browser read the line as text. The line now stands at the very top of
the file, after a byte order mark, blank space and a leading doctype only,
together with `<meta charset="utf-8">`. Every other `<meta http-equiv>` is
taken out, except a refresh, which stays, is named, and keeps the site
shut. A page counts as sealed when the line is there and the text
`http-equiv` stands nowhere else in the file.

The control was run again with the new line and place (Chromium, Firefox,
WebKit; a page opened from `file://`). The open page reaches the counting
server five ways: a style sheet, a picture, a script file, a `fetch`, and
script that sends the browser to another address. The sealed page reaches
it in none, in all three browsers. It is drawn in standards mode, keeps
its `lang`, its own sheet and picture load, and a click on a button with a
handler or on a `javascript:` link does nothing.

**The rest of the gate.**

- No link leads to a drawing: opened by a link an `.svg` is a document
  with no policy line. A page shows it with `<img>`. An `.xml` file is no
  file of a site any more.
- The first page must be one the check read. `index.html` past the 400
  files the scan walks is on disk and is no first page.
- The preview is written up to 1.5 MB and no further. The count runs
  before each style sheet is written in, so a page that links one large
  sheet a thousand times costs nothing.

**"The website" is the one at hand.** "Make the website blue" in a chat
that built a site started a second folder. The rule of words now also
says which site a request is about: `site` for one that is not there yet
("create a website", "another website", `/site`), `site_change` for one
the message speaks of as being there ("the website", "my website", "die
Webseite", "web sitesini"). The second goes to the site this chat built,
and builds one only where the chat built none.

**No question about programs before a website.** In a project with skills
and no consent yet, the consent dialog came up before the turn was known
to be a site turn. The window now asks first whether the message is a
site turn and sends it without the dialog. Other work in that project
asks as before. The dialog moved into `ExecutionConsentDialog.vue`
unchanged in looks and answers, which also brings `ChatView.vue` from 589
to 568 lines.

Walked again in Chromium against the stand-in, the steps of the entry
above and three new ones:

- "Make the website blue" in the chat that built the site: the turn went
  to that site, named by its card, and no new folder was asked for. The
  card of that turn says "Found script in contact.html …" and Open is on.
- A project with a skill turned on and no consent given: "Create a
  website, that looks like Tiffany.com but sells furniture" and then "Add
  a page about the workshop" both ran as site turns, and no dialog came
  up.
- "Summarise report.pdf" in that same chat: the dialog came up with "Not
  now" in focus, Escape closed it, nothing was sent and the text stayed
  in the box.

No error on the console.

A second review of the same head found five more points. Four are taken,
one was tried and stands:

- **A sites folder that leads elsewhere.** Where `out/sites` is a link to
  another folder, the app took that folder for the project's and would
  have sealed pages in it. The sites folder must now be the project's own
  (`site::sites_root`); a link holds no site, and a site turn ends with a
  plain message before it writes.
- **An animation that changes a link.** A drawing in a page can point a
  link at another address over time (`<set attributeName="href">`), with
  script turned off. Tried in Chromium, Firefox and WebKit: a link written
  as `href="#"` was moved to a drawing in the folder, a click opened it as
  a document of its own, and its script reached the counting server. The
  scan now names an animation of any attribute that holds an address, and
  such a site stays shut.
- **A chat switch while a message is read.** In a project with skills the
  app first reads what a message asks. A new chat started in that moment
  got the message. It is now dropped when the chat on screen is no longer
  the one it was written in.
- **An empty thinking level in an answer** belongs to W3 and is fixed
  there (#63, `9fd3f0d`); this branch holds it by merge.
- **A doctype with `>` inside a quoted identifier** (`<!DOCTYPE html SYSTEM
  'x>y'>`): the review took the line after the first `>` to be inside the
  doctype. Tried in the same three browsers: each ends the doctype at the
  first `>`, as the HTML standard says, the line that follows is in the
  head as the policy of the page, and the page's script does not run.
  Nothing changed but a test and a sentence in `seal_at` that say so.

`cargo test -p synaplan-core` is at 408 tests with these, `npx vitest run`
at 470 in 54 files.

A third look, from the review of #65, went one folder up:

- **A project folder or an `out` that leads elsewhere.** A site turn
  already refused both before it wrote (`create_dirs`). Reading a site,
  drawing its preview and opening it did not ask: with `out` as a link to
  another place, opening a site there would have written the app's line
  into pages outside the project. These three now start from
  `ProjectStore::own_out_dir`: the project's folder and its `out` are real
  folders inside the projects home, or the project has no site. Nothing is
  created by the question. Core is at 410 tests.

A fourth look, from the last review of #64, was at the name of a new site:

- **Every name taken.** A new site goes to `out/sites/<name>`, then
  `<name>-2` up to `<name>-999`. With all of them in use the function gave
  the first folder back, and the turn would have written a new site over
  the oldest one of that name. It now gives no folder, and the turn ends
  with `site_names_used_up` before anything is written; the text says what
  helps: other words, or one old site less. A name held by a link that
  leads nowhere counts as taken too, where it used to look free. Core is
  at 412 tests.

A fifth look, from the reviews of #65, #66 and #67, was at which message
is a site turn at all:

- **A sentence that says not to.** "Do not create a website; summarize
  notes.md instead" was read as a request for a site: a verb of making and
  a website were enough. A word of saying no at the verb or at the website
  now takes the request back, in the five languages; the table is in
  `02_contracts.md`. A comma parts a "no" from the verb after it, so "No,
  create a website" still asks for one, and "a not too loud website" and
  "a no-frills website" are websites. Where the rule is unsure it does not
  build: the next message can ask again, and a site built by mistake opens
  a browser.
- **A program or a data file in a chat that built a site.** Every later
  message of such a chat is a turn about its site, unless it names a file
  that is no page. Only documents counted as such files, so "Run
  analyze.py" went to the site turn, which offers neither skills nor
  programs. Programs and data files count now too. They do not switch the
  file tools on by themselves: those read documents.

Core is at 415 tests, `npx vitest run` at 473 in 54 files.

A sixth look, from the next review of #64, was at where a site turn may
write:

- **Beside the folder.** A site turn ran with the write policy of every
  turn: the whole `out` of the project. A page written to `out` itself
  became a card of its own, and its Open went past the seal and the check
  of the site. With nothing written into the folder the check did not run
  at all. The policy of a site turn is now built after its folder is
  there, and writes into that folder only (`build_folder_tool_policy`).
  What may be read, and what is denied, stays. A refused write tells the
  model where this turn writes. Core is at 416 tests.
- **A command before the words.** The website rule was asked first, so
  `/tts Create a website for my bakery` built a site instead of reading
  the sentence aloud, and `/doc Write a website specification` did too.
  A command at the start of a message now decides before its words are
  read. The decision moved from the command of the app into the core
  (`generation::requested_kind`), where the tests of CI hold it. Core is
  at 418 tests.

A seventh look, from the review of the fifth:

- **A file of R with a short name.** To keep "J.R. Smith" from being a
  file, every name of one letter before `.R` was thrown out, and "Run x.R"
  in a chat with a site went to the site turn, which runs nothing. Now
  only initials are left out: capitals with full stops between them and a
  name after them. That also catches "J.R.R. Tolkien", which the first
  rule took for a file. Not seen: "Run X.R. Then plot it", where a file
  with a capital for a name ends one sentence and the next begins. The
  window is at 474 tests.

An eighth look, from a review further up the stack (#66), at the time
between a write and the check:

- **A page was raw until the model stopped.** The seal and the check ran
  when the model stopped. In a later turn of a chat whose site was already
  open in the browser, a page the model had just written lay in the folder
  as the model wrote it. A reload in that moment, or a click on a link,
  loaded it without the line: script would have run, and a page could have
  loaded from outside.
- **Now a file is fit to be loaded when it reaches the disk**
  (`site::for_disk`). A page is sealed before it is written. A page that
  cannot be sealed is refused, and the page on disk stays as it was. A
  drawing can be opened as a document of its own and has no place for the
  line; what became of it is in the ninth look. A file of a kind the
  check does not cover is refused: opened by a link it would be a page
  nobody read. The model is told why, by name, and writes again. Fix
  rounds go the same way.
- **Not built: a second folder that is swapped in.** The review proposed
  to write into a staged copy and to publish it whole. That would also
  hide a site that is half changed, but what was asked for, no script and
  nothing from outside before a check, is held by the line, and the line
  is now on a page from its first byte. A swap of folders can fail half
  way where a browser holds a file open.
- What the check still finds only at the end: a link to a page that is
  not there yet, and an address in a page or a sheet that the line makes
  the browser refuse. A reload in the middle of a turn can show a site
  that is half changed. Core is at 424 tests.

A ninth look, from the review of the eighth, at three ways around the new
rule:

- **A link inside the folder.** The rule went by the name the model gave.
  With `draft.txt` a link to `index.html`, a write to the first was plain
  text by name and landed in the page, unsealed. The write is now resolved
  first, with every link on its way, and the rules go by where it lands
  (`tools::write_destination`). Through such a link a page is still
  sealed, and what no page may hold is still refused.
- **A drawing by itself.** The first form let a drawing through when a
  reader of its text found no script and nothing remote in it. A drawing
  opened by itself is a document of its own, and the review named three
  ways past such a reader: script under a prefix bound to the namespace
  of drawings, an address under a prefix bound to that of links, and a
  page inside the drawing with script in a `data:` address. A reader of
  text cannot rule all of that out. So a site turn writes no drawing as a
  file of its own any more: it is told to draw in the page, as inline
  `<svg>`, which is what its rules asked for from the start, and where
  the line of the page holds it. Kinds a turn cannot write as text
  (pictures, fonts, `.pdf`) are refused with it.
- **A drawing that is already there**, put into the folder by the person,
  is read without its prefixes now, and a document inside it counts as
  script. That is the reader doing better, not a promise: no link leads
  to a drawing, and a page shows one with `<img>`, where nothing in it
  runs.
- Not covered: a hard link. Two names for one file cannot be told apart
  by their paths. Core is at 426 tests.

A tenth look, at the names of files in a message:

- **A name in backticks.** "Run `analyze.py`" named no file: the backtick
  of code was no quote to the rule, and neither was a closing typographic
  quote. In a chat with a site the message went to the site turn. A file
  name may now stand in plain or typographic quotes or in backticks, for
  the site rule and for the file tools alike.
- **Capitals after a word that asks for a program.** "Run X.R. Then show
  me the plot" was the case the seventh look left open. After a word that
  asks for a program or a file ("run", "source", "starte", "ejecuta",
  "lance", "script", …) capitals with a full stop name a file. "A quote
  by J.R. Smith" is still a person. What stays: a capital file name after
  another word and before a new sentence ("Use X.R. Then …"). The window
  is at 476 tests.

An eleventh look, from the reviews of the ninth and tenth:

- **A link in the folder, from either side.** Judging a write by where it
  lands was half of it. With `alias.html` a link to `notes.txt`, plain
  text written to `notes.txt` is a page under the other name, and the
  rule for the one name does not see the other. So a site turn writes
  nothing while its folder holds a link, anywhere in it, and names the
  link (`site::free_of_links`). The model cannot make a link; one that is
  there was put there, and the person is told to take it out. A link is
  told by where it leads, so a junction counts like a symbolic link.
- **A script that is to be run.** "Run analyze.js" in a chat with a site
  went to the site turn. `.js`, `.mjs` and `.cjs` now count as other work
  after a word that asks for a program, "node" among them. "In Node.js
  style" and "without menu.js" stay with the site.
- **The model picker and a change of screen.** The Models screen is kept
  alive. When something else showed another screen while the picker was
  open, the picker went on holding the page: nothing could be clicked.
  A dialog now lets go of the page and closes when its screen is put
  aside (`useModalFocus`).
- One finding of that review is answered in the next step: what a person
  types while a message is read is kept by the send gate of #65.

Core is at 428 tests, the window at 478.

Limits, said plainly, where they changed:

- A site has no script. A menu that needs it is built with `details`,
  `:hover`, `:focus-within` or `:target`, or not at all.
- Which site a request is about is a rule of words too. "Make the new
  website blue" is read as another site, because "new" says so.
- A drawing is shown, never linked. A site cannot offer an `.svg` or an
  `.xml` file as a page of its own.
- `<link rel="preconnect">` and `dns-prefetch` are held by the scan alone:
  no policy word covers them.

Commands at the head of this step: `npx vitest run` 469 tests in 54 files; `npm
run lint`; `npm run type-check`; `cargo test -p synaplan-core` 404 tests;
`cargo test -p synaplan-desktop` 7 tests; `cargo clippy --workspace
--all-targets -- -D warnings`; `make guard-no-shell`.

## 2026-12-09 — W5, first part: built and walked

Four of the six points of W5, each small and complete. `02` §7 says the
rules. Nothing in the app's commands changed: this part is the window's.

- **Links open.** A link in an answer was an ordinary link: the window
  itself followed it, and a window that has left the app has no way back.
  A click now opens the browser. A file name is no link any more:
  `summary.md` was drawn as a link, and `.md` is the domain of Moldova.
- **Sources.** Under a finished answer with web links: numbered chips with
  the name of each site, one for each page.
- **Calm scrolling.** New text follows only while the person is at the
  end. Further up, the view stays and "Jump to latest" appears.
- **Ask again and next steps.** A row under the last answer: "Ask again",
  "Shorter", "More detail", "As a table", and "Check the sources" where
  the project searches the web.

Two things found while building it:

- A view that follows by where it stands loses the end by itself: while an
  answer is written, the text grows between two looks. Following now ends
  only on a move upwards, which growing text never causes.
- In Chromium the view still moved up by itself at the end of a turn: the
  list of steps above the answer folds into one line, and the browser's
  scroll anchoring keeps the text in view by moving the view. The list
  turns that off, so only the person and the component move it.

Walked in Chromium against the dev server with the demo stand-in:

1. "How hard is oak?" with an answer that holds three links and two file
   names. The file names are text. Two chips for three links: two of the
   links lead into one page. A click on a link and on a chip each open the
   browser through the app; the window stays where it is.
2. A long answer of 150 paragraphs. At the end the view follows. After a
   scroll up to 400 px it stays there while more than 300 px of text
   arrive, and "Jump to latest" is shown. A click goes to the end, the
   button leaves, and the view is at the end when the turn is over, with
   the receipt and the row of next steps in view.
3. "Ask again": the long answer is replaced by a new one, and the question
   stands once.
4. With "half a thought" typed in the field, "As a table": "Show that as
   a table." goes out as the next message, the answer is a table, and the
   field still holds "half a thought".
5. German: the row and the sources are worded in German.

No error on the console in any of them.

Limits, said plainly:

- Not in this part: the purpose with its starters and first steps, edit
  and resend, Continue, and "turn into a document". Continue needs the
  app to tell the window that an answer was cut off, which it does not do
  yet.
- A next step is a sentence sent as the person's message. The model reads
  it like any other; nothing else tells it what "shorter" means.
- With scroll anchoring off, a person who reads further up sees the text
  move once when something above it changes its height. That happens at
  the end of a turn, when the steps of the answer fold.
- Walked in Chromium only, not in the WebKit window the app has on macOS
  and Linux.

Commands at the head of this step: `npx vitest run` 514 tests in 59 files; `npm
run lint`; `npm run type-check`; `npm run build`. No Rust file changed.

### W5, first part, after its review

The review found four points. All four are taken.

- **A row that borrowed the composer.** "Ask again" and a next step wrote
  their text into the composer, sent it, and gave the person's own text
  back afterwards. Whenever the message did not go out at once, the own
  text was lost: with no Chat model set, and behind the question about
  programs, whatever its answer. A switch of the project in that moment
  also put the borrowed text away as the draft of the project left. A
  message from the row now never touches the composer
  (`useSendGate.sendAside`).
- **An exchange put into the wrong chat.** "Ask again" took the last
  exchange out first and put it back when the question did not go out. With
  a switch of the project while the message was read, it was put back into
  the chat of the other project. Nothing is taken out ahead any more: the
  old exchange leaves in the moment the turn starts, so there is nothing to
  put back. The limit of the first part, that the old answer stayed next to
  the new one behind the question about programs, is gone with it.
- **A chat switch while a message is read** was already fixed in W4 (#64,
  `3ca435d`); this branch holds it by merge. The answer to the question
  about programs is held to the same rule now: it is dropped when the chat
  on screen is no longer the one the message was written in.
- **A project folder or an `out` that leads elsewhere** belongs to W4 and
  is fixed there (#64, `33a4f98`).

The way of a message to its turn moved out of the view into one place,
`src/composables/useSendGate.ts`, with tests of its own: from the composer
or from the row, read first where the project has skills, asked about
programs once, and sent only into the chat it was written in.
`ChatView.vue` went from 577 lines to 520.

Walked again in Chromium against the stand-in, the five steps above and a
sixth in a project with a skill and no answer about programs yet: with
"half a thought" typed, "Ask again" brings the question up while the answer
and the typed text stay; Escape sends nothing and both still stand; with
"Not now" the question goes out again, one answer replaces the other and
the question stands once; "As a table" behind the same question, dismissed,
leaves the typed text and the chat as they were. No error on the console.

Limit that stays: "not now" is no lasting answer, so a project with skills
asks about programs again at the next skill turn, also when that turn is
"Ask again".

Commands: `npx vitest run` 533 tests in 60 files; `npm run lint`; `npm run
type-check`. No Rust file changed in this step; `cargo test -p
synaplan-core` is at 410 tests with the merge of W4.

A second review of that head found two more points. Both are taken.

- **A gate that opened while the yes was written down.** After "Allow" the
  dialog was gone and the turn had not started while the answer was saved.
  A click on the row in that moment could bring up a second question, and
  the first turn would have started underneath it. The gate stays held
  until the answer is saved, and opens again when saving fails.
- **A message that grows after its turn.** The preview of a site loads
  after the turn is over, and it is 360 px tall. With the browser's
  scroll anchoring off, nothing kept the end in view: the newest content
  slid below the window while the view still counted as following, so
  "Jump to latest" did not appear either. The height of every message is
  now watched (`ResizeObserver`, with the messages that join later), and
  while the person is at the end the view follows that too. Further up it
  stays, as before.

Tried in Chromium, with a card of 360 px put into the last answer after
its turn: without the change the view stood 365 px short of the end
(1423 of 1788) and no button was shown; with it the view is at the end,
and a second card while reading further up moves nothing. The six steps
of the walk pass unchanged.

Only messages are watched. The welcome of an empty chat and the task
cards stand in the same list; a card that joins them late would otherwise
have moved an empty chat to its end and cut the top of the welcome.

A third review, of #66 and #67, found one more thing on the way of a
message. A message from the composer is read first in a project with
skills, and the person's yes to programs is written down before the turn
starts. In both waits the composer can be typed in. The turn then emptied
it, and what the person had written meanwhile was gone. It now gets back
what stood in it, unless that is the message that went out. Four tests
hold it: written on while the message is read, written on while the yes
is kept, emptied on the way, and sent as it stood. `npx vitest run` is at
548 tests in 60 files with the three the site rules gained.

A fourth review found the last way an answer could be lost. A question
asked again waits while it is read, or while the person is asked about
programs. With the Chat model taken away in that wait, the question still
went out: the old answer left the chat, and no new one came. The gate now
asks once more for a Chat model before anything leaves the chat
(`stillThere`). `npx vitest run` is at 550 tests in 60 files.

A fifth review found a yes that arrived late. While the person's yes to
programs is written down, they can open another chat, and Agents can hand
that chat a starter. The old yes then cleared the mark of that starter
before it found that its own message no longer goes out, and the starter
would have run as a plain turn. The mark is cleared only for a message
that goes out. `npx vitest run` is at 551 tests in 60 files.

A sixth review looked at a window that gets shorter. The list of messages
then loses height, and the end of the last answer is out of view, without
a scroll and without a message having changed. The view still counted as
following, so "Jump to latest" stayed hidden. The list itself is watched
now, once it holds a message, and a view that follows goes to the end
again; a reader further up stays where they are, and the welcome of an
empty chat is still read from its top. `npx vitest run` is at 558 tests
in 60 files with the four the site rules gained.

A seventh review looked at a chat that is put aside. The screens are kept
while another one is shown, and the list of messages then leaves the page.
It has no sizes there, which read like "at the end", and the browser
forgets where its view stood. A reader further up came back to the end of
the chat, in Chromium and in WebKit alike. A list out of the page is not
read and not moved now, and when it is back the view is put where it was:
at the end while following, else where the person read. An empty chat is
read from its top, also one that was emptied while the person was
elsewhere. Walked in both browsers: a reader at 240 px goes to Notes and
back and stands at 240 px with "Jump to latest" still offered; a chat left
at its end is at its end, and the next answer is followed. `npx vitest
run` is at 564 tests in 60 files.

Commands: `npx vitest run` 541 tests in 60 files; `npm run lint`; `npm run
type-check`.

## 2026-12-09 — W5, second part: the guided start, built and walked

Branch `feat/guided-start`, on top of `feat/comfortable-chat` (#65).

- **What a project is for.** The dialog of a new project asks: studying
  and writing, legal work, data analysis, or something else. The same
  dialog renames a project and can change the answer. The project keeps
  one word (`purpose`), or none.
- **Ideas to start with.** The empty chat shows four ideas for that
  purpose. A click puts the text into the composer with its first gap
  selected, so typing replaces `[topic]`; nothing is sent. What the person
  had typed stays under the idea.
- **Asked where it is missing.** A project that does not say yet, every
  project made before this step, is asked in its empty chat. "Change"
  asks again.
- **The consultant starts from it.** "Help me choose" opens with its first
  question answered by the purpose, until the person answers it.

Found while walking it:

- The view of an empty chat went to its end when the ideas appeared, and
  the top of the welcome was cut. The cause was in #65: the height of
  everything in the list was followed, the welcome included. Fixed there
  (`391c6d2`): only messages are followed.
- The stand-in handed over a new project without the fields the window
  reads (`assistantIds`), so a walk that made a project stopped with an
  error. It now builds a new project the way it builds the first two.

Walked in Chromium against the dev server with the stand-in:

1. A project without a purpose: the empty chat asks, with three choices.
   "Studying and writing" brings four ideas and names the purpose, and the
   view stays at the top of the welcome.
2. "Explain a topic": the text is in the composer, `[topic]` is selected
   and the composer has the focus. Typed over with "photosynthesis" and
   sent, the answer comes; the ideas are gone with the first message.
3. A new project "Case file" for legal work, from the dialog: its empty
   chat shows the four legal ideas. With "half a thought" typed, "Draft a
   letter" puts its text above that, `[recipient]` selected.
4. A new project "Sales data" for data analysis: on the Models screen
   "Help me choose" opens with "Data analysis" answered.
5. The project settings name the purpose. Taken back to "Something else"
   in the dialog there, the empty chat asks again.
6. "Change" in the chat marks the answer in force and takes a new one.
   German: the ideas and their heading are worded in German.

No error on the console. By keyboard the four choices of the dialog are
one group: Tab reaches it, the arrow keys move through it.

Limits, said plainly:

- No first-steps card. The plan had one with ticks for files, the first
  question, the first research and the first document. The pills over the
  chat already count chats, notes and files, and the window has no count
  of research runs or documents to tick the rest.
- A project with a skill turned on shows its task cards in the empty
  chat, not the ideas.
- An idea is a text for the person to complete. Nothing checks that a gap
  was filled before it is sent.
- The ideas were written by hand in five languages and not read by a
  native speaker of each.
- Still open from the plan of W5: edit and resend, Continue (the app does
  not tell the window yet that an answer was cut off), and "turn into a
  document".
- Walked in Chromium only.

Commands at the head of this step: `npx vitest run` 582 tests in 62 files;
`npm run lint`; `npm run type-check`; `cargo fmt --all --check`; `cargo
clippy --workspace --all-targets -- -D warnings`; `cargo test -p
synaplan-core` 413 tests; `cargo test -p synaplan-desktop` 8 tests; `make
guard-no-shell`.

### W5, second part, after its review

The review of #66 found two things in "Help me choose". Both are about the
first question following the project, and both were real.

- **A team still on its way.** The help, opened in a project for legal
  work, asks for a team. When a project for data analysis was opened
  before that team arrived, the first question stayed at "legal" and the
  late team was shown for the new project: the rule that follows the
  project looked only at a team on screen. It now looks at one on its way
  as well. The question follows, the team is asked for again, and the
  late reply is dropped by the count that already drops replies to older
  answers. Where no team could be worked out, the question follows and
  nothing is asked by itself; "Try again" asks for the project on screen.
- **A click on the answer already set.** The contract says that a click on
  the answer the project gave makes it the person's own. A choice sends
  `change` only when it changes, so that click never reached the rule.
  The choices now take `click` as well as `change`. A click on another
  answer sends both; the second finds the answer in place and works
  nothing out again.

Walked in Chromium against the dev server with the stand-in, with a gate
in front of the bridge that holds the consultant's reply and lists every
question to it:

1. A project for legal work: "Legal work" is set. A click on it asks
   nothing. With the project changed to "Data analysis" in its dialog
   afterwards, the answer and the team stay, and no question goes out.
2. Without that click, another project moves the answer to "Data
   analysis" with one question. A click on "Studying and writing" asks
   once, and so does the arrow key that moves the choice on.
3. Another project while the first team is held: the question moves, the
   second team is asked for, the first one arrives and is not shown, the
   second one is.

The unit tests send `click` and `change` by hand: their page is not part
of a document, and there a click on a choice sends no `change`.

Commands at this head: `npx vitest run` 586 tests in 62 files; `npm run
lint`; `npm run type-check`. No Rust changed.

## 2026-12-09 — W5, third part: Continue, built and walked

Branch `feat/continue-answer`, on top of `feat/guided-start` (#66).

An answer the model could not finish used to end with a sentence the app
wrote into it: "The answer was cut off. Ask to continue." The person then
had to type that request, and the sentence went back to the model as if it
were its own words.

Now the answer remembers that it was cut off (`outcome: "cut"`). Its
receipt says "Cut off", the row under it says "The answer was cut off."
and offers "Continue" first. One click sends one sentence as the next
message. The answer holds only what the model wrote. Nothing in the app
changed: it already reported the cut, and it keeps an outcome as text.

Walked in Chromium against the dev server with the stand-in, which can
now play a cut-off answer (`{ kind: 'cut' }`):

1. "Tell me about oak." with an answer that stops in the middle: the
   receipt reads "thinker · Cut off", the row reads "The answer was cut
   off." with "Continue" and "Ask again", and the answer ends with the
   model's last word.
2. With "half a thought" typed, "Continue": the sentence goes out as the
   next message, the rest arrives, the note is gone, "Shorter" and the
   others are back, and the typed text is still there.
3. German: "Die Antwort wurde abgeschnitten." and "Fortsetzen". A new
   chat and back to this one: the offer is still there.

No error on the console.

Limits, said plainly:

- Only a chat turn reports a cut. A skill turn and a site turn that run
  out of room end like any other.
- "Continue" is a sentence the model reads like any other. A model may
  still repeat a few words.
- A chat kept before this step keeps the old sentence in its answer and
  gets no button.
- Not built from the plan of W5: edit and resend, and "turn into a
  document". Edit and resend needs a state of its own (what is being
  edited, what happens to text already typed, when it ends) and is better
  built alone than squeezed in here.
- Walked in Chromium only.

Commands at the head of this step: `npx vitest run` 589 tests in 62 files,
with the four the review of #66 added;
`npm run lint`; `npm run type-check`; `npm run build`. No Rust file
changed.

## 2026-12-09 — W6: why it has not started

The plan puts a spike before the code of W6: forward one session through
the local stack with a desktop key, and stop if the workspace refuses.
Two things stand before that, and both are the owner's to decide.

1. **No workspace to try it on.** The workspace this work was tested
   against answers `403` to `/v1/messages`: "Messages gateway is disabled
   on this Synaplan instance". Every turn in these steps was walked
   against the stand-in for that reason. A gateway that forwards to
   `/v1/messages` cannot be tried there at all. It needs a workspace with
   the gateway turned on.
2. **A listener needs an HTTP server.** The app has none. The lock file
   already holds `hyper`, `hyper-util` and `http-body-util`, through
   `reqwest`, so no new package would come in. But the gateway would name
   `hyper` as a dependency of its own with its server side turned on, and
   `tokio` with `net`. A dependency is asked for first, by the rules of
   the repository. The other way, reading HTTP by hand on a socket, is
   not something to write for a port that forwards with the desktop key.

With both answered, W6 starts with the spike as planned.

## 2026-12-09 — W5, fourth part: Edit, built and walked

Branch `feat/edit-last-message`, on top of `feat/continue-answer` (#67).

A message with a slip in it had to be typed again, and the wrong answer
stayed in the chat and went back to the model with every later question.
"Ask again" could only repeat the same words.

Now the last message of the person has "Edit". The message goes into the
composer; a bar over it says that a send replaces the message and its
answer, and offers "Cancel". Changed and sent, it takes the place of both.
What the person had typed in the composer before is kept all the while and
comes back afterwards, or on Cancel and Escape.

The step the third part left out for want of a state of its own has that
state in one place: `useSendGate` already knew a message that takes the
place of an exchange ("Ask again"), and now also holds which answer is
being changed and what the composer held before. It ends by itself with
another chat, another project, or another last message.

Walked in Chromium against the dev server with the stand-in:

1. Two exchanges, "half a thought" typed: "Edit" stands under the last
   message of the person and under no other. It shows when the pointer is
   over the message.
2. Edit: "And beach?" is in the composer with the focus, the bar is there,
   the message and "Sand by the sea." are marked, the row under the answer
   is gone, and no turn has started.
3. Escape: the bar is gone, "half a thought" is back, the chat untouched.
4. By keyboard: Shift+Tab from the composer reaches "Edit", it shows with
   the focus, Enter starts the change.
5. Typed over with "And beech?" and sent: the old message and its answer
   are gone, the new answer arrives, "half a thought" is back.
6. "Cancel" in the bar gives the draft back. A new chat while a message is
   being changed ends the change and starts with an empty composer, and
   its first message is a new one.
7. German: "Bearbeiten", "Wird geändert" and the bar in German.

No error on the console.

In passing: "Copy" and "Keep" under an answer were invisible to a person
who reached them by Tab, because they showed only under the pointer. They
now show with the focus as well, like the new button.

Limits, said plainly:

- Only the last message. An earlier one would take every later exchange
  with it.
- A file a turn wrote stays on disk when its answer leaves the chat, as
  with "Ask again".
- A draft typed while a changed message is still read replaces the older
  draft from before the change.
- Still not built from the plan of W5: "turn into a document" and the
  first-steps card.
- Walked in Chromium only.

Commands at the head of this step: `npx vitest run` 640 tests in 64 files;
`npm run lint`; `npm run type-check`; `npm run build`. No Rust file
changed.

### W5, fourth part, after its review

The review of #68 found one thing, and it was real: a dictation and a
change did not know of each other.

- **A take wrote the old text back.** A take remembers the text it began
  in and writes that text, plus what it hears, with every word. Edit
  while a take ran put the message into the composer, and the next word
  wrote the draft over it. Escape or "Cancel" inside a change gave the
  draft back, and the next word wrote the message over it. Now the take
  is ended before the composer is given another text, in the one place
  that does so (`useSendGate`, `dropTake`). The composer lets a take that
  was ended write nothing more.
- **Its last words came late.** A take that was ended while it was
  finishing still handed its text over, and it set the microphone back to
  idle although the next take was already recording. `useDictation.stop`
  now answers `null` for such a take and touches nothing that belongs to
  the next one; the button hands nothing over for it. This was there
  before Edit: a change of project in that moment did the same.
- **The bar of a change** announced its "Cancel" button with its
  sentence. The sentence alone is the status now.
- **An error is no end of a take.** The first form of the fix let a take
  write nothing more once it had reported an error. A take whose
  correction fails still transcribes its recording and hands that text
  over, and it was thrown away. Only a take that was dropped, or is done,
  writes no more.

Walked in Chromium with its fake microphone, against the dev server; the
stand-in knows no dictation, so the walk plays one on top of it:

1. A take writes what it hears behind what is typed.
2. Edit while the take runs: the microphone is free, the message stands
   in the composer, and words that come late write nothing.
3. A take inside the change, then Escape: what was typed is back, the
   words of the first take included, and stays.
4. "Cancel" while a take is finishing: its last words arrive afterwards
   and write nothing. The chat still holds one message.
5. The next take records and hands its text over.

The same walk against the code before the fix stops at step 2.

Still open, said plainly: a take that is given up while it is only
starting comes up after all, as a take of the text the composer holds by
then. It writes no old text back.

### After the release of the steps: a site may run its own script

The owner's decision of 2026-12-10: the app is a tool for local work, the
person decides what is built, and a site that cannot hold a menu that
opens or a cart is limited for no good reason. So script is supported.

What changed:

- **The model may write script.** Plain script, in the page or in a `.js`
  file of the folder. The rules ask for it only where the site needs it,
  and for pages that read without it.
- **Two lines.** A page without script keeps the line it had
  (`script-src 'none'`). A page that holds script carries the same line
  with `script-src 'self' 'unsafe-inline'`. Which one follows the page as
  it is, at every write, at the end of the turn and when the site is
  opened.
- **Script goes back to nobody.** It is named on the card ("This site
  holds script (…). The check reads links and what a page loads, not what
  script does.") and keeps no site shut.
- **A module goes back to the model.** A browser loads no module from a
  folder (tried: Firefox does, Chromium and WebKit do not), so
  `<script type="module">` is on the fix list and, when it stays, on the
  card.
- **The window of the app runs none of it.** The preview is the drawing
  without script it was.

What it costs, said plainly. The step "A site runs no script" above stands
as it was found: no reading of script can tell where it sends the browser.
That is not solved, it is accepted. With the line for script, tried from
`file://` in Chromium, Firefox and WebKit:

- The page's own script runs, and `eval` is refused.
- Nothing arrives from a request, a socket, a picture, a style sheet, a
  script file from an address, a frame, a form or a prefetch.
- Script can send the browser to another address, in all three.
- A worker file in Firefox and a peer connection in Chromium and WebKit
  reach a server, and no line a page carries refuses them.

A site without script is as closed as before. A site with script loads
nothing from outside, and is no longer proof against script that means to
get out. The card says which of the two a site is.

Limits:

- Script reaches no server by the ordinary ways, so a site cannot call an
  interface on the web or load a library from an address. Data is written
  into the script.
- No module, no `eval`.
- A page that is drawn by script alone has an empty preview in the chat,
  and the check finds no link in what script writes.
- Not tried against a real model: the workspace of the tests still
  answers 403 on the gateway. The rules for the model are written, and no
  run of a model has followed them yet.
