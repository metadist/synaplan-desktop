# Desktop WOW — a research desk people enjoy

**Status:** Draft 2026-12-09, written from the owner's request of the same day
(quoted in §1). The owner is offline while it runs, so every decision in §3
carries a default. A default the owner overturns is a follow-up pull request,
not a blocker.
**Source of truth:** this folder, in `synaplan-desktop`. It is not a vendored
copy. The two server steps (SV1, SV2) are pull requests in `synaplan`.
**Goal:** A student, a lawyer or a data scientist opens Synaplan Desktop,
says what the project is for, and from then on can see what the app is doing
for them, understands which models work on their data and why, and gets real
things out of a chat: an answer with sources they can open, a document, a
website that opens in the browser.

| File | Role |
| ---- | ---- |
| `00_master_plan.md` | Start here: the request, what is wrong today, decisions, steps, how it lands, gates, risks |
| [`01_findings.md`](./01_findings.md) | Version 1.0 as it is, area by area, with file references |
| [`02_contracts.md`](./02_contracts.md) | The shapes to code against: catalog facts, activity events, project fields, the site report, the local gateway |
| [`03_sprints.md`](./03_sprints.md) | One brief per step: goal, touches, tests first, exit |
| [`STATUS.md`](./STATUS.md) | Step log. Every number names the command it came from |

---

## 1. The request

> "The synaplan-desktop is a nice Version 1.0 release now. But the WOW is
> still missing. I want you to expand the usability of the tool to represent a
> nice local research tool for students, lawyers and data scientists. The chat
> must be more informative. Right now only a second counter indicates
> progress, but not what is done. The model selection is completely
> complicated and users must know which is what. We need a frontier model
> consultant in the desktop app to help the user to choose (our parrot,
> maybe?), and I expect you to find at least 5 more important usability
> improvements. The effort of thinking for reasoning models must be
> configurable, the location might be important, or the speed. The tool must
> be able to create websites (with various subpages) with references to
> others. 'Create a website that looks like Tiffany.com but sells furniture'
> must lead to a clickable page, opened by a browser automatically."

Added the same day: *"Be a Claude Code proxy, with a config page, all requests
logged locally, and a mapping page: Fable 5.2 maps to Grok 4.7."* That is
step W6.

## 2. What is wrong today (short)

Details and file references are in [`01_findings.md`](./01_findings.md).

1. **The chat does not say what it does.** A turn shows one label and a
   seconds counter. While Synaplan searches the web or the project's files,
   the stream carries only keep-alive pings, so the app cannot know more.
   Thinking text is dropped. Once the answer is there, nothing records how it
   came about.
2. **The model screen is a list of ids.** Eight dropdowns of
   `providerId · name`, grouped by provider. Nothing says where a model runs,
   what it costs, how good or how fast it is, or whether it thinks first.
   The workspace knows all of that and does not send it.
3. **Thinking cannot be set.** The gateway honours a thinking level for three
   provider families. The app never sends one.
4. **"Create a website" produces source code in the chat.** No folder of
   pages, no check that the links work, nothing opens.
5. **A new project starts empty.** Nothing asks what the project is for, and
   nothing leads to the features that make a research chat professional:
   sources, the research run, turning an answer into a document.
6. **Small things that cost joy every day.** A link in an answer does not
   open. The view jumps to the bottom while you read. An answer cannot be
   asked again. A cut-off answer has no "continue". There is no next step
   offered after an answer.

## 3. Decisions

Each row has a default so the work can run unattended. `Owner` rows are the
ones most likely to be overturned.

| # | Decision | Default | Kind |
| - | -------- | ------- | ---- |
| 1 | Where do model facts come from? | The workspace. `GET /v1/models/catalog` gains optional fields (SV1). The app never keeps its own table of providers, countries or prices. Without the fields the app says so and hides the filters | Fixed |
| 2 | Where does speed come from? | The app measures it: time to the first word and words per second, per model, on this computer. The workspace has no speed figure | Fixed |
| 3 | How does the chat learn what Synaplan does on the server? | An opt-in stream event (SV2), asked for with `x-synaplan-activity: on`. Other clients see no change | Fixed |
| 4 | Which model answers as the parrot? | The Chat pick of the team the parrot recommends (`02_contracts.md` §5): chosen by the person's priority, inside the location the person chose. It need not be the strongest model: with a low-cost or fast priority it is a cheaper or faster one. With `europe` or `own` and no Chat model that fits, no question is sent and the panel says why. The panel names the model. Only the person's own sentence and the model list are sent, never project files or notes | Owner |
| 5 | Does the parrot need a model at all? | No. Three questions give a recommendation from rules, at once and offline. The model answers only free-text questions | Fixed |
| 6 | Where is the thinking level kept? | On the project, like web search. The composer shows it and changes it. Only levels the workspace lists for that model are offered | Fixed |
| 7 | May a chat turn pick another model than the project's? | No. The 2026-09-10 plan (§10, sovereign models) stays: one Chat model per project. So there is no "ask another model" button | Fixed |
| 8 | Where does a website go? | `out/sites/<name>/` in the project, as plain files: `index.html`, further pages, one stylesheet. No server is started | Fixed |
| 9 | May a generated site load things from the internet? | No. Pictures are inline drawings. Links to other sites are ordinary links | Owner |
| 10 | Does the site open by itself? | Yes, once the link check passes, and only in a turn where the person asked for a website. A switch in Settings turns it off | Owner |
| 11 | "Looks like \<a brand\>" | The site takes layout, colours and tone as inspiration. It gets its own name and wording and never a brand's name, logo or text. The instruction to the model says so | Fixed |
| 12 | New rail item for any of this? | No. The parrot lives on Models, the site in the chat, the local gateway under This computer | Fixed |
| 13 | New dependency? | None, in either repository | Fixed |
| 14 | W6: may the interface name another company's product? | Yes, on that one page, because the page is about that product. Everywhere else the copy rules of `05_ux_and_i18n.md` §2.1 stay | Owner |
| 15 | W6: default state | Off. Loopback only, a token of its own, bodies logged only when the person turns that on | Fixed |

## 4. Steps

Server steps are small and additive. The app works against a workspace
without them and says what it cannot show.

| Step | Repo | Title of the pull request | What the person gets |
| ---- | ---- | ------------------------- | -------------------- |
| W0 | desktop | `docs(planning): the desktop WOW plan` | This folder |
| SV1 | synaplan | `feat(desktop): model facts in the desktop catalog` | Nothing yet: the facts W2 and W3 show |
| SV2 | synaplan | `feat(gateway): opt-in activity events on the Messages stream` | Nothing yet: the steps W1 shows |
| W1 | desktop | `feat(chat): show each step of a turn as it happens` | A live list of steps in every turn and a one-line receipt under every answer |
| W2 | desktop | `feat(models): readable model facts and a thinking level` | Model cards with place, price, quality and measured speed; a picker with filters; a thinking level per project |
| W3 | desktop | `feat(models): the parrot recommends a model team` | Three questions, a recommended team with reasons, one button to use it, free-text questions |
| W4 | desktop | `feat(chat): build a website of several pages and open it` | A folder of linked pages, checked, opened in the browser, with a card in the chat |
| W5 | desktop | `feat(chat): a guided project start and a more comfortable chat` | Project purposes with starters and first steps; links that open; calm scrolling; ask again; continue; next-step chips |
| W6 | desktop | `feat(computer): a local gateway for Claude Code with model mapping and a request log` | Claude Code on this computer runs on the models the person maps, and every request is listed locally |

"At least five more usability improvements" are, counted: project purposes
with starters and first steps (W5), links and sources that open (W5), calm
scrolling with "jump to latest" (W5), ask again and edit-and-resend (W5),
continue after a cut-off (W5), next-step chips (W5), the receipt under an
answer (W1), speed measured on this computer (W2), step names in the
person's language (W1).

## 5. How it lands

- One step, one branch, one pull request against `main`.
- The desktop steps touch the same few files (`src/services/tauri.ts`, the
  five locale files, `commands/mod.rs`, the chat thread). Independent
  branches would conflict on every merge. So each desktop branch starts from
  the one before it, and every pull request still targets `main`, because
  CI and the Copilot review run only there. Until the earlier pull request
  is merged, a later one shows the earlier commits too. Each description
  says which commits are its own.
- **Merge in order, with a merge commit.** A squash of an earlier step makes
  the next "Update branch" conflict on lines both touched. The other safe way
  is to merge only the last pull request: it holds everything.
- SV1 and SV2 are independent of each other and of the desktop steps.
- A step is ready when Copilot has reviewed its head and **All Checks
  Passed** is green on it. The owner merges.

## 6. Gates

| Repo | Before the commit | Before the push |
| ---- | ----------------- | --------------- |
| `synaplan-desktop` | `make ci-local` | the journey of the step walked (below) |
| `synaplan` | `make ci-local` | `make test-e2e-scope` |

A user-visible desktop step is walked two ways, and STATUS records both:

1. **The interface**, in a browser against `tests/demo/fake-tauri.js`
   (Playwright): click, type, find, undo. Screenshots are kept next to STATUS
   when they show something a sentence cannot.
2. **The core against a live workspace**, with the use-case runner
   (`cargo run -p synaplan-core --example usecases`) on the local stack. A
   step that needs a paid model run says what it cost.

A number in STATUS comes from a command, with the command beside it.

## 7. Risks

| Risk | Guard |
| ---- | ----- |
| The app shows a fact the workspace did not send | Every fact field is optional end to end. A missing fact renders as "not published", never as a guess. Tests cover a catalog with no facts |
| A thinking level breaks a turn on a model that rejects it | A level is sent only when the catalog lists it for that model. `model_rejected` already has its own message. SV1 lists levels only for routes the gateway maps |
| Activity events confuse another client | Opt-in header. Without it the stream is byte-identical to today. A test asserts that |
| A website with broken links opens | `check_site` reads every page and every link between the pages. One rule, `may_open` (`02` §6), decides: the index exists, no link is broken, nothing loads from outside the folder, every page is sealed. Opening by itself and the card's Open button both ask it. The model gets two chances to repair the site, then the card names what is wrong |
| A generated page does something unwanted in the browser | The in-app preview stays static and offline (`pagePreview.ts`). The site itself is held offline twice (`02` §6): the scan reads markup, style sheets and script for anything that leaves the folder, and the app writes a policy line into every page that makes the browser refuse network requests, also from inline script and from `@import`. A site with a remote use, or without the seal, does not open. W4 tests the seal in Chromium, Firefox and WebKit |
| The parrot recommends a model that is not there | Its picks are matched against the catalog in Rust. An id that is unknown, unavailable or in the wrong slot is dropped, and the rule-based pick is shown in its place |
| The stack of pull requests is merged out of order | §5 and every description say how. The last pull request alone is a valid merge |
| W6 opens a door on this computer | Off by default, `127.0.0.1` only, a random token per install kept in the OS secret store, constant-time compare, `Host` check, size caps, no key and no token in any log line |

## 8. Rules for the assistant driving this

- Read `AGENTS.md` first. The gate, the five locales, the copy rules and
  "no shell" hold for every step.
- No new dependency, npm or cargo. If a step seems to need one, stop and
  write the reason into STATUS.
- Never put a model name in code. Tests use obvious fakes.
- Nothing in this plan changes `tests/fixtures/desktop-contract/` or
  `protocol: 1`.
- The key never reaches the webview, a log, or a child process. That
  includes W6.
- No AI attribution anywhere: branch, commit, pull request, reply, file.
- When a brief and the code disagree, the code wins. Fix the brief in the
  same pull request and note it in STATUS.

## 9. Non-goals

- A per-turn model switch in the chat (§3 #7).
- Pictures made by the image model inside a generated site. A follow-up.
- Thinking levels on provider routes the gateway does not map yet (Groq,
  xAI, Mistral, Ollama). That is server work with its own risks.
- A command palette and a search over all chats. Good ideas, left out to keep
  W5 reviewable.
- Publishing a generated site to the internet.
- Any change to pairing, the job protocol or the skill sandbox.
