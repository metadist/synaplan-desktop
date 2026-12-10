# Contracts — the shapes to code against

Every new field is optional. An older workspace sends none of them, an older
app ignores all of them.

## 1. SV1 — model facts in `GET /v1/models/catalog`

An entry keeps today's seven fields. It may also carry:

| Field | Type | Meaning | Absent means |
| ----- | ---- | ------- | ------------ |
| `description` | string | The catalog's one-line description, in English: the row's own text, or the one seeded with the catalog | No description |
| `quality` | number 0–10 | The catalog's quality figure | Unknown |
| `priceKnown` | boolean | Always sent. `false`: the row has no published price. Then the four price fields are absent | — |
| `priceIn`, `priceOut` | number | USD in and out, per the unit beside it | Unknown |
| `priceInUnit`, `priceOutUnit` | string | The catalog's unit. `per1M` is one million tokens. A model that is not text has another unit (`perImage`, `persec`, …). The app shows a price only for `per1M` | Unknown |
| `country` | string | ISO 3166-1 alpha-2 in upper case, or `EU`. Where the model processes the data | Not published |
| `local` | boolean | `true`: the model runs on the operator's own machines. `country` may stand beside it when the row names one | Not known to be local |
| `features` | string[] | The catalog's feature names (`reasoning`, `vision`, `tool_use`, …) | None listed |
| `contextWindow` | integer | Tokens in and out together | Unknown |
| `effortLevels` | string[] | Thinking levels the gateway maps for this model on `POST /v1/messages`, cheapest first. Names from `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max` | No level can be set |
| `effortDefault` | string | The level a request runs at when it names none. Only with `effortLevels`, and only where the gateway chooses that level | The provider decides |

Rules on the server:

- A provider that runs on the operator's machines gives `local: true`. An
  OpenAI-compatible endpoint does not: it is any host an administrator
  entered, a public one included, so its models are `local` only when the
  row says so. The
  row's `meta.jurisdiction` comes next and wins over the provider's flag:
  `local` → `local: true`, a country code → `country`. Without it the
  provider's flag decides (`circle-flags:<cc>` → `CC`, `circle-flags:un` →
  no country).
- The entries come in the server's order, best first (quality, then the
  catalog's rating). `quality` is 10 for many models, so the app ranks by
  that order and not by the figure.
- `effortLevels` is listed only where a level sent in the body reaches the
  provider: Anthropic models with a ladder, OpenAI models on the Responses
  route, Gemini models that take a thinking level. Every other route strips
  the field today, so its models list none.
- `effortDefault` is listed for OpenAI reasoning models only: there the
  gateway sends the cheapest level of the family when the request names
  none. Anthropic and Gemini get no level in that case and decide
  themselves. For them the app shows "not set" without a level name and
  never the default the catalog row names for the web chat.
- Zero prices with `priceKnown` true are sent as zero. A row that is free is
  a fact.

## 2. SV2 — activity events on `POST /v1/messages` (stream)

Asked for with the request header `x-synaplan-activity: on`. Any other value,
or no header, leaves the stream as it is today.

```text
event: synaplan_activity
data: {"type":"synaplan_activity","tool":"web_search","phase":"start","detail":"eu ai act deadlines"}

event: synaplan_activity
data: {"type":"synaplan_activity","tool":"web_search","phase":"end","ok":true}
```

| Field | Values |
| ----- | ------ |
| `tool` | `web_search`, `web_fetch`, `knowledge_search`, `read_document`, or `tool` for anything else Synaplan runs |
| `phase` | `start` before the call, `end` after it |
| `detail` | On `start` only. The search words for the two searches, the host name for `web_fetch`. At most 160 characters. Never present for `read_document` (the call names a file by its number, not by its name) or for `tool` |
| `ok` | On `end` only. `false` when the call returned an error, was refused or was not run |

The events sit between content blocks and carry no `index`. They do not
replace the ping. `message_delta.delta.synaplan_server_tools` stays.

## 3. W1 — what the app tells the window

One event name for both kinds of turn: `turn://step`.

```ts
interface TurnStepEvent {
  /** What happens. The window translates it. */
  kind:
    | 'ask' // the question went to the model
    | 'think' // the model thinks before it answers
    | 'web_search' | 'web_fetch' | 'knowledge_search' | 'read_document'
    | 'list_files' | 'read_file' | 'write_file' | 'run_program'
    | 'tool' // anything else
    | 'answer' // the first words of the answer arrived
  phase: 'start' | 'end'
  /** Search words, host, file name, program name. Shown as written. */
  detail?: string
  ok?: boolean
  /** A file the step wrote. */
  artifact?: string
}
```

- `chat://token`, `chat://done`, `chat://error`, `agent://text`,
  `agent://done`, `agent://error` stay. `agent://tool` stays for one release
  and is no longer listened to.
- `turn://thinking` carries the words of the model's thinking as they
  arrive (a string). The window shows the latest words under the running
  `think` step and keeps them nowhere.
- Thinking is shown and not sent back. The follow-up request of a skill
  turn carries the text, the calls and their results, and no `thinking` or
  `redacted_thinking` block. A signed block holds for the conversation the
  provider saw, and that includes the rounds the workspace ran itself,
  which the app never receives. Sending thinking back needs the workspace
  to keep that conversation (open, see STATUS.md).
- The window puts the first `ask` step on screen itself, with the click, and
  the app's own `ask` start is then the same step.
- A step in the window: `{ kind, detail, status: 'running' | 'ok' | 'error'
  | 'stopped', startedAt, endedAt }`. The reducer is pure
  (`src/lib/turnSteps.ts`).
- How a turn ends: a step still running when the turn fails becomes `error`,
  and one still running when the person presses Stop becomes `stopped`. The
  answer remembers `outcome: 'failed' | 'stopped'`; a turn that ran to its
  end has no outcome.
- Stop: from the click the app reports nothing more of that turn, not even
  its end, so that nothing of it reaches the next turn. The send command
  still returns, and the window ends a stopped turn there. The app does not
  wait for the next byte to notice the click: a waiting read looks at the
  Stop flag every 150 ms, and so do the wait for the workspace's first
  answer and the request for the model list at the start of a turn (a
  workspace that takes the connection and says nothing does not hold the
  turn).
- Stop before the question went out: the window sends nothing when the click
  comes while the question is saved and read, and ends the turn as
  `stopped`. In the app a turn starts before its first wait, so a Stop
  during its preparation is a Stop of that turn; such a turn asks nothing
  and runs nothing.
- Files of a stopped skill turn: what the turn had written keeps its place
  in the project folder and still gets its copy in the workspace, but the
  send command does not wait for that copy.
- Each `think` step starts with no words: the words of the stretch before it
  are dropped when it starts.
- A send the app refuses reports no failure event. The window ends that turn
  as `failed` and saves it.
- Stored with the message: `steps` (kind, detail, status, milliseconds),
  `elapsedMs` and `outcome`. `StoredChatMessage` gains all three as optional
  fields; kind, status and outcome are kept as text, so a thread written by
  a newer app still opens. Thinking text is not stored.
- The receipt under an answer: model name, total time, and the work that
  was done in short ("Searched the web ×2 · Read a web page"), then "Did not
  work: 2" when steps failed, then "Stopped" or "Did not finish" when the
  turn has an outcome. A step that failed is not counted with the ones that
  worked, and a stopped step is not counted at all. A click opens the list.
  There, too, only a step that worked is worded as done ("Searched the
  web"); one that failed or was stopped names the attempt ("Searching the
  web · did not work").
- When the model writes again after a step, the text starts a new paragraph:
  the answer gets the blank line it lacks, also after a single line break.

## 4. W2 — the project and the turn

`Project` gains one optional field:

```jsonc
"thinkingEffort": "high" // absent or "": the provider decides
```

- The level is sent as `output_config: { "effort": "<level>" }` in the body
  of a chat turn and of every round of a skill turn, and only when the
  catalog lists that level for the project's Chat model. Otherwise nothing is
  sent and the composer shows no level.
- Changing the Chat model keeps the level when the new model lists it and
  clears it when not.

Speed, measured by the app, kept in `model-speed.json` in the config folder:

```jsonc
{
  "version": 1,
  "models": {
    "<catalog key>": {
      // The last 20 counted turns, oldest first. Nothing else is stored.
      "samples": [{ "firstWordMs": 840, "words": 212, "streamMs": 6730 }]
    }
  }
}
```

The file holds the measurements and no mean. A new turn is added at the end
and the oldest is dropped past 20, so the figures are the same before and
after a restart. The two figures the window shows are worked out when the
file is read: the mean of `firstWordMs`, and the sum of `words` over the sum
of `streamMs`. Only plain chat turns without web search and without a
thinking step count, so one model's figure is comparable with another's.

A turn counts when all of this holds: it is a chat turn (not a skill turn);
web search is off for the project; the stream carried no thinking and no
call by the workspace; it was not stopped and did not fail; the answer has
at least ten words and arrived in more than one piece. `firstWordMs` runs
from the send to the first piece with a word in it, `streamMs` from there
to the last such piece. `get_model_speed` gives the window the two figures
and the number of turns per catalog key; a model without a counted turn is
not in the answer.

What the window makes of the facts (`src/lib/modelFacts.ts`); no figure
comes from a table in the app:

| Shown | Rule |
| ----- | ---- |
| Place | `local` reads "own machines", with the country when the row names one. Otherwise the country's name in the language of the window. Neither: "not published" |
| "Europe" filter | `country` is a member of the European Union or of the European Economic Area (Iceland, Liechtenstein, Norway), or `EU`; the same list as the parrot's `europe` in §5. Switzerland and the United Kingdom are not in it. A local model passes only when its row names such a country |
| "Own machines" filter | `local` is true, with or without a country |
| Cost | Only for `per1M` in and out: the cost of reading ten pages and writing one, a page being 670 units of the price list. 0 is "free", under 0.01 USD "low", under 0.05 USD "medium", from there "high". A unit that is named and is not `per1M`: "not priced by the amount of text". `priceKnown` false, or a price with an amount or a unit missing: "no price published" |
| Speed | From 30 words a second "fast", under 10 "slow", between them "steady". Shown for Chat models only. No counted turn: "not measured yet" |
| Filters offered | A filter is offered when at least one model of the list passes it. A list without facts gets none and a notice instead |
| Order | The workspace's order. The app does not sort by `quality` |
| Speed figures | Read when the Models screen opens and again each time the person comes back to it. A read that fails keeps the figures on screen |
| The comparison | A dialog over the page: the page behind it cannot be reached or read (`inert`), Tab goes round inside it, Escape closes it, and the focus returns to the button that opened it. It closes by itself when the app asks what to do on closing the window, because that question is drawn inside the page |
| The card | Shown for a model with at least one published fact, and for a Chat model with a speed measured here even when nothing else is published |
| "Compare models" | Offered for a use with more than one model and something to compare by: a published fact of any model, or for Chat a speed measured here for any model on the list, the pick or another |
| The list in Chat | Read when the project changes. A read that failed is repeated when the person comes back to the chat |

The level in the window: the composer shows a control only when the
catalog lists levels for the project's Chat model. Its first choice hands
the decision back ("Model decides", or "Standard (level)" where the
catalog names `effortDefault`). `update_project` takes `thinkingEffort`; an
empty text, or a name that is no level, clears it. The control shows the
level the project holds, so a save that fails leaves it where it was.

## 5. W3 — the parrot

Three answers, all optional:

| Question | Values |
| -------- | ------ |
| `work` | `study`, `legal`, `data`, `everyday` |
| `place` | `anywhere`, `europe`, `own` |
| `priority` | `best`, `fast`, `cheap` |

`europe` keeps a model only when its `country` is an EU or EEA member, or
`EU`. `local: true` does not stand in for a country: a workspace's own
machines can stand anywhere, so a local model counts as Europe only when its
row names such a country too. `own` keeps only `local: true`, wherever those
machines stand; the card shows the country beside it when the row names one,
and "location not published" when it names none. A model without the fact a
choice asks for is left out as soon as `place` is not `anywhere`, and the
card says how many were left out for that reason.

```ts
interface ParrotAdvice {
  picks: Array<{ slot: ModelSlot; id: string; reasons: ReasonCode[] }>
  effort: string | null
  /** Slots where nothing fits the answers. */
  unfilled: ModelSlot[]
  /** Models left out because the workspace publishes no location for them. */
  withoutPlace: number
  /** Free text, only after a typed question. */
  reply: string | null
  /** The model that wrote `reply`. */
  answeredBy: string | null
}
```

Reason codes (translated in the window): `best_quality`, `fast_here`,
`low_cost`, `in_europe`, `own_machines`, `thinks`, `reads_images`,
`workspace_default`, `only_choice`.

A typed question goes to one model call. The model that answers is the chat
pick of the team, so it is inside `place` like every other pick. With
`europe` or `own` and no chat model that fits, no question is sent and the
panel says why. The call carries the facts as a table in the
system text and the instruction to answer in the person's language and to end
with a fenced `json` block of `{ "picks": { "<slot>": "<id>" }, "effort":
"<level>" }`. Rust parses the block, keeps a pick only when the id is in the
catalog, available, in that slot and inside `place`, and fills every other
slot from the rules.

As built:

| Point | Rule |
| ----- | ---- |
| Commands | `parrot_advise(answers)` gives the team of the rules and asks no model. `parrot_ask(answers, question, language, team)` sends one question and gives the team as the answer leaves it. Neither changes a project |
| The team a question is about | `team` is what the window shows: use to model, and the level. An earlier answer may have changed it, so the question is about that team and goes to its Chat pick, the model named under the field. The window is not taken at its word: each of its picks passes the same check as a pick of the model (on the list, ready, for that use, inside the place), and its level stands only when the Chat pick takes it. What fails the check leaves the rules' pick |
| How a model is named | Every request to `/v1/messages` (a chat turn, a skill turn, a question to the consultant) asks for the model by its catalog key, `service:providerId:tag`, as the workspace listed it. Two providers can offer a model under one id, and the id alone does not say whose model answers: a question said to go to a model in Europe must not reach the same id at a provider elsewhere. A workspace looks a key up first. Its list also holds models an admin added, which that lookup does not cover, so it may answer that it does not know the key. Only then the app reads the list, and asks once more by the provider's id when the list holds the key and shows that id for one provider (`ModelCatalog::bare_id_of`); a skill turn keeps that name for its later rounds. In every other case the refusal stands and the person picks a model. A question to the consultant with a chosen place (Europe, own machines) is never asked again under the id: the workspace may hold another model under it, by an alias of its operator, and the question was promised to this provider (`consultant::question_stays_with_its_provider`). A pick from before the catalog has no key and goes out as it is |
| The model list | Both commands fetch it, and give up after 30 seconds as a workspace that could not be reached. The card then says so with "Try again" |
| Uses | Seven are advised: Chat, Documents, Images (understand), Dictation, Read aloud, Images (create), Video. "Index files" follows the workspace's search model and is no pick |
| What a question carries | The question (at most 1000 characters), the three answers, the model list with its facts and the speed measured here, and the language of the window. No file, no note, no chat, no Assistant, no knowledge folder. The workspace is told to add nothing of its own either (`x-synaplan-context: off`, set in `consultant::question_turn`): one whose operator turned context on searches the account's files for a call that names no folder, and would hand the model passages from them. The debug log holds the model and the number of characters, not the words |
| No answer | `parrot_no_model`: no Chat model fits the answers, nothing is sent. `parrot_no_question`: the question was empty. `parrot_timeout`: no answer within 90 seconds. `parrot_no_answer`: the model sent no words. The team stays on screen in every case |
| The level | `effort` is named only when the Chat pick takes it. A reply that leaves `effort` empty takes the level of the team back, as the model was told to do when none should be set; a reply that says nothing about it, or names a level the Chat pick does not take, leaves the level that was there. The window sends the level on screen with the next question and an empty text when the team is shown without one, so the rules do not bring a level back that an answer took away. A team without one leaves the project's level alone where the new Chat model takes it, and clears it where it does not, as a pick made by hand does |
| "Use this team" | One `update_project` with every pick of the team, and the level only when it changes. Uses the team does not fill keep what they had. The button is off while a team is worked out, while a question is on its way, when there is no pick, and when the project already holds the team |
| One save at a time | A save of the models writes the whole set. The project store says while one is on its way (`savingModels`); the slot rows, the comparison, the research roles, "Use this team" and "Undo" are off until it is there, so no save writes over what another one changed. The workspace's defaults for a new project count as such a save. The app fills them into the project as it stands when the model list arrives, not as it stood before, and gives up on the list after 30 seconds |
| Undo | One more `update_project` with the models and the level the project held before. Offered while the project still holds what "Use this team" wrote: not after it was used, for another project, or once a model or the level was changed by hand, because it would take that newer pick back with it. It does not hang on a team being shown: when the team cannot be worked out again, Undo and the answer of a failed save stay in reach |
| Where it is | A folded card at the top of Models, when the workspace sent a model list. The "no Chat model" line in Chat opens Models with the card unfolded |
| Two sides | The answers, the reason codes and the Europe list are written in the app and in the window. `tests/unit/gates/parrotContract.spec.ts` reads `consultant.rs` and fails when they differ |

## 6. W4 — the website

A turn is a site turn when the person's message asks for a website. It
runs as a skill turn without `run_program`, so it needs no consent: in a
project with skills the window asks whether the message is a site turn
(`isSiteTurn`) before it asks for leave to run programs, and sends a site
turn without the question. Other work in that project asks as before.

**Which message asks for one.** `site_request::site_request` in the core
crate decides, and `classify_generation` answers before it looks for a
picture, a sound, a video or a document. The rule reads sentence by
sentence, in English, German, Spanish, French and Turkish:

- a sentence asks for a site when it holds a verb of making (create, build,
  erstelle, crea, crée, oluştur, …) and a word for a website that is the
  thing made;
- the word is not the thing made when a preposition governs it ("a logo
  **for** my website", "ein Bild **für die** Webseite", "web sitesi
  **için** logo");
- a sentence that asks a question is not a request ("how do I build a
  website?"), unless it is a polite one ("can you build me a website?");
- `/site` at the start of a message always asks for one.

**Which site it is about.** The answer is one of two (`SiteAsk`):

| The message | `classify_generation` | The turn |
| ----------- | --------------------- | -------- |
| asks for one that is not there yet: "create **a** website", "build **another** website", `/site` | `site` | a new folder, also in a chat that built a site |
| speaks of one as being there: "make **the** website blue", "design **my** website again", "web sitesini mavi yap" | `site_change` | the site this chat built; a new one in a chat that built none |

A command at the start of a message decides before its words are read
(`generation::requested_kind`): `/pic`, `/img`, `/tts`, `/speak`, `/vid`
and `/doc` make what they name, also when the text after them speaks of a
website. `/tts Create a website for my bakery` is read aloud, not built.

The words before the website are read backwards from it, at most three,
and the first that says it decides: a word for another one (new, another,
second, weitere, otro, autre, yeni, …) or an indefinite article makes it a
new site, a pointing word (the, my, this, die, unsere, el, mi, le, mon, bu,
…) or the Turkish ending (`sitesini`, `sitemi`) the one at hand. Where the
words leave it open it is a new one: a second folder loses nothing, and a
site changed by mistake does.

A sentence that says not to asks for no site (`site_request.rs`). The word
of saying no has to stand at the verb or at the website:

| Where | Examples | Not meant |
| ----- | -------- | --------- |
| One or two words before the verb, no comma in between | "do **not** create", "do**n't** just build", "**never** make", "**no** crear", "**ne pas** créer", "**ne** crée pas" | "**No,** create a website", "If **not,** create a website" |
| Right after the verb | "erstelle **nicht** noch eine", "erstelle bitte **nicht**" | "make a **not** too loud website" |
| Before the website, with the website or its article next | "**no** website", "**keine** neue Webseite", "a logo, **not** a website", "**ohne** eine Webseite" | "a **no**-frills website" |
| German, right after the website | "mach die Webseite **nicht** blau" | "un site web **pas** trop chargé" |
| Between the website and the verb at the end | "die Webseite bitte **nicht** erstellen", "web sitesi **yapma**, bir logo yap", "web sitesi **değil**" | |

The verb next to the website decides: where that one is taken back, no
verb further away makes the site instead.

It is a rule of words and has the limits of one: "make my website faster"
in a new chat builds a site, and "do not, under any circumstances, create
a website" does too, because the "not" is too far from its verb. Any other
message in a chat that built a site is a change of that site too
(`siteTurnFor` in `src/lib/turnRouting.ts`), unless the message is another
kind of request, names a file that is no part of a site (a document, a
program such as `analyze.py`, a data file such as `data.parquet`), or
speaks of the project's folder. Such a message is a turn like in any
other chat, with the project's skills where it has them. The initials of
a person end like a file of R and are none: capitals with full stops and
a name after them ("J.R. Smith", "J.R.R. Tolkien"). `x.R`, `"X.R"` and
`X.R` at the end of a sentence are files, and so is the `X.R` of "Run
X.R. Then plot it": after a word that asks for a program or a file
(`BEFORE_A_FILE`, five languages) capitals name a file. A file name may
stand in plain or typographic quotes, or in the backticks of code. A
script (`.js`, `.mjs`, `.cjs`) is other work only after such a word ("Run
analyze.js", "Run node analyze.mjs"): a site could hold a script file
too, and prose names "Node.js" without meaning a file.

- Folder: `<project>/out/sites/<slug>/`, slug from the first words of the
  request, made unique with `-2`, `-3`, up to `-999`. A name held by
  anything counts as taken, a link that leads nowhere included. With
  every one taken the turn ends with `site_names_used_up` before
  anything is written: a new site never goes into the folder of another.
- The instruction names the folder and asks for `index.html`, at least three
  further pages, one `styles.css`, the same navigation on every page,
  relative links only between the pages, a "References" or "Sources" part
  with full `https://` links where the content relies on a source, inline
  SVG for every picture, and no remote resource of any kind. Script is
  allowed where the site needs it (a menu that opens, a gallery, a cart, a
  form that answers), as plain script in the page or in a `.js` file of the
  folder: no module, no `eval`, no library from an address, and the data it
  needs written into it. Every page reads without script: content and links
  are in the HTML.

```rust
pub struct SiteReport {
    pub index: Option<String>,      // absolute path of index.html
    pub title: String,              // <title> of index.html
    pub pages: Vec<SitePage>,       // every .html file, index first
    pub broken: Vec<BrokenLink>,    // page, target
    pub remote: Vec<RemoteUse>,     // file, what was found: anything that would load from outside the folder
    pub script: Vec<String>,        // the files that hold script; it keeps no site shut
    pub modules: Vec<String>,       // the files that ask for script as a module; it keeps no site shut
    pub sealed: bool,               // every page carries the app's policy line, at its top
}

impl SiteReport {
    /// The one rule for opening a site. Nothing else decides it.
    pub fn may_open(&self) -> bool {
        self.index.is_some() && self.broken.is_empty() && self.remote.is_empty() && self.sealed
    }
}
```

**A site is offline, and a page runs script only when it holds some.** A
page loads nothing from outside its folder, and a page without script sends
the browser nowhere by itself. Two things hold that, and the second does
not rely on the first being complete. What a page with script may do is
said under the seal ("The line of a page with script").

1. **The scan.** `check_site` reads every `.html`, `.css` and `.svg` file
   in the folder, not only two attributes. `remote` lists:
   - `src`, `srcset`, `poster`, `data` and `action` on any element, and
     `href` on `link` and `base`, when the target leaves the folder;
   - `@import` and `url(…)` in a style sheet, a `<style>` block or a `style`
     attribute, unless the target is in the folder or a `data:` URL;
   - `<meta http-equiv="refresh">` with an address, and an `http-equiv`
     written where the reader of the scan does not find it as an attribute
     of a tag (see the seal);
   - the style sheet a drawing asks for (`<?xml-stylesheet href>`);
   - an animation of a drawing (`<set>`, `<animate>` and the like) that
     changes an attribute holding an address (`href`, `xlink:href`, `src`,
     …). Animations run with script turned off, and the address one sets is
     read by no check: a link written as `href="#"` could be pointed at a
     drawing that runs its script as a document of its own.

   An `<a href="https://…">` is not on the list. It loads nothing. The person
   follows it, and the references are made of such links.

   **Script is named, not read.** A `<script>` element, an `on…` attribute
   and a `javascript:` address put the file on `script`. A `<script>` counts
   under every type a browser runs: none, a module, and each script type of
   the HTML standard, the old ones included (`text/javascript1.5` and
   `text/livescript` run in Chromium, Firefox and WebKit). A type with a
   parameter (`text/javascript; charset=utf-8`) runs in none of them and is
   a block of data, like `application/ld+json`. What the script
   says is not read: no reading of it can tell where it would send the
   browser (`location.replace('https:' + '/' + '/…')`). Script is the
   person's to ask for, so `script` keeps no site shut and nothing of it
   goes back to the model. A page on the list carries the line that runs
   its script, and the card says that the site holds script.

   **Text hides nothing from the reader.** What stands in a `<textarea>`, a
   `<title>`, a `<style>`, a `<noscript>`, an `<iframe>`, an `<xmp>` or a
   `<script>` is text to a browser in a page and markup in a drawing, and a
   `CDATA` stretch is the other way round. The reader of the check does not
   know which place it is in, so it reads both ways. All of a page is read
   as markup, so a tag written into a text area is named, though a browser
   takes it for text. And whatever opens inside such text is followed no
   further than the end of that text, where a browser ends it (`</title`
   and then a space, a `/` or a `>`): a comment, a tag with its quotes and
   the text of a script all stop there, and the reader goes on behind it.
   So `<textarea><!--</textarea><script>…` and
   `<title><a title="</title><script>…` name their script, as does script
   inside a drawing's `<style>`. The same holds for a declaration (`<!…`,
   `<?…`, a doctype), which ends at its first `>` inside a quote too, and
   for an end tag, which is read like a tag: `<!x <a title="> <script>…`
   and `</a x <!-- > <script>…` name their script. A tag name is all that
   stands before a space, a `/` or a `>`, so `<a"title="x><script>…` opens
   no quote. All three browsers run each of these. The reader reads a page
   once: the end of each kind of text is looked for one time, however many
   tags open it.

   **A page that reads two ways is taken to hold script.** Where nothing is
   cut at the end of a text, every reading of the page gives the same tags,
   and the reader names more than a browser follows and never less. Where
   something is cut, there are two readings from there on: the text was
   text and the thing ended with it, or it was none and the thing went on
   (`<textarea><style></textarea><button title="</style>" onclick="…">`:
   the `<style>` is text of the text area, and the button is whole). The
   reader follows the first. Of the second it keeps the name and the
   attributes of a tag that was cut, read to the tag's own end, so its
   handler and its addresses are named. The text of a script is not read,
   and where it holds a `<` it reads two ways as well: in a drawing it is
   markup (`<svg><script type="application/ld+json"><img onerror="…">` runs
   its handler in all three browsers), and after `<!--<script>` a browser
   ends it at a later `</script>`. No reading follows both to the end of a
   page in one pass, so such a page goes on `script` and carries the line
   that runs script: whichever way a browser reads it, script that is there
   runs. The cost: a block of data with a `<` in it puts its page on
   `script`. A style sheet written into other text is read no further than
   that text, so what follows a text area is no part of a sheet written
   into it, and a `<style>` behind the text area holds a sheet of its own.

   **One text for the seal and for the check.** The line is chosen from
   the page without the app's line and with what stands before it (a
   doctype counts: `<!DOCTYPE html SYSTEM '<script>'>` names script). The
   check of the seal and the check of the site read that same text, so a
   page is on `script` exactly when its line is the one that runs script.

   **A module goes back to the model.** `<script type="module">` puts the
   file on `modules`. A browser fetches a module the way a page fetches from
   a server, and a folder is none: opened from `file://`, a module file runs
   in Firefox and not in Chromium or WebKit. The model is asked to write it
   as plain script in the fix rounds. `modules` keeps no site shut, and the
   card says where it is.

   **A page leads only to files the check covers.** A link between pages,
   and anything a page loads from the folder, must be a file the scan reads
   or one that loads nothing when a browser opens it (a picture, a font,
   sound, video, plain text). A hidden file, a file deeper than the scan
   goes, a file past the number it reads, and a page under another
   extension (`.xhtml`, a name without one) are on disk and still count as
   a link that leads nowhere (`broken`): a browser could show them as a
   page that nobody read. A file no page leads to is not part of the site.

   **No link leads to a drawing, and `.xml` is no file of a site.** A page
   shows an `.svg` with `<img>`, where a browser runs no script in it and
   loads nothing for it. Opened by a link it is a document of its own, with
   no place for the policy line, so a link to one is `broken`. An `.xml`
   file is not read and no page may lead to it.

   **The first page is one the check read.** `index` is set only when
   `index.html` is among the pages read. One that lies past the 400 files
   the scan walks is on disk and is no first page.
2. **The seal.** Before a site may open, the app writes its own line at the
   very top of every page and takes out every other `<meta http-equiv>` the
   page had, except a refresh:

   ```html
   <meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'self' 'unsafe-inline'; script-src 'none'; img-src 'self' data:; font-src 'self' data:; media-src 'self' data:; connect-src 'none'; form-action 'none'; base-uri 'none'; object-src 'none'; frame-src 'none'">
   ```

   - **Where it stands.** Only a byte order mark, blank space and a leading
     doctype come before it (`seal_at`). Nothing a page holds can then hide
     the line from the browser: no comment, no `<template>`, no `<svg>`, no
     unclosed attribute opens before it. A browser puts the two elements
     into the head it makes for them, and the page stays in standards mode.
     A doctype ends at its first `>`, also inside a quoted identifier
     (`<!DOCTYPE html SYSTEM 'x>y'>`): a browser ends it there too and reads
     the rest as text, so the line after that `>` is the policy of the page.
   - **What it does.** `script-src 'none'` runs no script at all: no
     `<script>`, no handler, no `javascript:` address. With that, nothing
     on a page can send the browser on. `connect-src`, `form-action`,
     `base-uri`, `object-src` and `frame-src` refuse the rest, and the
     page's own style sheet, pictures, fonts and sound still load.
   - **The line of a page with script.** A page that holds script (it is on
     `script`) carries the same line with `script-src 'self'
     'unsafe-inline'` in place of `script-src 'none'`
     (`POLICY_WITH_SCRIPT`). Which of the two a page carries follows the
     page as it is (`line_for`): a page that gained or lost its script
     keeps its line until it is sealed again, and sealing gives it the
     other line. Either line keeps a page inside its folder, so such a page
     still counts as sealed. A site that was sealed before script was
     allowed holds script under the line without: it opens from its card,
     and opening seals it first, as every way to open a site does. A page
     without script keeps everything said above.

     The line with script was tried with the same control, from `file://`
     in Chromium, Firefox and WebKit. The page's own script runs in all
     three: in the page, from a file of the folder, in a handler and in a
     `javascript:` link. `eval` is refused. The counting server gets
     nothing from a request (`fetch`, XHR, a beacon), a socket, an event
     source, a picture, a style sheet, a script file or a module from an
     address, a frame, a form, a prefetch or a preload.

     It is no wall around script. Not refused, by this line or by any other
     a page can carry:
     - Script sends the browser to another address (`location`,
       `window.open`, a click it makes on a link). All three browsers go.
       The page it lands on is outside the folder and outside the line.
     - Firefox starts a worker from a file of the folder, and the line of
       the page does not hold the worker: its request arrives. `worker-src
       'none'` and `child-src 'none'` change nothing from `file://`.
       Chromium and WebKit start no worker from a folder.
     - Chromium and WebKit let a peer connection (WebRTC) send to the
       address it is given. `webrtc 'block'` in the line changes nothing.
     - WebKit opens a connection for a `preconnect` that script adds, and
       sends nothing on it.

     So a site with script loads nothing from outside, and the usual ways
     of sending are shut, but script that means to get out can. That is why
     a page gets this line only when it holds script, why the card says
     that the site holds script and that the check does not read what
     script does, and why the window of the app never runs it (the preview
     stays a drawing without script).
   - **`sealed`.** A page is sealed when it carries exactly this line at
     that place and the text `http-equiv` stands nowhere else in the file
     (`is_sealed`). The count is of the text, not of what a reader makes of
     it, so a second such line the reader of the scan does not see (inside
     something it reads as text) still keeps the page unsealed. A refresh is
     not taken out: it stays, is named in `remote`, and the site stays shut
     until the model has removed it.

   This list is the one that shipped (`site::POLICY`). It was tried with a
   control: a page opened from `file://` that reaches a counting server in
   five ways: a style sheet, a picture, a script file, a `fetch`, and
   script that sends the browser to another address. Without the line the
   server counts all five in Chromium, in Firefox and in WebKit. With it,
   none in all three; the page is drawn in standards mode with its own
   sheet and picture, and a click on a button with a handler or on a
   `javascript:` link does nothing.

**One gate.** `may_open` is the only rule, and three places ask it:

- After the model stops, `check_site` runs and seals. With a missing index,
  a broken link, a remote use or script written as a module the model gets
  the list and one more round, at most twice (`MAX_FIX_ROUNDS`). The check is a step of the
  turn (`check_site`, "Checking the website").
- `turn://site` carries the report. The window opens `index` in the browser
  by itself only when `may_open` holds and the setting is on.
- The card's Open button calls `open_site`. That command runs `check_site`
  again on the files as they are on disk now and opens only when `may_open`
  holds, so a page changed after the turn does not slip through. When it
  does not hold, Open is off, the card lists what is wrong (missing pages,
  remote uses by file), and Show in folder stays. The folder is the
  person's own: they can open a file from there by hand.

The card shows the preview, the pages, Open and Show in folder.

- `ChatArtifact` gains `kind: 'site'` with `path` = the index, or the folder
  when there is no index. The card reads the pages again from disk through
  `read_site`.
- Output budget for a site turn: the catalog's `maxOutput`, at most 16,384,
  instead of 8,192.

As built:

| Point | Rule |
| ----- | ---- |
| Commands | `send_site_chat(projectId, messages, assistantId, localDay, site)` runs the turn; `site` is the path of the card of the site this chat built, or nothing for a new one. `read_site(path)` reads a site and changes nothing. `read_site_preview(path)` gives the first page with the site's own style sheets written into it. `open_site(path)` seals, reads again and opens only when `may_open` holds; its answer says whether it did |
| A path | Only a path inside a project's `out/sites` names a site (`site::site_folder`), whatever the window sends. Anything else is `site_missing` |
| The sites folder | `out/sites` must be the project's own (`site::sites_root`): not there yet, or a folder that lies in `out` once every link is resolved. Where it is a link or a junction to another place, it holds no site: nothing is read, sealed or opened through it, and a site turn ends with `site_folder_elsewhere` before anything is written. The folder of a turn is checked the same way after it is made. One folder up the same holds: a project whose folder or whose `out` is a link to another place has no site (`ProjectStore::own_out_dir` for reading, the preview and opening; `create_dirs` before a site turn writes) |
| What the window gets | `SiteView`: the folder, `mayOpen`, and the report. `mayOpen` is worked out in Rust only; the card and the turn read it and never work it out again |
| Events | A site turn emits what a skill turn emits, and `turn://site` with the checked site before `agent://done`, only when the turn wrote into the folder and the folder holds a page. The files of the site get no card of their own |
| The tools | List, read and write a file, and the web tools when the project has web search on. No program |
| Where a site turn writes | Into the folder of its site and nowhere else (`build_folder_tool_policy`). What the project may read, and what it denies, stays. A write beside the folder is refused, and the model is told where this turn writes: a page in `out` itself would get a card of its own and open without the seal and the check |
| What a site turn writes | A browser may have the site open from an earlier turn, and the check runs only when the model stops. So a file is fit to be loaded from the moment it is on disk (`site::for_disk`, through `dispatch_site_tool`). A page is sealed before it is written; one that cannot be sealed is refused and the page on disk stays. A style sheet, a script file and plain text (`.txt`, `.md`, `.json`, `.csv`) are written as they are: a browser shows them as text. A drawing is not written as a file of its own: opened by itself it is a document with no place for the line, so it stands in its page as inline `<svg>`. A file of any other kind (`.xhtml`, `.xml`, `.pdf`, a name without an ending) is refused. The rules go by where the write lands, with every link resolved, not by the name the model gave. While the folder holds a link (a symbolic link or a junction, anywhere in it, hidden or not) the turn writes nothing and names the link (`site::free_of_links`): a link gives a file a second name, of another kind. The model is told why, by name |
| The hook | `TurnExtras { max_tokens, after_stop }` on `run_agent_turn_with`: `after_stop` may hand the model one more message when it stops. A site turn uses it for the fix list; an ordinary skill turn passes nothing and runs as before |
| A turn that wrote nothing | No card and no browser: the model asked back or answered a question. A folder made for a new site is removed when it stayed empty |
| A stopped or failed turn | What was written is sealed all the same. The folder is the person's, and a page opened from there by hand is then a sealed one |
| Opening by itself | The window calls `open_site` on `turn://site` when `mayOpen` holds, the turn is still the one on screen, and the setting says so. `UiPrefs.sitesStayClosed` (Settings, "Open a finished website in the browser", on by default) turns it off; the card's button stays |
| The preview | A static drawing of the first page in a frame without script, filtered by the window (`staticPagePreview`) like every other page preview. The app writes at most 1.5 MB of it (`MAX_PREVIEW_BYTES`, counted before each style sheet is written in); a larger one is no preview, and the site still opens from the button |
| Limits of the scan | At most 400 files, 6 folders deep, 2 MB a file, 50 findings of each kind. A file too large to read, or not UTF-8 text, keeps the site shut and is named. A file past the number or the depth is not read, and no page may lead to it |
| Where the seal is | On every page (`.html`, `.htm`): the line without script, or the line with script when the page holds some. A drawing has no place for the line: it is read by the scan, shown with `<img>` only, and never linked |
| Script on the card | `SiteView.script` lists the files that hold script. The card says "This site holds script (…). The check reads links and what a page loads, not what script does." (`chat.site.script`). `SiteView.modules` lists the files that ask for a module: "Script is asked for as a module in … A browser loads no module from a folder, so it may not run. …" (`chat.site.modules`). Open stays on in both cases |
| Script in the window | None of a site, ever. The preview is filtered (`staticPagePreview`) and stands in a frame that runs no script; a site's script runs only in the browser the person opens it in |
| The consent dialog | `ExecutionConsentDialog.vue`, as before in looks and answers. `ChatView.send` shows it only after `isSiteTurn` said the message is no site turn; a second send waits while that is read |

## 7. W5 — the project's purpose

`Project` gains one optional field:

```jsonc
"purpose": "study" // study | legal | data | absent
```

It selects four starter prompts on the empty chat, the first-steps card, and
the parrot's first answer. It is not sent to the workspace.

### The comfortable chat, as built (first part of W5)

Nothing here changes what the app tells the window. It is the window's own.

| Point | Rule |
| ----- | ---- |
| A link in an answer | A click, Enter on it, or the middle button opens it in the browser through `open_url`. The window never follows a link itself. Only `http://` and `https://` open; anything else does nothing. The button of the context menu opens nothing |
| What is a link | A link written as one, or a full address. A bare name with a dot is text: `summary.md` and `main.py` are file names, not sites (`withAnswerLinks`: linkify without fuzzy links and mail addresses) |
| Sources | Under a finished answer with web links: one chip for each page, numbered in the order the answer names them, with the site's name (the host without `www.`). Two links into one page (they differ only after `#`) are one source. Eight are shown, the rest are counted. `sourcesOf` in `src/lib/sources.ts` |
| Following | New text moves the view only while the person is at the end (within 48 px). A move upwards ends that; coming back to the end, or "Jump to latest", starts it again. Sending a message and opening a chat go to the end whatever was read before. `useStickToBottom` |
| Who moves the view | The person and the component only. The list turns the browser's scroll anchoring off (`overflow-anchor: none`): with it on, a step list that folds above the view moves the view up by itself, and that would count as the person's move |
| A message that grows by itself | A preview that loads or a picture that arrives after the turn changes the height of a message without new text and without a scroll. The height of every message is watched; while the person is at the end the view follows, further up it stays. The welcome of an empty chat and the task cards are no messages: they are read from the top, and their growing moves nothing |
| A chat that is put aside | The screens are kept while another one is shown, and the list then leaves the page: it has no sizes, which read like "at the end", and the browser forgets where its view stood. A list out of the page is not read and not moved. When the person comes back the view is where it was: at the end while following, else where they read, and an empty chat at its top |
| The end of a turn | What a turn leaves when it ends (the receipt, the sources, the next steps) is followed like its words: only while the person is at the end |
| The row under the last answer | Only under the last message, when it is an answer with words to a question, and no turn runs. "Ask again" sends the same question; the old exchange leaves the chat in the moment that turn starts, not before, so a question that does not go out leaves everything as it was. After a turn that was stopped or failed the row offers only that |
| A next step | "Shorter", "More detail", "As a table", and "Check the sources" where the project searches the web. Each sends one sentence as the person's next message, in the language of the window |
| The composer is the person's | A message from the row does not go through the composer (`useSendGate.sendAside`). What is typed there stays, whether the message goes out at once, waits for the question about programs, or does not go out at all. A message from the composer empties it only of itself: what the person writes while the message is read, or while their yes is kept, stays (`goOut`) |
| Nothing leaves the chat for nothing | A message that waits, to be read or for the person's answer about programs, goes out only when the chat on screen is still its own, no turn runs, and a Chat model is still there (`stillThere`). Otherwise it does not go out, and the exchange it would have replaced stays |
| The way of a message | One place, `useSendGate`: from the composer or from the row; in a project with skills the message is read first (`02` §6) and a second send waits for that; the question about programs is asked once before a skill turn that is no site turn, and while a yes to it is written down no other message passes. A message goes out only into the project and the chat it was written in: when another one is on screen after the reading, or after the answer to the question was kept, it is dropped. One pick of the row runs at a time (`useFollowUps`) |

Not in this part: the purpose and its starters, edit and resend, Continue
for an answer that was cut off (the app does not yet tell the window why an
answer ended), and the next step "turn into a document".

### The guided start, as built (second part of W5)

| Rule | As built |
| ---- | -------- |
| The purpose | `study`, `legal`, `data`, or none. One optional field of the project file; a file from before it opens as it did. The app keeps a word it knows and drops any other (`normalize_purpose`); an empty one in an update takes it back. It is not sent to the workspace |
| One list | `PURPOSES` in `projects/mod.rs` and in `src/lib/purposes.ts`, held together by `parrotContract.spec.ts`. Each purpose is also an answer to the consultant's first question, and never the one an unanswered question stands for |
| Where it is asked | In the dialog of a new project, where nothing is chosen until the person chooses, and in the dialog that renames one. In the empty chat of a project that does not say yet. "Change" in the empty chat asks again and can take the answer back. The project settings name it |
| A rename | Sends the purpose only when it changed |
| The ideas | Four for each purpose, in five languages (`chat.starters.<purpose>.<n>`), under the welcome of an empty chat. Each has a title and the text that goes into the composer, and every text holds at least one gap in [brackets] (`purposes.spec.ts`). The card shows the first two lines of that text |
| An idea in the composer | A click puts the text there and selects its first gap, so the next key replaces it. What the person had typed stays under it, after an empty line. Nothing is sent |
| Where the ideas are not | A project with a skill turned on shows its task cards in the empty chat, as before, and no ideas |
| The consultant | "Help me choose" answers its first question with the purpose of the project until the person answers it; a click on that same answer makes it theirs, which is why a choice takes `click` as well as `change`. Another project answers anew. A team on screen, or one still on its way, is worked out again when the answer of the project changes, and the reply to the older answer is dropped. Where no team could be worked out the question follows and nothing is asked by itself |
| Not built | The first-steps card with ticks. The pills over the chat already count chats, notes and files; a card for research and documents needs counts the window does not have |

### Continue, as built (third part of W5)

| Rule | As built |
| ---- | -------- |
| What the app tells | A chat turn whose model stopped at its length limit sends `chat://truncated` before it ends. That existed; the window used to write a sentence into the answer |
| What the answer remembers | `outcome: "cut"`, next to `failed` and `stopped`. The app keeps the outcome as text and the window owns the words (`knownOutcome`), so the chat file needs no change, and a chat opened again still knows |
| The answer itself | Holds only what the model wrote. It goes back to the model with the next question, so the app's own sentence no longer stands in it. A chat kept before this step keeps the sentence it has |
| Where it is said | The receipt of the turn ("Cut off", marked like a stopped turn, not like a failed one) and the row under the answer ("The answer was cut off.") |
| Continue | The first button of that row, only under an answer that was cut off. It sends one sentence as the person's next message, in the language of the window, the way the other next steps do: not through the composer |
| The rest of the row | "Ask again" stays. Shorter, more detail and the table are for a whole answer, and are back once the rest has arrived |
| Not covered | A skill turn and a site turn do not tell the window that an answer was cut off |

### Edit, as built (fourth part of W5)

| Rule | As built |
| ---- | -------- |
| Which message | The last message of the person, once its answer is there and no turn runs: the same exchange "Ask again" takes. An answer that failed or was stopped counts. No earlier message can be changed: everything after it would have to go |
| Edit | The message goes into the composer, with the focus. Nothing is sent and nothing leaves the chat. What stood in the composer is kept (`useSendGate.edit`) |
| While it is changed | A bar over the composer says what a send does and offers "Cancel". The message and its answer are marked in the chat, and the row under the answer is gone: the answer it speaks of is on its way out |
| Send | The changed message takes the place of the old one and its answer, in the moment the turn starts, the way "Ask again" does. The composer gets back what was typed before. Through the question about programs it stays a change: dismissed, nothing has moved |
| Let it be | "Cancel" or Escape in the composer: the composer holds again what was typed before. Not taken while the changed message is read or the person is asked: it is already on its way |
| When it ends by itself | Another chat or a new one, another project (before its draft is put away), or another message that becomes the last one. A starter from Agents and a research export are messages of their own and end it first |
| Keyboard | The button is reached by Tab and shows with the focus, like "Copy" and "Keep" now do. Escape in the composer is taken only while a message is changed, and not the Escape that closes an input method's candidate |
| Dictation | A take keeps the text it began in and writes it back with every word it hears. So a take that runs is ended before the composer is given another text: when the message goes in to be changed, and when what was typed comes back (`dropTake` in `useSendGate`). What the take had written so far counts as typed. A take that was ended writes nothing more, however late its last words arrive, and leaves the next take alone (`useDictation.stop` answers `null`) |
| Not covered | Files a turn wrote stay on disk when its answer leaves, as with "Ask again". A message cannot be changed while its answer is still written: Stop first |

## 8. W6 — the local gateway

- Listener: `127.0.0.1:<port>`, port kept in the config, default chosen by
  the system on first start and then fixed. Loopback peers only, `Host` must
  be the loopback address.
- Auth: `x-api-key: <local token>` or `Authorization: Bearer <local token>`.
  The token is random, 32 bytes, kept in the OS secret store under its own
  name, shown once on the page with a copy button.
- Routes: `POST /v1/messages`, `POST /v1/messages/count_tokens`,
  `GET /v1/models`. Anything else answers 404.
- The body is forwarded as sent, with `model` replaced by the mapped catalog
  key when a rule matches. Rules are an ordered list of
  `{ from: "<id or prefix*>", to: "<catalog key>" }`. No match forwards the
  id unchanged, and the workspace's own alias map decides.
- The outgoing request carries the desktop key and none of the caller's auth
  headers. `anthropic-version` and `anthropic-beta` pass through.
- Log: one JSON line per request in `gateway-log.jsonl` in the config folder:
  time, route, model asked, model sent, status, milliseconds, bytes in and
  out, token counts when the stream reports them. With "keep bodies" on, the
  request and response bodies go to a file per request beside it. The log
  keeps the last 500 requests and 200 MB of bodies. No key, no token.
