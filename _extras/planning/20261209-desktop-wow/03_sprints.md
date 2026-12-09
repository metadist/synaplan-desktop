# Steps

Every step has the same shape: **Goal** (do / do not), **Touches**, **Tests
first**, **Walk**, **Exit**. Shapes are in
[`02_contracts.md`](./02_contracts.md). Rules that hold for every step are in
`00_master_plan.md` §8 and are not repeated.

---

## SV1 — Model facts in the desktop catalog (synaplan)

**Goal.** Do: add the optional fields of `02` §1 to every entry of
`GET /v1/models/catalog`. Do not: change `GET /api/v1/config/models`, a
scope, the order of entries, or any existing field.

**Touches.** `backend/src/Service/Model/CapabilityCatalog.php`,
`backend/src/DTO/DesktopCatalogEntry.php`, a small new class for the facts
of one row if `CapabilityCatalog` would grow past its size limit,
`backend/tests/…/CapabilityCatalogTest.php`, generated Zod schemas,
`docs/DESKTOP.md`.

**Tests first.** A row with `meta.jurisdiction` wins over the provider flag.
A local provider yields `local: true` and no `country`. An unknown flag
yields neither. `effortLevels` appears for an Anthropic model with a ladder,
an OpenAI Responses model and a Gemini thinking-level model, and not for a
model on a route that strips the field. A row without a price sends
`priceKnown: false` and no prices. An entry of today still validates.

**Exit.** `make ci-local` and `make test-e2e-scope` green. The local stack
answers with facts for at least one model of each of the three effort
families.

## SV2 — Opt-in activity events (synaplan)

**Goal.** Do: emit `synaplan_activity` (`02` §2) around every tool call
Synaplan runs in a streaming gateway turn, when the request asks for it. Do
not: change the stream without the header, emit arguments of tools that are
not the four named ones, or touch the non-streaming path.

**Touches.** `backend/src/AI/Messages/DesktopTurnOptions.php` (the header),
`MessagesEventEmitter.php` (`emitActivity`), `Tools/GatewayOwnedTools.php`
(a callback beside `ping`), `Tools/MessagesStreamAdapter.php`, the place the
options reach the adapter, tests beside each, the OpenAPI header parameter,
`docs/DESKTOP.md`.

**Tests first.** Without the header the emitted events of a recorded tool
round equal today's, event for event. With it, a `web_search` call yields
`start` with the query and `end` with `ok`. A `web_fetch` detail is the host
only. An MCP tool yields `tool` and no detail. A detail longer than 160
characters is cut on a character boundary.

**Exit.** Both gates green. A streamed turn with web search on, against the
local stack with the header, shows the events in `curl -N` output.

## W1 — Show each step of a turn (desktop)

**Goal.** Do: one list of steps for every turn, live, translated, kept with
the message; a receipt under the finished answer. Do not: store thinking
text, or keep two indicators side by side.

**Touches.** `synaplan-core/src/sse.rs` (new events), `messages.rs` (header,
forwarding), `agent.rs` (parser and `AgentEvent`), `agent_tools.rs` (a
`kind` and `detail` per tool call instead of a sentence),
`projects/chats.rs` (stored steps), `src-tauri/src/commands/mod.rs`
(`turn://step`), `src/services/tauri.ts`, new `src/lib/turnSteps.ts`, new
`src/components/TurnSteps.vue`, `ChatActivity.vue` (removed or reduced to
the media wait), `ChatThread.vue`, `useStreamTurn.ts`, `useAgentTurn.ts`,
`useChatSession.ts`, five locale files, `tests/mock-server/server.mjs`,
`tests/demo/fake-tauri.js`.

**Tests first.** Rust: a recorded stream with a thinking block, two
`synaplan_activity` pairs and text yields the events in order; a stream
without any of them yields `ask`, `answer`, done. TS: the reducer closes the
running step of the same kind on `end`, closes everything on done, marks
the running step failed on an error, and never leaves a step running after
a cancel. Component: steps render in the interface language; a finished turn
shows the receipt and opens on click; a stored thread shows its receipts.

**Walk.** Plain question; question with web on; question in a project with
files; a skill turn that writes a file; Stop in the middle; a failed turn;
reopen the chat from history. In German and in English.

**Exit.** No English sentence from Rust reaches the chat. The seconds
counter is gone as the only signal.

## W2 — Readable model facts and a thinking level (desktop)

**Goal.** Do: parse the facts; show a card per slot; a picker with filters;
measure speed; a thinking level on the project, shown and changed in the
composer, sent with every turn. Do not: show a filter the facts cannot
feed, or send a level the catalog does not list.

**Touches.** `catalog.rs`, `projects/mod.rs` (`thinking_effort`),
`messages.rs` and `agent.rs` (body), new `speed.rs`, `commands/`,
`tauri.ts`, new `src/lib/modelFacts.ts` (place name, price band, speed
band), new `ModelCard.vue`, new `ModelPicker.vue`, `ModelSlotRow.vue`,
`ModelsView.vue`, new `ThinkingLevel.vue`, `ChatComposer.vue`,
`ChatToolbar.vue` (model name and place), five locale files, mock server.

**Tests first.** Rust: an entry without facts parses and reports "unknown"
for each; `effort_for(model, wanted)` returns the level only when listed;
the body carries `output_config.effort` then and not otherwise; the speed
file keeps the last 20 measurements per model, drops the oldest, gives the
same figures after it is written and read again, and ignores turns with web
search. TS: price and
speed bands at their boundaries; the Europe filter keeps `DE`, `FR`, `EU`
and a local model whose row names one of them, and drops `US`, a local model
in `US`, a local model without a country, and a model without a place; the
"own machines" filter keeps every local model, with or without a country; a
catalog without facts hides the filters and shows the notice. Component: picking a model in the picker
saves the slot; changing to a model without the stored level clears it.

**Walk.** Open Models in a project with facts and in one without (mock with
facts off). Pick a model by filter. Set a level, send, see it in the debug
log line of the turn. Change the model, see the level reset.

**Exit.** A person can answer "where does this model run and is it fast
here?" from the screen, or reads that the workspace does not publish it.

## W3 — The parrot (desktop)

**Goal.** Do: the panel on Models with three questions, the recommended team
with reasons, "Use this team", and a free-text question answered by a model.
Reachable from the model chip in the chat and from the "no model" banner.
Do not: apply anything without the button, or send project content.

**Touches.** New `synaplan-core/src/consultant.rs` (rules, prompt, reply
parsing), `commands/` (`parrot_advise`, `parrot_ask`), `tauri.ts`, new
`src/components/parrot/ParrotPanel.vue`, `ParrotTeam.vue`,
`ParrotQuestion.vue`, `ModelsView.vue`, `ui.ts` (open the panel from
elsewhere), five locale files, mock server (a scripted reply).

**Tests first.** Rust: each `priority` orders the same catalog differently
and as stated; `europe` and `own` filter as in `02` §5, so `europe` drops a
local model in `US` or without a country and `own` keeps it; a typed
question is sent to the chat pick and to no model outside `place`, and is
not sent when no chat model fits; a slot with no candidate lands in
`unfilled`; a reply block with an unknown id, a wrong
slot and a good pick keeps only the good pick; a reply without a block
keeps the rules' picks and the text. TS: the panel disables the button
until there is a team; applying writes all picks in one update.

**Walk.** Answer the three questions as a lawyer who wants Europe. Read the
reasons. Use the team. Ask "why not the cheaper one?" and read an answer
that names its model. Repeat with a catalog without facts.

**Exit.** A person who knows no model name ends with a team and can say why.

## W4 — Build a website and open it (desktop)

**Goal.** Do: a site turn (`02` §6) that ends with a checked and sealed
folder of linked pages, a card in the chat, and the index open in the
browser. Do not: start a server, let a page load anything from outside its
folder, or open anything — by itself or from the card — when `may_open`
says no.

**Touches.** New `synaplan-core/src/site.rs` (slug, instruction, scanner
for links and remote uses, the seal, report, `may_open`), `agent.rs` (a hook
after the model stops, the larger budget), `agent_tools.rs` (the instruction
slot), `commands/` (site turn, `turn://site`, `read_site`, `open_site`),
`config.rs` or UI prefs (the switch),
`src/lib/turnRouting.ts` (`isSiteRequest`), `useStreamTurn.ts`, new
`SiteCard.vue`, `ChatThread.vue`, `SettingsView.vue`, five locale files,
mock server (a scripted three-page site), a use case in
`examples/usecases`.

**Tests first.** Rust: the scanner finds `href` and `src` in single, double
and no quotes, ignores `https:`, `mailto:`, `tel:`, `data:` and `#`
anchors, resolves `./`, `../` and query strings, and refuses a target
outside the folder; a missing page is `broken`; the slug is unique. Each of
these is `remote`: a remote stylesheet, a remote `srcset`, `@import` and
`url(…)` in a `.css` file and in a `<style>` block, a `fetch('https://…')`
in a `<script>` block and in a `.js` file, a `<base href>`, a meta refresh;
an `<a href="https://…">` is not. The seal: it is written as the first
element of `<head>`, replaces a policy line the model wrote, is added to a
page without `<head>`, and writing it twice changes nothing. `may_open` is
false for each of: no index, one broken link, one remote use, one page
without the seal. `open_site` checks the files again and refuses a site
whose page was changed after the turn. TS: `isSiteRequest` in five
languages, and not for "what is a website?". Component: the card lists
pages; its Open button calls `open_site`; with a remote use the button is
off and the card names the file.

**Walk.** "Create a website that looks like a fine jeweller's but sells
furniture" on the local stack with two different Chat models: the browser
opens, every navigation link works, the references are links. Turn the
switch off and repeat: nothing opens, the card is there. With Playwright,
open a sealed test site from `file://` in Chromium, Firefox and WebKit: its
own style sheet and pictures load, and a `fetch` to a remote address in a
page is refused.

**Exit.** The owner's sentence leads to a clickable site in the browser.

## W5 — Guided start and a more comfortable chat (desktop)

**Goal.** Do, each small and complete:

1. **Purpose.** The create dialog asks what the project is for. The empty
   chat then shows four starter prompts for that purpose and a first-steps
   card whose ticks follow the project (files added, first question, first
   research, first document).
2. **Links open.** A click on a link in an answer opens the browser. Under
   an answer with links, a row of numbered source chips with the site name.
3. **Calm scrolling.** New text follows only while the view is at the
   bottom. Further up, a "Jump to latest" button appears.
4. **Ask again, edit and resend.** On the last answer and the last question.
5. **Continue.** A cut-off answer gets a Continue button.
6. **Next steps.** Chips under the last answer: shorter, more detail, as a
   table, check the sources (web on), turn into a document.

Do not: add a model switch per turn, or a rail item.

**Touches.** `projects/mod.rs` (`purpose`), `ProjectFormDialog.vue`, new
`src/lib/purposes.ts`, new `StarterPrompts.vue`, new `FirstSteps.vue`,
`MessageText.vue`, new `SourceChips.vue`, new `src/lib/sources.ts`,
`ChatThread.vue` (split so it stays under 600 lines), new
`useStickToBottom.ts`, `ChatView.vue`, `useStreamTurn.ts`, new
`NextSteps.vue`, five locale files.

**Tests first.** One spec per item: the starters of a purpose fill the
composer; a click on a link calls `open_url` and does not navigate; sources
are unique and in order; text arriving while scrolled up does not move the
view and shows the button; "ask again" removes the last answer and sends
the same question; Continue sends the continue sentence in the interface
language; a chip sends its prompt.

**Walk.** Create one project per purpose and take the first step each
offers. Read a long answer while it streams. Open two sources.

**Exit.** Each of the six can be shown in under a minute.

## W6 — A local gateway for Claude Code (desktop)

**Goal.** Do: the listener of `02` §8, the page under This computer with
on/off, the address and token to copy, the mapping table fed by the
catalog, and the request list. Do not: listen on anything but loopback,
start by default, or write a key or token to a log.

**Before the code.** A spike of thirty lines: forward one Claude Code
session through the local stack with a desktop key. If the workspace
refuses a route Claude Code needs with this key's scope, stop and record
it. That is server work, not something to work around.

**Touches.** New `synaplan-core/src/gateway/` (`listener.rs`, `http.rs`,
`mapping.rs`, `log.rs`), `platform/secret_store.rs` (a second entry),
`config.rs`, `commands/gateway.rs`, `tauri.ts`, new `GatewayView.vue` with
`MappingTable.vue` and `RequestLog.vue`, `ComputerView.vue` (the entry),
five locale files, `docs/LOCAL_GATEWAY.md`.

**Tests first.** Rust: a request without the token is 401 and is logged
without its body; a foreign `Host` is 403; a body over the cap is 413; a
mapping with `*` matches a dated id; the forwarded request carries the
desktop key and not the caller's header; a stream is passed through chunk
by chunk; the log never contains either secret (the test greps the file);
rotation keeps 500 lines.

**Walk.** Turn it on, copy the two lines, run Claude Code against it with
one mapping, see the request in the list with the model it was sent to.
Turn it off: the port is closed.

**Exit.** The owner's example works: a request for one model runs on
another, and the page shows it.
