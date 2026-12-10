//! The client-owned tool loop (B2). The Messages gateway supports Anthropic-style
//! tool use: we send `tools`, the model answers with `tool_use` blocks and
//! `stop_reason: "tool_use"`, we execute them locally (via a caller-provided
//! dispatcher so this crate stays Tauri-free), append `tool_result` blocks, and
//! loop until the model stops calling tools or a hard iteration cap is hit.
//!
//! Each round streams (`stream: true`). Text deltas are emitted as they arrive.
//! Tool-use blocks are reassembled from `input_json_delta` and run only after
//! the round's `stop_reason`, so a cut-off call is never executed. Plain chat
//! still uses [`crate::messages::stream_chat`].

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{json, Value};

use crate::http;
use crate::messages::{
    error_from_response, take_valid_utf8, under_bare_id, ChatError, TurnContext,
};
use crate::steps::{is_thinking_block, StreamSignal};

/// A tool advertised to the model.
///
/// Two kinds share this struct. A *client* tool carries `input_schema` and is
/// executed on this computer by the dispatcher. A *server* tool
/// (`server_type: Some(..)`) is a capability request the gateway answers
/// itself — the desktop never sees a call for it, only the final text.
#[derive(Debug, Clone)]
pub struct AgentTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    /// Anthropic server-tool type (e.g. `web_search_20250305`); `None` for a
    /// client tool.
    pub server_type: Option<String>,
}

impl AgentTool {
    /// A client tool the dispatcher executes locally.
    pub fn client(name: &str, description: &str, input_schema: Value) -> Self {
        Self {
            name: name.to_string(),
            description: description.to_string(),
            input_schema,
            server_type: None,
        }
    }

    /// The wire shape for the `tools` array.
    pub fn to_declaration(&self) -> Value {
        match &self.server_type {
            Some(kind) => json!({ "type": kind, "name": self.name }),
            None => json!({
                "name": self.name,
                "description": self.description,
                "input_schema": self.input_schema,
            }),
        }
    }
}

/// Anthropic server-tool names the desktop never executes. The gateway may
/// inject `web_fetch` even when the client only declared `web_search`.
pub const SERVER_TOOL_NAMES: &[&str] = &[
    "web_search",
    "web_fetch",
    "knowledge_search",
    "read_document",
];

/// Whether `name` is an Anthropic server tool the desktop must not run or
/// answer with a generic `tool_result`.
pub fn is_server_tool_name(name: &str) -> bool {
    SERVER_TOOL_NAMES.contains(&name)
}

/// The content-block type Anthropic requires next to a server-tool use.
pub fn server_result_type_for(name: &str) -> Option<&'static str> {
    match name {
        "web_search" => Some("web_search_tool_result"),
        "web_fetch" => Some("web_fetch_tool_result"),
        "knowledge_search" => Some("knowledge_search_tool_result"),
        "read_document" => Some("read_document_tool_result"),
        _ => None,
    }
}

fn is_server_tool_result_type(typ: &str) -> bool {
    matches!(
        typ,
        "web_search_tool_result"
            | "web_fetch_tool_result"
            | "knowledge_search_tool_result"
            | "read_document_tool_result"
    )
}

/// `server_tool_use`, `web_fetch` as `tool_use`, or Anthropic `srvtoolu_*`.
/// Catalog `web_search` (`toolu_*`) is a normal client-style call.
pub fn is_server_tool_use_block(block: &Value) -> bool {
    match block.get("type").and_then(Value::as_str) {
        Some("server_tool_use") => true,
        Some("tool_use") => {
            let name = block.get("name").and_then(Value::as_str).unwrap_or("");
            let id = block.get("id").and_then(Value::as_str).unwrap_or("");
            name == "web_fetch"
                || name == "knowledge_search"
                || name == "read_document"
                || (name == "web_search" && id.starts_with("srvtoolu_"))
        }
        _ => false,
    }
}

/// The web-search server tool. In `auto` mode the Synaplan gateway takes this
/// declaration over and runs the search with the workspace's provider; when
/// none is configured it is forwarded to an upstream that can honour it.
pub fn web_search_tool() -> AgentTool {
    AgentTool {
        name: "web_search".to_string(),
        description: String::new(),
        input_schema: Value::Null,
        server_type: Some("web_search_20250305".to_string()),
    }
}

/// Anthropic page-fetch server tool. Synaplan injects this on Anthropic
/// routes and never executes it; the desktop must not treat the call as a
/// client tool.
pub fn web_fetch_tool() -> AgentTool {
    AgentTool {
        name: "web_fetch".to_string(),
        description: String::new(),
        input_schema: Value::Null,
        server_type: Some("web_fetch_20250910".to_string()),
    }
}

/// Server tools declared when a project has Web on (`web_search` + `web_fetch`).
pub fn web_server_tools() -> Vec<AgentTool> {
    vec![web_search_tool(), web_fetch_tool()]
}

/// The outcome of executing one tool call, produced by the dispatcher.
#[derive(Debug, Clone)]
pub struct ToolDispatchResult {
    /// Text sent back to the model as the `tool_result`.
    pub content: String,
    pub is_error: bool,
    /// A short, human-facing line for the run activity UI.
    pub summary: String,
    /// A produced file path, if any (surfaced as an artifact card).
    pub artifact: Option<String>,
}

/// Events emitted during a turn, mapped to Tauri events by the caller.
#[derive(Debug, Clone)]
pub enum AgentEvent {
    Text(String),
    /// The model thinks, or Synaplan runs a call of its own.
    Signal(StreamSignal),
    ToolStart {
        name: String,
        input: Value,
    },
    ToolEnd {
        name: String,
        result: ToolDispatchResult,
    },
    Cancelled,
    Done,
}

impl From<RoundItem> for AgentEvent {
    fn from(item: RoundItem) -> Self {
        match item {
            RoundItem::Text(text) => Self::Text(text),
            RoundItem::Signal(signal) => Self::Signal(signal),
        }
    }
}

/// Hard cap on model↔tool round-trips per user turn. A multi-file task (list a
/// folder, read a skill, convert three workbooks, read them back, write the
/// result) needs well over a dozen rounds; the tool timeout bounds each one.
pub const MAX_ITERATIONS: usize = 40;
/// Output budget per model round. A `write_file` carrying a whole document
/// easily needs several thousand tokens; every supported provider accepts this.
const MAX_TOKENS: u32 = 8192;
const WRAP_UP_MAX_TOKENS: u32 = 800;

/// Sent when a round ended with `stop_reason: max_tokens`: the reply (and any
/// tool call in it) was cut off, so nothing from it is executed.
pub const CONTINUE_AFTER_CUTOFF: &str = "Your previous reply was cut off by the output length limit before it was complete, so none of its tool calls were executed. Continue where you stopped. Keep each write_file under about 1,500 words and split larger documents into several files or several write_file calls.";

/// The instruction sent when the step budget is spent, so the turn still ends
/// with a truthful answer instead of silence.
pub const WRAP_UP_INSTRUCTION: &str = "You have used the maximum number of tool steps for this turn and cannot call any more tools now. In the user's language, tell them briefly what you completed (with file paths), what is still missing, and that they can reply \"continue\" to let you carry on.";

/// One nudge when this turn used web search and neither the answer nor a
/// written file names an https source. Not a link-count rewrite.
pub const NAME_SOURCE_INSTRUCTION: &str =
    "You used web search but named no source. Add the https links of the pages you used.";

/// The single extra step the loop may add before it ends a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileNudge {
    /// The user asked for a file and the model only answered in chat.
    Finish,
    /// Web search ran but no https source was named.
    NameSource,
}

impl FileNudge {
    pub fn text(self, state: &FileTurnState) -> String {
        match self {
            FileNudge::Finish => format!(
                "You have not written the file the user asked for. Call write_file now with the exact filename {}. Do not only answer in chat.",
                state.requested_name.as_deref().unwrap_or("they named")
            ),
            FileNudge::NameSource => NAME_SOURCE_INSTRUCTION.to_string(),
        }
    }
}

/// What this turn has written, used to decide a single file / sources nudge.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FileTurnState {
    pub wrote_file: bool,
    pub wrote_path: Option<String>,
    pub requested_name: Option<String>,
    pub https_urls_written: usize,
    pub asked_write: bool,
    /// This turn observed `web_search` or `web_fetch`.
    pub used_web: bool,
    /// The reply or a written file already contains an `https://` link.
    pub named_source: bool,
    pub finish_nudge_sent: bool,
    pub source_nudge_sent: bool,
}

const KNOWN_FILE_EXTS: &[&str] = &[
    ".md", ".txt", ".json", ".csv", ".html", ".htm", ".doc", ".docx", ".xls", ".xlsx", ".ppt",
    ".pptx", ".pdf", ".eml", ".ics", ".vcf",
];

/// Names `write_file` can produce, and the chat fallback may store, as plain
/// text. A missing `.pdf` or `.docx` is never a requested output: storing the
/// chat reply under that name would leave a broken document.
const TEXT_OUTPUT_EXTS: &[&str] = &[".md", ".txt", ".json", ".csv", ".html", ".htm"];

/// The user's first message as plain text (ignores later tool_result arrays).
pub fn first_user_text(messages: &[Value]) -> String {
    textual_user_message(messages.iter())
}

/// The latest textual user turn. Tool-result arrays are skipped so a later
/// `tool_result` does not hide the request, and an earlier “hello” does not
/// drive file enforcement for the current turn.
pub fn latest_user_text(messages: &[Value]) -> String {
    let latest = textual_user_message(messages.iter().rev());
    if latest.is_empty() {
        first_user_text(messages)
    } else {
        latest
    }
}

fn textual_user_message<'a, I>(messages: I) -> String
where
    I: Iterator<Item = &'a Value>,
{
    messages
        .filter(|m| m.get("role").and_then(Value::as_str) == Some("user"))
        .find_map(|m| m.get("content").and_then(Value::as_str))
        .unwrap_or("")
        .to_string()
}

/// Filenames with a known extension in `text`, in order, without duplicates.
pub fn filenames_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for token in text.split(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | '"' | '\'' | '(' | ')' | '[' | ']' | '`')
    }) {
        if token.contains("://") || token.to_ascii_lowercase().starts_with("www.") {
            continue;
        }
        let t = token
            .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-' && c != '_')
            .trim_end_matches('.');
        if is_filename_token(t) && !out.iter().any(|have: &String| have.eq_ignore_ascii_case(t)) {
            out.push(t.to_string());
        }
    }
    out
}

fn has_ext(token: &str, exts: &[&str]) -> bool {
    let lower = token.to_ascii_lowercase();
    exts.iter().any(|ext| {
        lower.ends_with(ext)
            && lower.len() > ext.len()
            && !lower[..lower.len() - ext.len()].ends_with('.')
    })
}

fn is_filename_token(token: &str) -> bool {
    has_ext(token, KNOWN_FILE_EXTS)
}

fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// A text filename that does not exist in a readable folder or the out-box is
/// a requested output. The last such name is the file to write. Works in every
/// language: there is no verb list.
pub fn requested_write_filename(text: &str, exists: impl Fn(&str) -> bool) -> Option<String> {
    filenames_in(text)
        .into_iter()
        .rev()
        .find(|name| has_ext(name, TEXT_OUTPUT_EXTS) && !exists(name))
}

/// True when the latest message names a file that is not already on disk.
pub fn user_asked_to_write_a_file(text: &str, exists: impl Fn(&str) -> bool) -> bool {
    requested_write_filename(text, exists).is_some()
}

fn wrote_requested_file(state: &FileTurnState) -> bool {
    if !state.wrote_file {
        return false;
    }
    let Some(name) = state.requested_name.as_deref().filter(|n| !n.is_empty()) else {
        return true;
    };
    let Some(path) = state.wrote_path.as_deref() else {
        return false;
    };
    base_name(path).eq_ignore_ascii_case(base_name(name))
}

/// A `read_file` of the requested name means the person meant an input that
/// sits somewhere the existence check did not look (a subfolder, a typo).
/// The turn then no longer insists on writing it.
fn note_read_of_requested(state: &mut FileTurnState, read_path: &str) {
    let Some(name) = state.requested_name.as_deref() else {
        return;
    };
    if base_name(read_path).eq_ignore_ascii_case(base_name(name)) {
        state.asked_write = false;
    }
}

/// Count unique `https://` URLs. The words “HTTP URL” and `http://` links
/// do not match.
pub fn http_url_count(text: &str) -> usize {
    extract_http_urls(text).len()
}

/// Lines that contain a real `https://` URL. Three links on one line count
/// as one, matching the “one link per line” contract.
pub fn https_url_line_count(text: &str) -> usize {
    text.lines()
        .filter(|line| line.contains("https://"))
        .count()
}

/// Unique `https://` URLs in appearance order. Trailing punctuation and
/// Markdown `)` wrappers are stripped. The words “HTTP URL” and `http://`
/// links do not match.
pub fn extract_http_urls(text: &str) -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("https://") {
        let slice = &rest[start..];
        let end = https_url_end(slice);
        let url = slice[..end]
            .trim_end_matches(['.', '!', '?', ':'])
            .to_string();
        if url.len() > 10 && !urls.iter().any(|u| u.eq_ignore_ascii_case(&url)) {
            urls.push(url);
        }
        rest = if end == 0 { &slice[1..] } else { &slice[end..] };
    }
    urls
}

fn https_url_end(slice: &str) -> usize {
    slice
        .find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"' | '\'' | ',' | ';'))
        .unwrap_or(slice.len())
}

/// File body to persist when the model answered in chat instead of calling
/// `write_file`. The reply is stored as written. Links are not invented.
pub fn file_content_from_chat(_state: &FileTurnState, reply: &str) -> Option<String> {
    let trimmed = reply.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Write the requested file from chat text when the model never called
/// `write_file` (or wrote it without source URLs). Same loop the window uses.
pub fn persist_requested_file<D, E>(
    state: &mut FileTurnState,
    reply: &str,
    dispatch: &mut D,
    emit: &mut E,
) -> bool
where
    D: FnMut(&str, &Value) -> ToolDispatchResult,
    E: FnMut(AgentEvent),
{
    if !state.asked_write || wrote_requested_file(state) {
        return false;
    }
    let Some(content) = file_content_from_chat(state, reply) else {
        return false;
    };
    let path = state
        .requested_name
        .clone()
        .unwrap_or_else(|| "notes.md".to_string());
    let input = json!({ "path": path, "content": content });
    emit(AgentEvent::ToolStart {
        name: "write_file".to_string(),
        input: input.clone(),
    });
    let result = dispatch("write_file", &input);
    let ok = !result.is_error;
    if ok {
        state.wrote_file = true;
        state.wrote_path = Some(path);
        state.https_urls_written = http_url_count(&content);
    }
    emit(AgentEvent::ToolEnd {
        name: "write_file".to_string(),
        result,
    });
    ok
}

/// At most one “write the file” nudge and one “name your sources” nudge.
pub fn next_file_nudge(state: &FileTurnState) -> Option<FileNudge> {
    if state.asked_write && !wrote_requested_file(state) && !state.finish_nudge_sent {
        return Some(FileNudge::Finish);
    }
    if state.used_web && !state.named_source && !state.source_nudge_sent {
        return Some(FileNudge::NameSource);
    }
    None
}

/// The conversation for the wrap-up call: the turn so far plus the instruction.
pub fn wrap_up_messages(mut messages: Vec<Value>) -> Vec<Value> {
    messages.push(json!({ "role": "user", "content": WRAP_UP_INSTRUCTION }));
    messages
}

/// Client-tool names declared on this request. Server tools are omitted: the
/// gateway owns those and they must not be replayed as `tool_use`.
pub fn declared_client_names(tools: &[AgentTool]) -> HashSet<String> {
    tools
        .iter()
        .filter(|t| t.server_type.is_none())
        .map(|t| t.name.clone())
        .collect()
}

/// The assistant blocks a client may replay: non-empty `text`, declared
/// client `tool_use`, and server-tool use/result *pairs*. Falls back to one
/// placeholder text block so the turn is never empty.
pub fn echo_blocks(content: &Value) -> Value {
    echo_declared_blocks(content, None)
}

/// Like [`echo_blocks`], but drops client `tool_use` whose name is not in
/// `allowed`. Replaying an invented name (`repo_browser.open_file`) makes
/// the next `/v1/messages` fail with "not in request.tools".
///
/// Server tools (`web_search`, `web_fetch`) are kept only as a matched pair
/// (`server_tool_use` / `tool_use` + the matching `*_tool_result`). An
/// unpaired use is dropped — Anthropic rejects a `web_fetch` use without
/// `web_fetch_tool_result`, and a generic `tool_result` is not a substitute.
///
/// `thinking` and `redacted_thinking` are left out, all of them, on purpose.
/// A signed block holds for the conversation its provider saw. That
/// conversation includes the rounds the workspace ran itself (search, read
/// a document) and the text it added, and none of that reaches this app, so
/// a block sent back from here names a conversation the provider never had
/// and can be refused. A round without any thinking is taken: the model
/// plans the next round from the text, the call and its result. Sending
/// thinking back needs the workspace to keep the conversation it was made
/// in, which is not built.
pub fn echo_declared_blocks(content: &Value, allowed: Option<&HashSet<String>>) -> Value {
    let paired = paired_server_tool_ids(content);
    let kept: Vec<Value> = content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| match b.get("type").and_then(Value::as_str) {
            Some("tool_use") => {
                let name = b.get("name").and_then(Value::as_str).unwrap_or("");
                let id = b.get("id").and_then(Value::as_str).unwrap_or("");
                if is_server_tool_use_block(b) {
                    return paired.contains(id);
                }
                match allowed {
                    None => true,
                    Some(names) => names.contains(name),
                }
            }
            Some("server_tool_use") => b
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| paired.contains(id)),
            Some(typ) if is_server_tool_result_type(typ) => b
                .get("tool_use_id")
                .and_then(Value::as_str)
                .is_some_and(|id| paired.contains(id)),
            Some("text") => b
                .get("text")
                .and_then(Value::as_str)
                .is_some_and(|t| !t.is_empty()),
            _ => false,
        })
        .cloned()
        .collect();
    if kept.is_empty() {
        json!([{ "type": "text", "text": "(no content)" }])
    } else {
        Value::Array(kept)
    }
}

/// Server-tool use ids that already have the correct result block in `content`.
pub fn paired_server_tool_ids(content: &Value) -> HashSet<String> {
    let Some(blocks) = content.as_array() else {
        return HashSet::new();
    };
    let mut uses: Vec<(String, String)> = Vec::new();
    let mut results: HashSet<(String, String)> = HashSet::new();
    for block in blocks {
        let typ = block.get("type").and_then(Value::as_str).unwrap_or("");
        if is_server_tool_use_block(block) {
            if let Some(id) = block.get("id").and_then(Value::as_str) {
                let name = block.get("name").and_then(Value::as_str).unwrap_or("");
                uses.push((id.to_string(), name.to_string()));
            }
        } else if is_server_tool_result_type(typ) {
            if let Some(id) = block.get("tool_use_id").and_then(Value::as_str) {
                results.insert((id.to_string(), typ.to_string()));
            }
        }
    }
    uses.into_iter()
        .filter_map(|(id, name)| {
            let expected = server_result_type_for(&name)?;
            results
                .contains(&(id.clone(), expected.to_string()))
                .then_some(id)
        })
        .collect()
}

/// Ids of server-tool uses in assistant messages that lack a matching
/// `web_*_tool_result` in the same message. Anthropic rejects that shape.
pub fn unpaired_server_tool_use_ids(messages: &[Value]) -> Vec<String> {
    let mut ids = Vec::new();
    for message in messages {
        if message.get("role").and_then(Value::as_str) != Some("assistant") {
            continue;
        }
        let Some(content) = message.get("content") else {
            continue;
        };
        let paired = paired_server_tool_ids(content);
        let Some(blocks) = content.as_array() else {
            continue;
        };
        for block in blocks {
            if !is_server_tool_use_block(block) {
                continue;
            }
            if let Some(id) = block.get("id").and_then(Value::as_str) {
                if !paired.contains(id) {
                    ids.push(id.to_string());
                }
            }
        }
    }
    ids
}

/// Rewrite assistant array-content so replay never sends an unpaired server
/// tool use. String content (cutoff retries) is left alone.
pub fn sanitize_replay_messages(
    messages: &[Value],
    allowed: Option<&HashSet<String>>,
) -> Vec<Value> {
    messages
        .iter()
        .map(|message| {
            if message.get("role").and_then(Value::as_str) != Some("assistant") {
                return message.clone();
            }
            let Some(content) = message.get("content") else {
                return message.clone();
            };
            if !content.is_array() {
                return message.clone();
            }
            let mut copy = message.clone();
            copy["content"] = echo_declared_blocks(content, allowed);
            copy
        })
        .collect()
}

/// The conversation the agent would send after one assistant step: echo
/// (paired server tools + client `tool_use`) and user `tool_result` blocks
/// for declared client tools only.
pub fn follow_up_messages<D>(
    mut messages: Vec<Value>,
    content: &Value,
    tools: &[AgentTool],
    mut dispatch: D,
) -> Vec<Value>
where
    D: FnMut(&str, &Value) -> ToolDispatchResult,
{
    let client_names = declared_client_names(tools);
    let (tool_results, unknown) =
        collect_client_tool_results(content, &client_names, &mut dispatch);
    messages.push(json!({
        "role": "assistant",
        "content": echo_declared_blocks(content, Some(&client_names))
    }));
    push_user_tool_follow_up(&mut messages, tool_results, &unknown, &client_names);
    messages
}

fn collect_client_tool_results<D>(
    content: &Value,
    client_names: &HashSet<String>,
    dispatch: &mut D,
) -> (Vec<Value>, Vec<String>)
where
    D: FnMut(&str, &Value) -> ToolDispatchResult,
{
    let mut tool_results = Vec::new();
    let mut unknown = Vec::new();
    let Some(blocks) = content.as_array() else {
        return (tool_results, unknown);
    };
    for block in blocks {
        if block.get("type").and_then(Value::as_str) != Some("tool_use") {
            continue;
        }
        let name = block
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if is_server_tool_name(&name) {
            continue;
        }
        let id = block
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let input = block.get("input").cloned().unwrap_or_else(|| json!({}));
        if client_names.contains(&name) {
            let result = dispatch(&name, &input);
            tool_results.push(json!({
                "type": "tool_result",
                "tool_use_id": id,
                "content": result.content,
                "is_error": result.is_error,
            }));
        } else if !unknown.contains(&name) {
            unknown.push(name);
        }
    }
    (tool_results, unknown)
}

fn push_user_tool_follow_up(
    messages: &mut Vec<Value>,
    mut tool_results: Vec<Value>,
    unknown: &[String],
    client_names: &HashSet<String>,
) {
    if unknown.is_empty() {
        if !tool_results.is_empty() {
            messages.push(json!({ "role": "user", "content": tool_results }));
        }
        return;
    }
    let nudge = unknown_tool_nudge(unknown, client_names);
    if tool_results.is_empty() {
        messages.push(json!({ "role": "user", "content": nudge }));
    } else {
        tool_results.push(json!({ "type": "text", "text": nudge }));
        messages.push(json!({ "role": "user", "content": tool_results }));
    }
}

/// User-side hint after the model invented a tool. Names only — no paths.
pub fn unknown_tool_nudge(unknown: &[String], available: &HashSet<String>) -> String {
    let mut names: Vec<&String> = available.iter().collect();
    names.sort();
    format!(
        "{} is not a tool you have. Call only: {}. There is no file browser other than list_files and read_file.",
        unknown.join(", "),
        names
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// The non-empty text blocks of an assistant `content` array.
pub fn text_only_blocks(content: &Value) -> Vec<String> {
    content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// UI line when the model called a server tool in a mixed step. The desktop
/// does not execute it and must not answer with a generic `tool_result`.
pub fn server_tool_observed(name: &str) -> ToolDispatchResult {
    ToolDispatchResult {
        content: String::new(),
        is_error: false,
        summary: format!("{name}: ran on the Synaplan server"),
        artifact: None,
    }
}

/// The JSON body of one streaming agent round-trip. Pure so a test can check
/// the project model lands in it.
pub fn agent_body(ctx: &TurnContext, system: &str, messages: &[Value], tools: &Value) -> Value {
    let mut body = json!({
        "max_tokens": MAX_TOKENS,
        "stream": true,
        "system": system,
        "messages": messages,
        "tools": tools,
    });
    ctx.apply_body(&mut body);
    body
}

/// One streamed model round: the content array a non-streaming response would
/// have carried, the stop reason, and server tools the gateway ran itself
/// (`synaplan_server_tools` on `message_delta` — those blocks are not in the
/// live stream).
struct AgentRound {
    content: Value,
    stop_reason: String,
    server_tools: Vec<String>,
}

/// What one round says while it streams.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RoundItem {
    Text(String),
    Signal(StreamSignal),
}

/// Reassembles an Anthropic SSE stream into content blocks, yielding text as
/// it arrives. Tool arguments stay buffered until `content_block_stop`.
struct AgentSseParser {
    buffer: String,
    blocks: BTreeMap<usize, Value>,
    partials: BTreeMap<usize, String>,
    stop_reason: String,
    server_tools: Vec<String>,
    finished: bool,
}

impl AgentSseParser {
    fn new() -> Self {
        Self {
            buffer: String::new(),
            blocks: BTreeMap::new(),
            partials: BTreeMap::new(),
            stop_reason: String::new(),
            server_tools: Vec::new(),
            finished: false,
        }
    }

    /// Feed a chunk. Returns the text deltas and the signals completed by it.
    fn push(&mut self, chunk: &str) -> Result<Vec<RoundItem>, ChatError> {
        self.buffer.push_str(&chunk.replace("\r\n", "\n"));
        let mut items = Vec::new();
        while let Some(idx) = self.buffer.find("\n\n") {
            let block: String = self.buffer[..idx].to_string();
            self.buffer.drain(..idx + 2);
            items.extend(self.consume_block(&block)?);
        }
        Ok(items)
    }

    fn is_thinking(&self, index: usize) -> bool {
        self.blocks
            .get(&index)
            .and_then(|b| b.get("type"))
            .and_then(Value::as_str)
            .is_some_and(is_thinking_block)
    }

    fn content(&self) -> Value {
        Value::Array(self.blocks.values().cloned().collect())
    }

    /// What the round holds so far. A round that Stop ended early is as
    /// complete as it will get.
    fn into_round(self) -> AgentRound {
        AgentRound {
            content: self.content(),
            stop_reason: self.stop_reason,
            server_tools: self.server_tools,
        }
    }

    fn consume_block(&mut self, block: &str) -> Result<Vec<RoundItem>, ChatError> {
        let mut data = String::new();
        for line in block.lines() {
            if let Some(rest) = line.trim_end_matches('\r').strip_prefix("data:") {
                if !data.is_empty() {
                    data.push('\n');
                }
                data.push_str(rest.trim_start());
            }
        }
        let data = data.trim();
        if data.is_empty() || data == "[DONE]" {
            return Ok(Vec::new());
        }
        let json: Value = match serde_json::from_str(data) {
            Ok(v) => v,
            Err(_) => return Ok(Vec::new()),
        };
        let kind = json.get("type").and_then(Value::as_str).unwrap_or("");
        match kind {
            "content_block_start" => {
                let index = json.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let content_block = json
                    .get("content_block")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                self.blocks.insert(index, content_block);
                self.partials.insert(index, String::new());
                if self.is_thinking(index) {
                    return Ok(vec![RoundItem::Signal(StreamSignal::ThinkingStart)]);
                }
            }
            "content_block_delta" => {
                let index = json.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let Some(delta) = json.get("delta") else {
                    return Ok(Vec::new());
                };
                match delta.get("type").and_then(Value::as_str) {
                    Some("text_delta") => {
                        let text = delta.get("text").and_then(Value::as_str).unwrap_or("");
                        if let Some(block) = self.blocks.get_mut(&index) {
                            let so_far = block.get("text").and_then(Value::as_str).unwrap_or("");
                            block["text"] = json!(format!("{so_far}{text}"));
                        }
                        if !text.is_empty() {
                            return Ok(vec![RoundItem::Text(text.to_string())]);
                        }
                    }
                    Some("thinking_delta") => {
                        // The words go to the window. The block keeps what
                        // the stream put into it, and `echo_declared_blocks`
                        // leaves it out of what goes back to the model.
                        let text = delta.get("thinking").and_then(Value::as_str).unwrap_or("");
                        if let Some(block) = self.blocks.get_mut(&index) {
                            let so_far =
                                block.get("thinking").and_then(Value::as_str).unwrap_or("");
                            block["thinking"] = json!(format!("{so_far}{text}"));
                        }
                        if !text.is_empty() {
                            return Ok(vec![RoundItem::Signal(StreamSignal::ThinkingText(
                                text.to_string(),
                            ))]);
                        }
                    }
                    Some("signature_delta") => {
                        let signature =
                            delta.get("signature").and_then(Value::as_str).unwrap_or("");
                        if let Some(block) = self.blocks.get_mut(&index) {
                            let so_far =
                                block.get("signature").and_then(Value::as_str).unwrap_or("");
                            block["signature"] = json!(format!("{so_far}{signature}"));
                        }
                    }
                    Some("input_json_delta") => {
                        let partial = delta
                            .get("partial_json")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        self.partials.entry(index).or_default().push_str(partial);
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                let index = json.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                if let Some(raw) = self.partials.remove(&index) {
                    if !raw.is_empty() {
                        if let (Some(block), Ok(parsed)) = (
                            self.blocks.get_mut(&index),
                            serde_json::from_str::<Value>(&raw),
                        ) {
                            block["input"] = parsed;
                        }
                    }
                }
                if self.is_thinking(index) {
                    return Ok(vec![RoundItem::Signal(StreamSignal::ThinkingEnd)]);
                }
            }
            "synaplan_activity" => {
                return Ok(StreamSignal::from_activity(&json)
                    .map(RoundItem::Signal)
                    .into_iter()
                    .collect());
            }
            "message_delta" => {
                if let Some(stop) = json
                    .get("delta")
                    .and_then(|d| d.get("stop_reason"))
                    .and_then(Value::as_str)
                {
                    self.stop_reason = stop.to_string();
                }
                if let Some(names) = json
                    .get("delta")
                    .and_then(|d| d.get("synaplan_server_tools"))
                    .and_then(Value::as_array)
                {
                    for name in names.iter().filter_map(Value::as_str) {
                        if !self.server_tools.iter().any(|have| have == name) {
                            self.server_tools.push(name.to_string());
                        }
                    }
                }
            }
            "message_stop" => self.finished = true,
            "error" => {
                let msg = json
                    .get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("The server reported an error.")
                    .to_string();
                return Err(ChatError::Server(msg));
            }
            _ => {}
        }
        Ok(Vec::new())
    }
}

/// One round of a turn. A workspace that does not know the model by its key
/// says so before it sends anything: it is asked once more by the provider's
/// id, when that id names the same model ([`under_bare_id`]), and `ctx` keeps
/// that name for the rounds that follow.
#[allow(clippy::too_many_arguments)]
async fn stream_agent_round<E>(
    client: &reqwest::Client,
    base_url: &str,
    url: &str,
    key: &str,
    ctx: &mut TurnContext,
    body: &Value,
    cancel: &AtomicBool,
    mut on_item: E,
) -> Result<AgentRound, ChatError>
where
    E: FnMut(RoundItem),
{
    match round_once(client, url, key, ctx, body, cancel, &mut on_item).await {
        Err(ChatError::ModelUnavailable) => {
            let Some(again) = under_bare_id(base_url, key, ctx, cancel).await else {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(AgentSseParser::new().into_round());
                }
                return Err(ChatError::ModelUnavailable);
            };
            *ctx = again;
            let mut body = body.clone();
            ctx.apply_body(&mut body);
            round_once(client, url, key, ctx, &body, cancel, &mut on_item).await
        }
        other => other,
    }
}

/// One request to `/v1/messages`, read to the end of the round.
async fn round_once<E>(
    client: &reqwest::Client,
    url: &str,
    key: &str,
    ctx: &TurnContext,
    body: &Value,
    cancel: &AtomicBool,
    on_item: &mut E,
) -> Result<AgentRound, ChatError>
where
    E: FnMut(RoundItem),
{
    let req = client
        .post(url)
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .header("accept", "text/event-stream");
    let mut parser = AgentSseParser::new();
    // Stop does not wait for a workspace that is slow to answer, or that
    // never does: the round ends empty, and the turn sees the flag next.
    let sending = ctx.apply_headers(req).json(body).send();
    let Some(sent) = http::unless_cancelled(sending, cancel).await else {
        return Ok(parser.into_round());
    };
    let resp = sent.map_err(|_| ChatError::Network)?;

    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        // The text of a refusal is waited for with the same patience.
        let Some(text) = http::unless_cancelled(resp.text(), cancel).await else {
            return Ok(parser.into_round());
        };
        return Err(error_from_response(status, &text.unwrap_or_default()));
    }

    let mut stream = resp.bytes_stream();
    let mut pending: Vec<u8> = Vec::new();
    while let Some(chunk) = http::next_unless_cancelled(&mut stream, cancel).await {
        let bytes = chunk.map_err(|_| ChatError::Network)?;
        pending.extend_from_slice(&bytes);
        let decoded = take_valid_utf8(&mut pending);
        if decoded.is_empty() {
            continue;
        }
        for item in parser.push(&decoded)? {
            on_item(item);
        }
        if parser.finished {
            break;
        }
    }

    Ok(parser.into_round())
}

/// What one kind of turn adds to the loop every turn runs.
#[derive(Default)]
pub struct TurnExtras<'a> {
    /// The output budget of one round. `None` is the usual one.
    pub max_tokens: Option<u32>,
    /// Asked each time the model has stopped and the loop owes it nothing
    /// more. A text is sent to the model as the next message, for one more
    /// round; `None` ends the turn. The one who asks keeps count.
    pub after_stop: Option<&'a mut (dyn FnMut() -> Option<String> + Send)>,
}

/// Run one agentic turn. `messages` is the conversation so far (`{role, content}`
/// objects, string or block content). `dispatch` executes a tool call; `emit`
/// receives UI events. The key is passed per call and never logged.
#[allow(clippy::too_many_arguments)]
pub async fn run_agent_turn<D, E, X>(
    base_url: &str,
    key: &str,
    ctx: &TurnContext,
    system: &str,
    messages: Vec<Value>,
    tools: &[AgentTool],
    cancel: &AtomicBool,
    file_exists: X,
    dispatch: D,
    emit: E,
) -> Result<(), ChatError>
where
    D: FnMut(&str, &Value) -> ToolDispatchResult,
    E: FnMut(AgentEvent),
    X: Fn(&str) -> bool,
{
    run_agent_turn_with(
        base_url,
        key,
        ctx,
        system,
        messages,
        tools,
        cancel,
        file_exists,
        dispatch,
        emit,
        TurnExtras::default(),
    )
    .await
}

/// [`run_agent_turn`] with what one kind of turn adds to it: a larger output
/// budget, and a look at the result when the model stops.
#[allow(clippy::too_many_arguments)]
pub async fn run_agent_turn_with<D, E, X>(
    base_url: &str,
    key: &str,
    ctx: &TurnContext,
    system: &str,
    mut messages: Vec<Value>,
    tools: &[AgentTool],
    cancel: &AtomicBool,
    file_exists: X,
    mut dispatch: D,
    mut emit: E,
    mut extras: TurnExtras<'_>,
) -> Result<(), ChatError>
where
    D: FnMut(&str, &Value) -> ToolDispatchResult,
    E: FnMut(AgentEvent),
    X: Fn(&str) -> bool,
{
    let client = http::client().map_err(|_| ChatError::Network)?;
    let url = http::join(base_url, "/v1/messages");
    // The turn's own copy: it changes when the workspace does not know the
    // model by its key, and every later round then uses the name it knows.
    let mut named = ctx.clone();
    let ctx = &mut named;
    let tools_json = Value::Array(tools.iter().map(AgentTool::to_declaration).collect());
    let client_names = declared_client_names(tools);
    let turn_user = latest_user_text(&messages);
    let mut file_state = FileTurnState {
        asked_write: client_names.contains("write_file")
            && user_asked_to_write_a_file(&turn_user, &file_exists),
        requested_name: requested_write_filename(&turn_user, &file_exists),
        ..FileTurnState::default()
    };
    let mut reply_text = String::new();

    for _ in 0..MAX_ITERATIONS {
        if cancel.load(Ordering::Relaxed) {
            emit(AgentEvent::Cancelled);
            return Ok(());
        }

        messages = sanitize_replay_messages(&messages, Some(&client_names));
        let mut body = agent_body(ctx, system, &messages, &tools_json);
        if let Some(budget) = extras.max_tokens {
            body["max_tokens"] = json!(budget);
        }

        let round = stream_agent_round(&client, base_url, &url, key, ctx, &body, cancel, |item| {
            emit(item.into());
        })
        .await?;
        if cancel.load(Ordering::Relaxed) {
            emit(AgentEvent::Cancelled);
            return Ok(());
        }
        let content = round.content;
        let stop_reason = round.stop_reason;
        for name in &round.server_tools {
            if name == "web_search" || name == "web_fetch" {
                file_state.used_web = true;
            }
        }
        if !round.server_tools.is_empty() {
            emit(AgentEvent::Signal(StreamSignal::ServerTools(
                round.server_tools.clone(),
            )));
        }

        // A round cut off by the output budget carries incomplete tool calls
        // (empty or half-written arguments). Executing them would write empty
        // or broken files, so the text is kept and the model is asked to go on.
        // The text itself was already emitted as it streamed.
        if stop_reason == "max_tokens" {
            let text_blocks = text_only_blocks(&content);
            for text in &text_blocks {
                if !reply_text.is_empty() {
                    reply_text.push('\n');
                }
                reply_text.push_str(text);
            }
            messages.push(json!({
                "role": "assistant",
                "content": if text_blocks.is_empty() {
                    "(reply cut off)".to_string()
                } else {
                    text_blocks.join("\n")
                }
            }));
            messages.push(json!({ "role": "user", "content": CONTINUE_AFTER_CUTOFF }));
            continue;
        }

        let mut tool_results: Vec<Value> = Vec::new();
        let mut unknown: Vec<String> = Vec::new();
        if let Some(blocks) = content.as_array() {
            for block in blocks {
                match block.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        if let Some(text) = block.get("text").and_then(Value::as_str) {
                            if !text.is_empty() {
                                if !reply_text.is_empty() {
                                    reply_text.push('\n');
                                }
                                reply_text.push_str(text);
                            }
                        }
                    }
                    Some("tool_use") => {
                        if cancel.load(Ordering::Relaxed) {
                            emit(AgentEvent::Cancelled);
                            return Ok(());
                        }
                        let id = block
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let name = block
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let input = block.get("input").cloned().unwrap_or_else(|| json!({}));
                        emit(AgentEvent::ToolStart {
                            name: name.clone(),
                            input: input.clone(),
                        });
                        // Gateway-injected web_fetch / web_search: never run
                        // locally and never answer with generic tool_result.
                        if is_server_tool_name(&name) {
                            if name == "web_search" || name == "web_fetch" {
                                file_state.used_web = true;
                            }
                            emit(AgentEvent::ToolEnd {
                                name: name.clone(),
                                result: server_tool_observed(&name),
                            });
                            continue;
                        }
                        let declared = client_names.contains(&name);
                        let result = dispatch(&name, &input);
                        if declared {
                            tool_results.push(json!({
                                "type": "tool_result",
                                "tool_use_id": id,
                                "content": result.content,
                                "is_error": result.is_error,
                            }));
                        } else if !unknown.contains(&name) {
                            unknown.push(name.clone());
                        }
                        if name == "read_file" {
                            if let Some(path) = input.get("path").and_then(Value::as_str) {
                                note_read_of_requested(&mut file_state, path);
                            }
                        }
                        if name == "write_file" && !result.is_error {
                            file_state.wrote_file = true;
                            if let Some(path) = input.get("path").and_then(Value::as_str) {
                                file_state.wrote_path = Some(path.to_string());
                            }
                            let content =
                                input.get("content").and_then(Value::as_str).unwrap_or("");
                            file_state.https_urls_written =
                                file_state.https_urls_written.max(http_url_count(content));
                        }
                        emit(AgentEvent::ToolEnd { name, result });
                    }
                    Some("server_tool_use") => {
                        let name = block
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("server_tool")
                            .to_string();
                        if name == "web_search" || name == "web_fetch" {
                            file_state.used_web = true;
                        }
                        let input = block.get("input").cloned().unwrap_or_else(|| json!({}));
                        emit(AgentEvent::ToolStart {
                            name: name.clone(),
                            input,
                        });
                        emit(AgentEvent::ToolEnd {
                            name: name.clone(),
                            result: server_tool_observed(&name),
                        });
                    }
                    _ => {}
                }
            }
        }

        // Echo the assistant turn so tool_use ids line up. Server-tool uses
        // are kept only with their matching `web_*_tool_result`; unpaired
        // `web_fetch` / `web_search` uses are dropped. Invented client names
        // are dropped too: they are not in `request.tools`.
        messages.push(json!({
            "role": "assistant",
            "content": echo_declared_blocks(&content, Some(&client_names))
        }));

        let continue_tools =
            stop_reason == "tool_use" && (!tool_results.is_empty() || !unknown.is_empty());
        if !continue_tools {
            // The model gets one chance to write the file itself; storing the
            // chat reply is the last resort, not the first answer.
            file_state.named_source =
                file_state.https_urls_written > 0 || http_url_count(&reply_text) > 0;
            if let Some(nudge) = next_file_nudge(&file_state) {
                match nudge {
                    FileNudge::Finish => file_state.finish_nudge_sent = true,
                    FileNudge::NameSource => file_state.source_nudge_sent = true,
                }
                messages.push(json!({ "role": "user", "content": nudge.text(&file_state) }));
                continue;
            }
            if let Some(more) = extras.after_stop.as_mut().and_then(|check| check()) {
                messages.push(json!({ "role": "user", "content": more }));
                continue;
            }
            persist_requested_file(&mut file_state, &reply_text, &mut dispatch, &mut emit);
            emit(AgentEvent::Done);
            return Ok(());
        }

        push_user_tool_follow_up(&mut messages, tool_results, &unknown, &client_names);
    }

    // Iteration cap reached — ask for an honest summary without tools so the
    // person learns what happened instead of seeing an empty answer.
    let mut body = agent_body(ctx, system, &wrap_up_messages(messages), &json!([]));
    body["max_tokens"] = json!(WRAP_UP_MAX_TOKENS);
    body.as_object_mut().map(|o| o.remove("tools"));
    let round = stream_agent_round(&client, base_url, &url, key, ctx, &body, cancel, |item| {
        emit(item.into());
    })
    .await?;
    for text in text_only_blocks(&round.content) {
        if !reply_text.is_empty() {
            reply_text.push('\n');
        }
        reply_text.push_str(&text);
    }
    persist_requested_file(&mut file_state, &reply_text, &mut dispatch, &mut emit);
    emit(AgentEvent::Done);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stop_ends_a_skill_turn_the_workspace_never_answers() {
        let (base, _over) = http::silent_server();
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
            flag.store(true, Ordering::Relaxed);
        });
        let mut events = Vec::new();

        let ended = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            run_agent_turn(
                &base,
                "not-a-key",
                &TurnContext::model("m"),
                "sys",
                vec![json!({ "role": "user", "content": "hi" })],
                &[],
                &cancel,
                |_: &str| false,
                |_: &str, _: &Value| -> ToolDispatchResult { panic!("nothing runs after Stop") },
                |event| events.push(event),
            ),
        )
        .await;

        assert_eq!(ended, Ok(Ok(())), "Stop must not wait for the answer");
        assert!(matches!(events.as_slice(), [AgentEvent::Cancelled]));
    }

    /// One round of the model as the workspace streams it: these words, then the end.
    fn says(text: &str) -> String {
        format!(
            "event: content_block_start\n\
data: {{\"type\":\"content_block_start\",\"index\":0,\"content_block\":{{\"type\":\"text\",\"text\":\"\"}}}}\n\n\
event: content_block_delta\n\
data: {{\"type\":\"content_block_delta\",\"index\":0,\"delta\":{{\"type\":\"text_delta\",\"text\":\"{text}\"}}}}\n\n\
event: content_block_stop\n\
data: {{\"type\":\"content_block_stop\",\"index\":0}}\n\n\
event: message_delta\n\
data: {{\"type\":\"message_delta\",\"delta\":{{\"stop_reason\":\"end_turn\"}}}}\n\n\
event: message_stop\n\
data: {{\"type\":\"message_stop\"}}\n\n"
        )
    }

    /// One round in which the model asks for the list of files.
    fn lists_files() -> String {
        "event: content_block_start\n\
data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"tool_use\",\"id\":\"call_1\",\"name\":\"list_files\",\"input\":{}}}\n\n\
event: content_block_delta\n\
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{}\"}}\n\n\
event: content_block_stop\n\
data: {\"type\":\"content_block_stop\",\"index\":0}\n\n\
event: message_delta\n\
data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"}}\n\n\
event: message_stop\n\
data: {\"type\":\"message_stop\"}\n\n"
            .to_string()
    }

    #[tokio::test]
    async fn a_skill_turn_keeps_the_name_the_workspace_knows_for_its_later_rounds() {
        let unknown = r#"{"type":"error","error":{"type":"not_found_error","message":"The model `acme:own-model:chat` does not exist or is not available."}}"#;
        let list = r#"{"capabilities":{"CHAT":[{"id":"acme:own-model:chat","providerId":"own-model","service":"acme"}]}}"#;
        let (base, sent) = http::scripted_replies(vec![
            (404, unknown.to_string()),
            (200, list.to_string()),
            (200, lists_files()),
            (200, says("Two files.")),
        ]);
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();
        let tools = [AgentTool::client(
            "list_files",
            "List the files of the project.",
            json!({ "type": "object", "properties": {} }),
        )];

        let ended = run_agent_turn(
            &base,
            "not-a-key",
            &TurnContext::model("acme:own-model:chat"),
            "sys",
            vec![json!({ "role": "user", "content": "What is in the folder?" })],
            &tools,
            &cancel,
            |_: &str| false,
            |_: &str, _: &Value| ToolDispatchResult {
                content: "a.md\nb.md".into(),
                is_error: false,
                summary: "2 files".into(),
                artifact: None,
            },
            |event| events.push(event),
        )
        .await;

        assert_eq!(ended, Ok(()));
        assert!(matches!(events.last(), Some(AgentEvent::Done)));
        // Asked by the key once, then the list. The refusal is not asked for
        // again: the second round goes out under the name the workspace knows.
        let asked: Vec<String> = sent
            .lock()
            .unwrap()
            .iter()
            .map(|body| match serde_json::from_str::<Value>(body) {
                Ok(body) => body["model"].as_str().unwrap_or_default().to_string(),
                Err(_) => "list".to_string(),
            })
            .collect();
        assert_eq!(
            asked,
            ["acme:own-model:chat", "list", "own-model", "own-model"]
        );
    }

    #[tokio::test]
    async fn a_look_at_the_result_can_send_the_model_one_more_round() {
        let (base, sent) = http::scripted_server(vec![says("Built."), says("Fixed.")]);
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();
        let mut looks = 0;
        let mut look = || {
            looks += 1;
            (looks == 1).then(|| "about.html points to a page that is not there.".to_string())
        };

        let ended = run_agent_turn_with(
            &base,
            "not-a-key",
            &TurnContext::model("m"),
            "sys",
            vec![json!({ "role": "user", "content": "a site about chairs" })],
            &[],
            &cancel,
            |_: &str| false,
            |_: &str, _: &Value| -> ToolDispatchResult { panic!("no tool is called") },
            |event| events.push(event),
            TurnExtras {
                max_tokens: Some(12_345),
                after_stop: Some(&mut look),
            },
        )
        .await;

        assert_eq!(ended, Ok(()));
        assert_eq!(
            looks, 2,
            "asked after each stop, until it has nothing to add"
        );
        let bodies: Vec<Value> = sent
            .lock()
            .unwrap()
            .iter()
            .map(|body| serde_json::from_str(body).expect("a JSON body"))
            .collect();
        assert_eq!(bodies.len(), 2);
        assert_eq!(bodies[0]["max_tokens"], 12_345);
        assert_eq!(bodies[1]["max_tokens"], 12_345);
        let second = bodies[1]["messages"].as_array().unwrap();
        assert_eq!(
            second.len(),
            3,
            "the request, the first answer, what to fix"
        );
        assert_eq!(second[1]["role"], "assistant");
        assert_eq!(
            second[2],
            json!({ "role": "user", "content": "about.html points to a page that is not there." })
        );
        let texts: Vec<&str> = events
            .iter()
            .filter_map(|event| match event {
                AgentEvent::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["Built.", "Fixed."]);
        assert!(matches!(events.last(), Some(AgentEvent::Done)));
        let done = events
            .iter()
            .filter(|event| matches!(event, AgentEvent::Done))
            .count();
        assert_eq!(done, 1, "the turn ends once, after the last round");
    }

    #[tokio::test]
    async fn a_turn_without_extras_keeps_the_usual_budget_and_ends_at_the_first_stop() {
        let (base, sent) = http::scripted_server(vec![says("Hello.")]);
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();

        let ended = run_agent_turn(
            &base,
            "not-a-key",
            &TurnContext::model("m"),
            "sys",
            vec![json!({ "role": "user", "content": "hi" })],
            &[],
            &cancel,
            |_: &str| false,
            |_: &str, _: &Value| -> ToolDispatchResult { panic!("no tool is called") },
            |event| events.push(event),
        )
        .await;

        assert_eq!(ended, Ok(()));
        let bodies = sent.lock().unwrap();
        assert_eq!(bodies.len(), 1);
        let body: Value = serde_json::from_str(&bodies[0]).unwrap();
        assert_eq!(body["max_tokens"], MAX_TOKENS);
        assert!(matches!(events.last(), Some(AgentEvent::Done)));
    }

    #[test]
    fn agent_stream_emits_text_and_rebuilds_the_tool_call() {
        let sse = "\
event: content_block_start
data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\" there\"}}

event: content_block_stop
data: {\"type\":\"content_block_stop\",\"index\":0}

event: content_block_start
data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"write_file\",\"input\":{}}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\":\\\"notes.md\\\",\"}}

event: content_block_delta
data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"\\\"content\\\":\\\"Hi\\\"}\"}}

event: content_block_stop
data: {\"type\":\"content_block_stop\",\"index\":1}

event: message_delta
data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\",\"synaplan_server_tools\":[\"web_fetch\"]}}

event: message_stop
data: {\"type\":\"message_stop\"}

";
        let mut parser = AgentSseParser::new();
        let items = parser.push(sse).unwrap();
        assert_eq!(
            items,
            vec![
                RoundItem::Text("Hello".to_string()),
                RoundItem::Text(" there".to_string()),
            ]
        );
        assert!(parser.finished);
        assert_eq!(parser.stop_reason, "tool_use");
        assert_eq!(parser.server_tools, vec!["web_fetch".to_string()]);
        let blocks = parser.content();
        assert_eq!(blocks[0]["text"], "Hello there");
        assert_eq!(blocks[1]["name"], "write_file");
        assert_eq!(blocks[1]["input"]["path"], "notes.md");
        assert_eq!(blocks[1]["input"]["content"], "Hi");
    }

    #[test]
    fn agent_stream_says_when_the_model_thinks_and_what_synaplan_runs() {
        use crate::steps::StepPhase;

        let sse = include_str!("../../../tests/fixtures/messages_stream_steps.sse");
        let mut parser = AgentSseParser::new();
        let items = parser.push(sse).unwrap();
        let activity = |phase: StepPhase, detail: Option<&str>, ok: Option<bool>| {
            RoundItem::Signal(StreamSignal::Activity {
                tool: "web_search".to_string(),
                phase,
                detail: detail.map(str::to_string),
                ok,
            })
        };
        assert_eq!(
            items,
            vec![
                RoundItem::Signal(StreamSignal::ThinkingStart),
                RoundItem::Signal(StreamSignal::ThinkingText("Two searches.".to_string())),
                RoundItem::Signal(StreamSignal::ThinkingEnd),
                activity(StepPhase::Start, Some("eu ai act deadlines"), None),
                activity(StepPhase::End, None, Some(true)),
                activity(StepPhase::Start, Some("eu ai act fines"), None),
                activity(StepPhase::End, None, Some(false)),
                RoundItem::Text("Here ".to_string()),
                RoundItem::Text("it is.".to_string()),
            ]
        );
        // The thinking block is whole: its words and its signature.
        let blocks = parser.content();
        assert_eq!(blocks[0]["type"], "thinking");
        assert_eq!(blocks[0]["thinking"], "Two searches.");
        assert_eq!(blocks[0]["signature"], "c2lnbmF0dXJl");
        assert_eq!(blocks[1]["text"], "Here it is.");
        assert_eq!(parser.server_tools, vec!["web_search".to_string()]);
    }

    #[test]
    fn tool_result_block_shape() {
        // Sanity: the block we send back matches the Anthropic tool_result shape.
        let block = json!({
            "type": "tool_result",
            "tool_use_id": "toolu_1",
            "content": "ok",
            "is_error": false,
        });
        assert_eq!(block["type"], "tool_result");
        assert_eq!(block["tool_use_id"], "toolu_1");
    }

    #[test]
    fn echo_keeps_text_client_tools_and_paired_server_tools() {
        let content = json!([
            {"type": "server_tool_use", "id": "srv1", "name": "web_search", "input": {"query": "x"}},
            {"type": "web_search_tool_result", "tool_use_id": "srv1", "content": []},
            {"type": "text", "text": "Found it."},
            {"type": "tool_use", "id": "t1", "name": "write_file", "input": {"path": "a"}}
        ]);
        let kept = echo_blocks(&content);
        let blocks = kept.as_array().unwrap();
        assert_eq!(blocks.len(), 4);
        assert_eq!(blocks[0]["type"], "server_tool_use");
        assert_eq!(blocks[1]["type"], "web_search_tool_result");
        assert_eq!(blocks[2]["type"], "text");
        assert_eq!(blocks[3]["type"], "tool_use");
        assert_eq!(echo_blocks(&json!([]))[0]["text"], "(no content)");
    }

    #[test]
    fn echo_drops_unpaired_web_fetch_use() {
        let content = json!([
            {"type": "server_tool_use", "id": "srvtoolu_01HUranyxaWc8P1UAGp6UAfb", "name": "web_fetch", "input": {"url": "https://nodejs.org"}},
            {"type": "tool_use", "id": "srvtoolu_unpaired", "name": "web_fetch", "input": {"url": "https://example.com"}},
            {"type": "text", "text": "Writing the file."},
            {"type": "tool_use", "id": "t1", "name": "write_file", "input": {"path": "sources.md"}}
        ]);
        let allowed = HashSet::from(["write_file".to_string()]);
        let kept = echo_declared_blocks(&content, Some(&allowed));
        let blocks = kept.as_array().unwrap();
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0]["type"], "text");
        assert_eq!(blocks[1]["name"], "write_file");
        assert!(unpaired_server_tool_use_ids(&[json!({
            "role": "assistant",
            "content": kept
        })])
        .is_empty());
    }

    #[test]
    fn echo_leaves_every_thinking_block_out() {
        let allowed = HashSet::from(["read_file".to_string()]);
        let content = json!([
            {"type": "thinking", "thinking": "Read it first.", "signature": "c2lnbmF0dXJl"},
            {"type": "redacted_thinking", "data": "b3BhcXVl"},
            {"type": "text", "text": "Reading the file."},
            {"type": "thinking", "thinking": "", "signature": "c2Vjb25k"},
            {"type": "tool_use", "id": "t1", "name": "read_file", "input": {"path": "a.csv"}}
        ]);
        let kept = echo_declared_blocks(&content, Some(&allowed));
        let types: Vec<&str> = kept
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|b| b["type"].as_str())
            .collect();
        assert_eq!(types, vec!["text", "tool_use"]);

        // Thinking alone is no turn to send back: the placeholder stands in.
        let only_thinking = json!([
            {"type": "thinking", "thinking": "Hm.", "signature": "c2lnbmF0dXJl"}
        ]);
        assert_eq!(
            echo_declared_blocks(&only_thinking, Some(&allowed)),
            json!([{ "type": "text", "text": "(no content)" }])
        );

        // The filter runs again over the whole conversation before every
        // round and changes nothing the second time.
        let once = sanitize_replay_messages(
            &[json!({ "role": "assistant", "content": content })],
            Some(&allowed),
        );
        assert_eq!(sanitize_replay_messages(&once, Some(&allowed)), once);
        assert_eq!(once[0]["content"], kept);
    }

    #[test]
    fn echo_drops_invented_tool_names_the_request_did_not_declare() {
        let allowed = HashSet::from(["list_files".to_string(), "read_file".to_string()]);
        let content = json!([
            {"type": "tool_use", "id": "t1", "name": "list_files", "input": {"path": "."}},
            {"type": "tool_use", "id": "t2", "name": "repo_browser.open_file", "input": {"path": "a.csv"}}
        ]);
        let kept = echo_declared_blocks(&content, Some(&allowed));
        let blocks = kept.as_array().unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0]["name"], "list_files");
        let nudge = unknown_tool_nudge(&["repo_browser.open_file".to_string()], &allowed);
        assert!(nudge.contains("repo_browser.open_file"));
        assert!(nudge.contains("list_files"));
        assert!(nudge.contains("read_file"));
    }

    #[test]
    fn text_only_blocks_drop_truncated_tool_calls() {
        let content = json!([
            {"type": "text", "text": "Writing the file now."},
            {"type": "tool_use", "id": "t1", "name": "write_file", "input": {}},
            {"type": "text", "text": ""}
        ]);
        assert_eq!(text_only_blocks(&content), vec!["Writing the file now."]);
        assert!(CONTINUE_AFTER_CUTOFF.contains("none of its tool calls were executed"));
    }

    #[test]
    fn a_server_tool_in_a_mixed_step_is_not_answered_with_tool_result() {
        let r = server_tool_observed("web_search");
        assert!(!r.is_error);
        assert!(r.content.is_empty());
        assert!(r.summary.contains("web_search"));
    }

    #[test]
    fn follow_up_after_unpaired_web_fetch_is_anthropic_safe() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../tests/fixtures/web_fetch_mixed_unpaired.json"
        ))
        .expect("fixture");
        let content = fixture.get("content").cloned().expect("content array");
        let tools = vec![
            AgentTool::client("write_file", "Write", json!({"type": "object"})),
            web_search_tool(),
            web_fetch_tool(),
        ];
        let prior = vec![json!({ "role": "user", "content": "write sources.md" })];
        let messages = follow_up_messages(prior, &content, &tools, |name, input| {
            assert_eq!(name, "write_file");
            assert_eq!(input["path"], "sources.md");
            ToolDispatchResult {
                content: "saved".into(),
                is_error: false,
                summary: "ok".into(),
                artifact: None,
            }
        });
        assert!(
            unpaired_server_tool_use_ids(&messages).is_empty(),
            "unpaired server tools: {:?}",
            unpaired_server_tool_use_ids(&messages)
        );
        let assistant = &messages[1]["content"];
        let types: Vec<&str> = assistant
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|b| b.get("type").and_then(Value::as_str))
            .collect();
        assert!(types.contains(&"text"));
        assert!(types.contains(&"tool_use"));
        assert!(!types.contains(&"server_tool_use"));
        assert!(!types.contains(&"web_fetch_tool_result"));
        let user = &messages[2]["content"];
        let results = user.as_array().unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0]["type"], "tool_result");
        assert_eq!(results[0]["tool_use_id"], "toolu_write_1");
        assert!(results
            .iter()
            .all(|b| b.get("tool_use_id").and_then(Value::as_str)
                != Some("srvtoolu_01HUranyxaWc8P1UAGp6UAfb")));
    }

    #[test]
    fn follow_up_keeps_paired_web_fetch_and_write_file() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../tests/fixtures/web_fetch_mixed_paired.json"
        ))
        .expect("fixture");
        let content = fixture.get("content").cloned().expect("content");
        let tools = vec![
            AgentTool::client("write_file", "Write", json!({"type": "object"})),
            web_search_tool(),
            web_fetch_tool(),
        ];
        let messages = follow_up_messages(
            vec![json!({ "role": "user", "content": "research" })],
            &content,
            &tools,
            |name, _| {
                assert_eq!(name, "write_file");
                ToolDispatchResult {
                    content: "saved".into(),
                    is_error: false,
                    summary: "ok".into(),
                    artifact: None,
                }
            },
        );
        assert!(unpaired_server_tool_use_ids(&messages).is_empty());
        let assistant = messages[1]["content"].as_array().unwrap();
        assert!(assistant.iter().any(|b| {
            b.get("type").and_then(Value::as_str) == Some("server_tool_use")
                && b.get("id").and_then(Value::as_str) == Some("srvtoolu_01HUranyxaWc8P1UAGp6UAfb")
        }));
        assert!(assistant.iter().any(|b| {
            b.get("type").and_then(Value::as_str) == Some("web_fetch_tool_result")
                && b.get("tool_use_id").and_then(Value::as_str)
                    == Some("srvtoolu_01HUranyxaWc8P1UAGp6UAfb")
        }));
        assert!(assistant
            .iter()
            .any(|b| b.get("name").and_then(Value::as_str) == Some("write_file")));
        let user = messages[2]["content"].as_array().unwrap();
        assert_eq!(user.len(), 1);
        assert_eq!(user[0]["type"], "tool_result");
        assert_eq!(user[0]["tool_use_id"], "toolu_write_1");
    }

    #[test]
    fn first_user_text_skips_later_tool_results() {
        let msgs = vec![
            json!({ "role": "user", "content": "write sources.md with three URLs" }),
            json!({ "role": "assistant", "content": "ok" }),
            json!({ "role": "user", "content": [{"type": "tool_result", "content": "hit"}] }),
        ];
        assert_eq!(first_user_text(&msgs), "write sources.md with three URLs");
        assert_eq!(latest_user_text(&msgs), "write sources.md with three URLs");
    }

    #[test]
    fn latest_user_text_uses_the_current_turn() {
        let msgs = vec![
            json!({ "role": "user", "content": "hello" }),
            json!({ "role": "assistant", "content": "hi" }),
            json!({ "role": "user", "content": "write sources.md with three URLs" }),
        ];
        assert_eq!(first_user_text(&msgs), "hello");
        assert_eq!(latest_user_text(&msgs), "write sources.md with three URLs");
        let missing = |_: &str| false;
        assert!(user_asked_to_write_a_file(
            &latest_user_text(&msgs),
            missing
        ));
        assert_eq!(
            requested_write_filename(&latest_user_text(&msgs), missing).as_deref(),
            Some("sources.md")
        );
    }

    #[test]
    fn user_write_intent_table() {
        let missing = |_: &str| false;
        let notes_exist = |name: &str| name.eq_ignore_ascii_case("notes.md");
        assert!(user_asked_to_write_a_file(
            "Search the web and write a file sources.md into the out-box",
            missing
        ));
        assert!(user_asked_to_write_a_file(
            "Create a file named hello.md in the out-box",
            missing
        ));
        assert!(user_asked_to_write_a_file(
            "Schreib die Quellen in quellen.md",
            missing
        ));
        assert_eq!(
            requested_write_filename(
                "Search the web and write a file sources.md into the out-box",
                missing
            )
            .as_deref(),
            Some("sources.md")
        );
        assert_eq!(
            requested_write_filename("Read notes.md and write summary.txt", missing).as_deref(),
            Some("summary.txt")
        );
        assert_eq!(
            requested_write_filename("Read notes.md and write summary.txt", notes_exist).as_deref(),
            Some("summary.txt")
        );
        assert!(!user_asked_to_write_a_file(
            "Read notes.md and summarise it",
            notes_exist
        ));
        assert!(user_asked_to_write_a_file(
            "Read notes.md and summarise it",
            missing
        ));
        assert!(!user_asked_to_write_a_file(
            "What is the current LTS version of Node.js?",
            missing
        ));
        assert!(!user_asked_to_write_a_file(
            "Lies vertrag.pdf und nenne die Frist",
            missing
        ));
        assert_eq!(
            requested_write_filename("Fasse vertrag.docx in zusammenfassung.md zusammen", missing)
                .as_deref(),
            Some("zusammenfassung.md")
        );
        assert!(!user_asked_to_write_a_file(
            "What does https://example.com/readme.md say?",
            missing
        ));
        assert_eq!(
            requested_write_filename(
                "Durchsuche das Web nach der aktuellen LTS-Version von Node.js und schreib die Quellen in quellen.md. Die Datei nennt die Version und die https://-Links der Seiten, einen pro Zeile.",
                missing
            )
            .as_deref(),
            Some("quellen.md")
        );
        assert_eq!(http_url_count("see https://a.example https://b.example"), 2);
        assert_eq!(http_url_count("I could not provide an HTTP URL."), 0);
        assert_eq!(
            http_url_count("http://insecure.example https://safe.example"),
            1
        );
        assert_eq!(
            https_url_line_count("https://a.example https://b.example https://c.example"),
            1
        );
        assert_eq!(
            https_url_line_count("https://a.example\nhttps://b.example\nhttps://c.example\n"),
            3
        );
        assert_eq!(
            extract_http_urls(
                "I looked this up. Sources: https://en.wikipedia.org/wiki/Node.js, https://nodejs.org, and [docs](https://github.com/nodejs/node)."
            ),
            vec![
                "https://en.wikipedia.org/wiki/Node.js".to_string(),
                "https://nodejs.org".to_string(),
                "https://github.com/nodejs/node".to_string(),
            ]
        );
        assert!(extract_http_urls("see http://insecure.example/only").is_empty());
    }

    #[test]
    fn persist_writes_sources_from_chat_when_the_model_never_called_write_file() {
        let mut state = FileTurnState {
            asked_write: true,
            requested_name: Some("sources.md".to_string()),
            ..FileTurnState::default()
        };
        let reply = "Node.js LTS is 22. Sources: https://a.example/x https://b.example/y https://c.example/z";
        let writes = std::cell::RefCell::new(Vec::<(String, String)>::new());
        let events = std::cell::Cell::new(0usize);
        let mut dispatch = |name: &str, input: &Value| {
            assert_eq!(name, "write_file");
            writes.borrow_mut().push((
                input["path"].as_str().unwrap().to_string(),
                input["content"].as_str().unwrap().to_string(),
            ));
            ToolDispatchResult {
                content: "Saved sources.md".to_string(),
                is_error: false,
                summary: "ok".to_string(),
                artifact: None,
            }
        };
        let mut emit = |_e: AgentEvent| {
            events.set(events.get() + 1);
        };
        assert!(persist_requested_file(
            &mut state,
            reply,
            &mut dispatch,
            &mut emit
        ));
        assert_eq!(writes.borrow()[0].0, "sources.md");
        assert!(writes.borrow()[0].1.contains("Node.js LTS is 22. Sources:"));
        assert!(writes.borrow()[0].1.contains("https://a.example/x"));
        assert_eq!(
            http_url_count(&writes.borrow()[0].1),
            3,
            "fallback keeps the links the model named and invents none"
        );
        assert_eq!(state.https_urls_written, 3);
        assert!(wrote_requested_file(&state));
        assert_eq!(events.get(), 2);
        assert!(!persist_requested_file(
            &mut state,
            reply,
            &mut dispatch,
            &mut emit
        ));
    }

    #[test]
    fn persist_keeps_a_single_url_and_does_not_invent_more() {
        let mut state = FileTurnState {
            asked_write: true,
            requested_name: Some("sources.md".to_string()),
            ..FileTurnState::default()
        };
        let writes = std::cell::RefCell::new(Vec::<String>::new());
        let mut dispatch = |_name: &str, input: &Value| {
            writes
                .borrow_mut()
                .push(input["content"].as_str().unwrap().to_string());
            ToolDispatchResult {
                content: "saved".into(),
                is_error: false,
                summary: "ok".into(),
                artifact: None,
            }
        };
        let mut emit = |_e: AgentEvent| {};
        assert!(persist_requested_file(
            &mut state,
            "I looked this up. Sources: https://en.wikipedia.org/wiki/Node.js",
            &mut dispatch,
            &mut emit
        ));
        assert_eq!(http_url_count(&writes.borrow()[0]), 1);
    }

    #[test]
    fn file_nudge_writes_once_then_asks_for_a_source_once() {
        let mut state = FileTurnState {
            asked_write: true,
            used_web: true,
            ..FileTurnState::default()
        };
        state.requested_name = Some("quellen.md".to_string());
        assert_eq!(next_file_nudge(&state), Some(FileNudge::Finish));
        assert!(FileNudge::Finish.text(&state).contains("quellen.md"));
        state.finish_nudge_sent = true;
        state.wrote_file = true;
        state.wrote_path = Some("out/quellen.md".to_string());
        assert_eq!(next_file_nudge(&state), Some(FileNudge::NameSource));
        assert_eq!(
            FileNudge::NameSource.text(&state),
            NAME_SOURCE_INSTRUCTION.to_string()
        );
        state.source_nudge_sent = true;
        assert_eq!(next_file_nudge(&state), None);
        state.source_nudge_sent = false;
        state.named_source = true;
        assert_eq!(next_file_nudge(&state), None);
    }

    #[test]
    fn reading_the_named_file_turns_it_into_an_input() {
        let mut state = FileTurnState {
            asked_write: true,
            requested_name: Some("notes.md".to_string()),
            ..FileTurnState::default()
        };
        note_read_of_requested(&mut state, "/home/u/Synaplan/other.md");
        assert!(state.asked_write);
        note_read_of_requested(&mut state, "/home/u/Synaplan/sub/Notes.md");
        assert!(!state.asked_write);
        assert_eq!(next_file_nudge(&state), None);
    }

    #[test]
    fn no_nudge_when_the_user_did_not_ask_for_a_file() {
        let state = FileTurnState {
            asked_write: false,
            used_web: false,
            ..FileTurnState::default()
        };
        assert_eq!(next_file_nudge(&state), None);
    }

    #[test]
    fn wrap_up_appends_the_instruction_as_the_last_user_message() {
        let msgs = vec![json!({ "role": "user", "content": "merge the files" })];
        let out = wrap_up_messages(msgs);
        assert_eq!(out.len(), 2);
        assert_eq!(out[1]["role"], "user");
        assert!(out[1]["content"]
            .as_str()
            .unwrap()
            .contains("cannot call any more tools"));
    }

    #[test]
    fn server_tool_declares_type_and_name_only() {
        let decl = web_search_tool().to_declaration();
        assert_eq!(decl["type"], "web_search_20250305");
        assert_eq!(decl["name"], "web_search");
        assert!(decl.get("input_schema").is_none());

        let fetch = web_fetch_tool().to_declaration();
        assert_eq!(fetch["type"], "web_fetch_20250910");
        assert_eq!(fetch["name"], "web_fetch");
        assert!(fetch.get("input_schema").is_none());

        let web = web_server_tools();
        assert_eq!(web.len(), 2);
        assert_eq!(web[0].name, "web_search");
        assert_eq!(web[1].name, "web_fetch");

        let client = AgentTool::client("read_file", "Read", json!({"type": "object"}));
        let decl = client.to_declaration();
        assert!(decl.get("type").is_none());
        assert_eq!(decl["input_schema"]["type"], "object");
    }

    #[test]
    fn agent_body_carries_the_project_model() {
        let msgs = vec![json!({ "role": "user", "content": "hi" })];
        let tools = json!([]);
        let body = agent_body(&TurnContext::model("llama3.2"), "sys", &msgs, &tools);
        assert_eq!(body["model"], "llama3.2");
        assert_eq!(body["system"], "sys");
        assert_eq!(body["max_tokens"], MAX_TOKENS);
        assert_eq!(body["stream"], true);
        assert!(body.get("output_config").is_none());
        // Server-owned jobs (poll loop) still send no model.
        let body = agent_body(&TurnContext::default(), "sys", &msgs, &tools);
        assert!(body.get("model").is_none());
        // Every round of a skill turn carries the thinking level of the project.
        let thinking = TurnContext {
            effort: Some("low".into()),
            ..TurnContext::model("claude-test")
        };
        let body = agent_body(&thinking, "sys", &msgs, &tools);
        assert_eq!(body["output_config"], json!({ "effort": "low" }));
    }
}
