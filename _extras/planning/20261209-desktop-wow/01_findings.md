# Findings — version 1.0 as it is

Read on 2026-12-09 at `synaplan-desktop` `d54ad19` and `synaplan` `ddd3da2b0`.
Paths without a repository name are in `synaplan-desktop`.

## 1. What a turn shows

- `src/components/ChatActivity.vue` renders one of six labels (`thinking`,
  `web`, `image`, `audio`, `video`, `document`), three dots, and after three
  seconds the elapsed time. After twenty seconds it adds "still working".
- The label is chosen before the request leaves: `web` when the project has
  web search on, else `thinking` (`src/composables/useStreamTurn.ts`,
  `dispatchSend`). It does not change while the turn runs.
- The plain chat parser keeps text, `max_tokens`, the end and errors, and
  drops every other event (`src-tauri/synaplan-core/src/sse.rs`,
  `parse_block`). Thinking deltas and tool blocks are among the dropped.
- The server hides its own tool rounds. `MessagesEventEmitter` (synaplan,
  `backend/src/AI/Messages/`) suppresses the `tool_use` blocks of the tools
  Synaplan runs (`web_search`, `web_fetch`, `knowledge_search`,
  `read_document`) and emits `ping` while they run
  (`GatewayOwnedTools::execute`, every 15 seconds and after each call). The
  names arrive once, at the end, in `message_delta.delta.synaplan_server_tools`.
  So during a search the app has nothing to show but a counter.
- A skill turn does show steps (`useAgentTurn.ts`, `agent://tool`). The text
  of each step is an English sentence built in Rust
  (`agent_tools.rs`, `tool_start_summary`: "Listing", "Reading", "Writing",
  "Running"), in every interface language.
- Steps are not stored. `StoredChatMessage` has `role`, `content`, `model`,
  `createdAt`, `artifacts` (`projects/chats.rs`). A chat opened from history
  shows the answer and no trace of the work.

## 2. Choosing models

- `src/views/ModelsView.vue` lists eight slots, each a `<select>`
  (`ModelSlotRow.vue`). An option reads `providerId · name`, grouped by
  provider service, sorted by provider id. The chat toolbar shows the
  provider id of the Chat model.
- `CatalogEntry` carries `id`, `providerId`, `service`, `name`, `available`,
  `unavailableReason`, `maxOutput` (`catalog.rs`). That is all the workspace
  sends (`CapabilityCatalog::toEntry`, synaplan).
- The workspace has much more per model: `quality`, `rating`, prices in and
  out, `description`, `features` (`reasoning`, `vision`, `tool_use`, …),
  `meta.context_window`, `meta.jurisdiction` on 79 rows, a jurisdiction flag
  per provider (`ProviderBranding::flag`, `local`), and the reasoning levels
  per model family (`ReasoningLevelCatalog`). The web model list
  (`GET /api/v1/config/models`, `ModelRow`) already publishes most of it,
  but that route needs a scope the desktop key does not have.
- A fresh project gets the workspace default in every slot
  (`fill_unset_slots`). That works, and it is also why most people never
  learn there was a choice.

## 3. Thinking

- The gateway reads `output_config.effort` and `thinking` from a Messages
  body and maps them for OpenAI reasoning models on the Responses route
  (`OpenAiMessagesTranslator::responsesEffort`) and for Gemini 4
  (`Gemini4Models::thinkingLevelFromMessagesRequest`). Anthropic models get
  the body as sent. Every other route strips both keys.
- The app sends neither (`messages.rs` `chat_body`, `agent.rs` `agent_body`).

## 4. Websites

- `classifyGeneration` knows pictures, sound, video and "a document". A
  website is none of them.
- Without an enabled skill the request is a plain chat turn. The model
  answers with HTML in a code block.
- With a skill enabled the agent prompt says to write the file with the
  matching skill (`agent_tools.rs`, step 4). The bundled `web-report` skill
  turns one Markdown file into one page.
- `write_file` creates folders below the out-box (`tools.rs`, `tool_write`),
  so a site of several files is possible today. Nothing asks for it, checks
  it, or opens it.
- A written `.html` file becomes a `page` artifact with a static, offline
  preview (`PagePreview.vue`, `pagePreview.ts`) and an Open button
  (`open_path`). Nothing opens by itself.

## 5. Starting a project

- The create dialog asks for a name and a dictation language
  (`ProjectFormDialog.vue`).
- An empty chat shows a welcome card with three or four actions: ask, add
  files, new note, research (`ChatThread.vue`). The example tiles
  (`TaskStudio.vue`) appear only when a skill is enabled and are about
  skills, not about a line of work.

## 6. Daily friction

| What | Where |
| ---- | ----- |
| A link in an answer has no handler. The webview does not open it in the browser | `MessageText.vue` renders `v-html` and binds only image errors |
| Every token scrolls to the bottom, also while the person reads further up | `useStreamTurn.ts` `appendAssistantText` → `scrollToBottom` |
| An answer cannot be asked again. Only a failed turn has "resend" | `ChatView.vue`, `stream.resend()` behind `retryAttempt` |
| A cut-off answer appends a sentence and stops | `chat://truncated` → `chat.answerTruncated` |
| After an answer nothing suggests a next step | `ChatThread.vue`: Copy and Keep only |

## 7. Claude Code

- The gateway already resolves a Claude Code model id against the model
  table: exact provider id, exact name, the operator's `MODEL_ALIASES` map
  with `*` wildcards, then the id without its date
  (`MessagesModelResolver`, synaplan). The mapping belongs to the
  installation, not to a person.
- A paired desktop key may call `/v1/*` (`ApiKeyScope`, `desktop:messages`).
- The app already runs a loopback listener with a `Host` check and a state
  value for the browser connect (`connect.rs`), written with the standard
  library only.

## 8. What is good and stays

- One Chat model per project, and the sentence that says so.
- The static page preview.
- The confinement of every file tool and the no-shell rule.
- The research run and its card.
- `protocol: 1` and the frozen fixtures.
