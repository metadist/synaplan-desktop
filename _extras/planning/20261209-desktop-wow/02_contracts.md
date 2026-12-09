# Contracts — the shapes to code against

Every new field is optional. An older workspace sends none of them, an older
app ignores all of them.

## 1. SV1 — model facts in `GET /v1/models/catalog`

An entry keeps today's seven fields. It may also carry:

| Field | Type | Meaning | Absent means |
| ----- | ---- | ------- | ------------ |
| `description` | string | The catalog's one-line description, in English | No description |
| `quality` | number 0–10 | The catalog's quality figure | Unknown |
| `priceIn`, `priceOut` | number | USD per million tokens in and out (text models) | Unknown |
| `priceKnown` | boolean | `false`: the row has no published price. Then both prices are absent | Unknown |
| `country` | string | ISO 3166-1 alpha-2 in upper case, or `EU`. Where the provider processes the data | Not published |
| `local` | boolean | `true`: the model runs on the operator's own machines. `country` is then absent | `false` |
| `features` | string[] | The catalog's feature names (`reasoning`, `vision`, `tool_use`, …) | None listed |
| `contextWindow` | integer | Tokens in and out together | Unknown |
| `effortLevels` | string[] | Thinking levels the gateway maps for this model on `POST /v1/messages`, cheapest first. Names from `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max` | No level can be set |
| `effortDefault` | string | The level used when none is sent. Only with `effortLevels` | The provider decides |

Rules on the server:

- `country` and `local` come from the row's `meta.jurisdiction` when it has
  one (`local` → `local: true`), else from the provider's branding
  (`circle-flags:<cc>` → `CC`, a local provider → `local: true`,
  `circle-flags:un` → neither field).
- `effortLevels` is listed only where a level sent in the body reaches the
  provider: Anthropic models with a ladder, OpenAI models on the Responses
  route, Gemini models that take a thinking level. Every other route strips
  the field today, so its models list none.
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
| `detail` | On `start` only. The search words for the two searches, the host name for `web_fetch`, the file name for `read_document`. At most 160 characters. Never present for `tool` |
| `ok` | On `end` only. `false` when the call returned an error |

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
- A step in the window: `{ kind, detail, status: 'running' | 'ok' | 'error',
  startedAt, endedAt }`. The reducer is pure (`src/lib/turnSteps.ts`).
- Stored with the message: `steps` (kind, detail, status, milliseconds) and
  `elapsedMs`. `StoredChatMessage` gains both as optional fields. Thinking
  text is shown while it arrives and is not stored.
- The receipt under an answer: model name, total time, and the steps in
  short ("searched the web · read 2 pages"). A click opens the list.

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
{ "version": 1, "models": { "<catalog key>": { "turns": 12, "firstWordMs": 840, "wordsPerSecond": 31.5 } } }
```

A rolling mean over the last 20 turns per model. Only plain chat turns
without web search and without a thinking step count, so one model's figure
is comparable with another's.

## 5. W3 — the parrot

Three answers, all optional:

| Question | Values |
| -------- | ------ |
| `work` | `study`, `legal`, `data`, `everyday` |
| `place` | `anywhere`, `europe`, `own` |
| `priority` | `best`, `fast`, `cheap` |

`europe` keeps models whose `country` is an EU or EEA member, or `EU`, and
models with `local: true`. `own` keeps only `local: true`. A model without
the fact is left out as soon as `place` is not `anywhere`, and the card says
how many were left out for that reason.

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

A typed question goes to one model call with the facts as a table in the
system text and the instruction to answer in the person's language and to end
with a fenced `json` block of `{ "picks": { "<slot>": "<id>" }, "effort":
"<level>" }`. Rust parses the block, keeps a pick only when the id is in the
catalog, available, in that slot and inside `place`, and fills every other
slot from the rules.

## 6. W4 — the website

A turn is a site turn when the person's message asks for a website
(`isSiteRequest`, five languages, no verb list for the rest of the sentence).
It runs as a skill turn without `run_program`, so it needs no consent.

- Folder: `<project>/out/sites/<slug>/`, slug from the first words of the
  request, made unique with `-2`, `-3`.
- The instruction names the folder and asks for `index.html`, at least three
  further pages, one `styles.css`, the same navigation on every page,
  relative links only between the pages, a "References" or "Sources" part
  with full `https://` links where the content relies on a source, inline
  SVG for every picture, and no remote resource of any kind.

```rust
pub struct SiteReport {
    pub index: Option<String>,      // absolute path of index.html
    pub title: String,              // <title> of index.html
    pub pages: Vec<SitePage>,       // every .html file, index first
    pub broken: Vec<BrokenLink>,    // page, target
    pub remote: Vec<String>,        // src/href of scripts, styles, images that leave the folder
}
```

- After the model stops, `check_site` runs. With a missing index, a broken
  link or a remote resource the model gets the list and one more round, at
  most twice.
- `turn://site` carries the report. The window opens `index` in the browser
  when `broken` is empty, the index exists, and the setting is on. The card
  shows the preview, the pages, Open and Show in folder.
- `ChatArtifact` gains `kind: 'site'` with `path` = the index. The card
  reads the pages again from disk through `read_site`.
- Output budget for a site turn: the catalog's `maxOutput`, at most 16,384,
  instead of 8,192.

## 7. W5 — the project's purpose

`Project` gains one optional field:

```jsonc
"purpose": "study" // study | legal | data | absent
```

It selects four starter prompts on the empty chat, the first-steps card, and
the parrot's first answer. It is not sent to the workspace.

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
