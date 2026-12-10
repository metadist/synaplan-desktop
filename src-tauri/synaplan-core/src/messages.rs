//! Streaming chat against the Anthropic-compatible Messages gateway
//! (`POST /v1/messages`, `stream: true`) and model discovery (`GET /v1/models`).
//! The account default model is used unless the caller picks one — never a
//! hardcoded `claude-*` id.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::catalog;
use crate::http;
use crate::projects::is_catalog_key;
use crate::sse::{ChatEvent, SseParser};

/// A single chat message in the conversation sent to the gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ChatError {
    #[error("This computer was disconnected. Pair again.")]
    Unauthorized,
    #[error("Desktop access is turned off.")]
    FeatureDisabled,
    #[error("The AI gateway is turned off on this Synaplan instance.")]
    GatewayDisabled,
    #[error("Choose a model to chat with, then try again.")]
    ModelUnavailable,
    #[error("This model rejected the request. Try another model.")]
    ModelRejected,
    #[error("I looked this up but nothing came back. Try again, or ask in a different way.")]
    SearchEmpty,
    #[error("Could not reach Synaplan. Check your connection.")]
    Network,
    #[error("{0}")]
    Server(String),
}

impl ChatError {
    pub fn code(&self) -> &'static str {
        match self {
            ChatError::Unauthorized => "unauthorized",
            ChatError::FeatureDisabled => "feature_disabled",
            ChatError::GatewayDisabled => "gateway_disabled",
            ChatError::ModelUnavailable => "model_unavailable",
            ChatError::ModelRejected => "model_rejected",
            ChatError::SearchEmpty => "search_empty",
            ChatError::Network => "unreachable",
            ChatError::Server(_) => "server",
        }
    }
}

/// Header that pins a published Assistant (the recipe) for one call.
pub const HEADER_AGENT_ID: &str = "x-synaplan-agent-id";
/// Header that selects the knowledge folder (`DESKTOP:{projectId}`) for one call.
pub const HEADER_RAG_GROUP_KEY: &str = "x-synaplan-rag-group-key";
/// Header that keeps the account's Synaplan memories out of one call.
pub const HEADER_MEMORIES: &str = "x-synaplan-memories";
/// The only value this app sends for [`HEADER_MEMORIES`].
pub const MEMORIES_OFF: &str = "off";
/// Header that keeps out of one call what the workspace would add by itself:
/// passages it finds in the account's files, and its memories.
pub const HEADER_CONTEXT: &str = "x-synaplan-context";
/// The only value this app sends for [`HEADER_CONTEXT`].
pub const CONTEXT_OFF: &str = "off";
/// Header that asks the gateway to say what it does while a turn runs: a
/// `synaplan_activity` event before and after every call it makes itself.
pub const HEADER_ACTIVITY: &str = "x-synaplan-activity";
/// The only value this app sends for [`HEADER_ACTIVITY`].
pub const ACTIVITY_ON: &str = "on";

/// What every `/v1/messages` call carries for the project it runs in (C15).
///
/// The project's chat model always goes in the body — the server must never
/// substitute the account default or an Assistant's recipe model. The
/// Assistant pin and the knowledge folder ride in headers.
///
/// Every call also says that it wants no memories. This app works on the
/// files and notes of a project on this computer; what the account remembered
/// from other chats does not belong in those answers. A workspace whose
/// operator turned memories on for the gateway honours the header, and an
/// older one ignores it.
///
/// Every call also asks to be told what the gateway does. A workspace that
/// knows the header sends an event around each search or page it reads; an
/// older one ignores the header and the turn shows fewer steps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnContext {
    /// The model as the request names it: its catalog key as the project
    /// holds it, which names the provider too, or the bare id of a pick from
    /// before the catalog (`None` only for computer-level jobs the server
    /// owns).
    pub model: Option<String>,
    pub agent_id: Option<i64>,
    pub rag_group_key: Option<String>,
    /// The thinking level of the turn (`low`, `high`, …). Set only when the
    /// workspace lists that level for the model; `None` lets the provider decide.
    pub effort: Option<String>,
    /// The model is asked for by `model` and under no other name. For a turn
    /// that was promised to one provider: a workspace may hold another model
    /// under the provider's id alone, by an alias its operator set.
    pub exact_model: bool,
    /// The workspace adds nothing of its own to the call. A workspace whose
    /// operator turned context on searches the account's files for every
    /// call that names no knowledge folder, and adds the passages it finds.
    /// For a call that is said to carry nothing of the person's work.
    pub context_off: bool,
}

impl TurnContext {
    /// A context that only sets the model.
    pub fn model(model: impl Into<String>) -> Self {
        Self {
            model: Some(model.into()),
            ..Self::default()
        }
    }

    /// The same turn with its model under another name.
    pub fn renamed(&self, model: String) -> Self {
        Self {
            model: Some(model),
            ..self.clone()
        }
    }

    /// Put the model, and the thinking level when one is set, into a request
    /// body. Neither key is written when its value is `None`.
    pub fn apply_body(&self, body: &mut serde_json::Value) {
        if let Some(m) = &self.model {
            body["model"] = serde_json::Value::String(m.clone());
        }
        if let Some(level) = self.effort.as_deref().filter(|level| !level.is_empty()) {
            body["output_config"] = serde_json::json!({ "effort": level });
        }
    }

    /// The extra headers this context adds to a request.
    pub fn headers(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![
            (HEADER_MEMORIES, MEMORIES_OFF.to_string()),
            (HEADER_ACTIVITY, ACTIVITY_ON.to_string()),
        ];
        if let Some(id) = self.agent_id {
            out.push((HEADER_AGENT_ID, id.to_string()));
        }
        if let Some(key) = self.rag_group_key.as_deref().filter(|k| !k.is_empty()) {
            out.push((HEADER_RAG_GROUP_KEY, key.to_string()));
        }
        if self.context_off {
            out.push((HEADER_CONTEXT, CONTEXT_OFF.to_string()));
        }
        out
    }

    /// Apply [`Self::headers`] to a request builder.
    pub fn apply_headers(&self, mut req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        for (name, value) in self.headers() {
            req = req.header(name, value);
        }
        req
    }
}

/// Plain-chat output budget. The catalog's `max_output` wins, capped at 16,384.
/// 8,192 when the catalog does not say.
pub const PLAIN_CHAT_MAX_CAP: u32 = 16_384;
pub const PLAIN_CHAT_MAX_UNKNOWN: u32 = 8_192;

pub fn plain_chat_max_tokens(max_output: Option<u32>) -> u32 {
    match max_output {
        Some(n) if n > 0 => n.min(PLAIN_CHAT_MAX_CAP),
        _ => PLAIN_CHAT_MAX_UNKNOWN,
    }
}

/// The JSON body of a streaming chat turn. Pure so a test can inspect it.
/// `tools` carries server-tool declarations only (e.g. web search) — a plain
/// chat has no client tools, so the gateway answers them itself and the
/// stream stays text-only.
pub fn chat_body(
    ctx: &TurnContext,
    messages: &[ChatMessage],
    max_tokens: u32,
    tools: Option<&[serde_json::Value]>,
) -> serde_json::Value {
    let mut body = serde_json::json!({
        "max_tokens": max_tokens,
        "stream": true,
        "messages": messages,
    });
    if let Some(tools) = tools.filter(|t| !t.is_empty()) {
        body["tools"] = serde_json::Value::Array(tools.to_vec());
    }
    ctx.apply_body(&mut body);
    body
}

/// Stream one assistant turn. `on_event` is called for every text token and once
/// with [`ChatEvent::Done`] (or [`ChatEvent::Error`]). The API key is passed
/// per-call and is never logged.
#[allow(clippy::too_many_arguments)]
pub async fn stream_chat<F>(
    base_url: &str,
    key: &str,
    ctx: &TurnContext,
    messages: &[ChatMessage],
    max_tokens: u32,
    tools: Option<&[serde_json::Value]>,
    cancel: &AtomicBool,
    mut on_event: F,
) -> Result<(), ChatError>
where
    F: FnMut(ChatEvent),
{
    let body = chat_body(ctx, messages, max_tokens, tools);
    let used_web = tools.is_some_and(|t| !t.is_empty());
    stream_body(base_url, key, ctx, &body, used_web, cancel, &mut on_event).await
}

/// One question to a model with a system text, and its whole answer as text.
/// For a short exchange that is no chat turn: nothing of it is shown while it
/// arrives, and it carries no tools. The headers are those of `ctx`, so a
/// context without an Assistant and without a knowledge folder sends neither.
pub async fn complete_text(
    base_url: &str,
    key: &str,
    ctx: &TurnContext,
    system: &str,
    messages: &[ChatMessage],
    max_tokens: u32,
    cancel: &AtomicBool,
) -> Result<String, ChatError> {
    let body = system_body(ctx, system, messages, max_tokens);
    let mut text = String::new();
    let mut collect = |event: ChatEvent| {
        if let ChatEvent::Token(piece) = event {
            text.push_str(&piece);
        }
    };
    stream_body(base_url, key, ctx, &body, false, cancel, &mut collect).await?;
    Ok(text)
}

/// The JSON body of [`complete_text`]. Pure so a test can inspect it.
pub fn system_body(
    ctx: &TurnContext,
    system: &str,
    messages: &[ChatMessage],
    max_tokens: u32,
) -> serde_json::Value {
    let mut body = chat_body(ctx, messages, max_tokens, None);
    body["system"] = serde_json::Value::String(system.to_string());
    body
}

/// The turn to send once more after the workspace answered that it does not
/// know the model by its key: the same turn, the model by the provider's id.
///
/// A workspace looks a key up first. Its list also holds models an admin
/// added, which that lookup does not cover; those it knows by the id alone.
/// The id does not say whose model answers, so it is asked for only when the
/// workspace's list holds the key and shows the id for one provider
/// ([`catalog::ModelCatalog::bare_id_of`]). `None` leaves the refusal as the
/// answer: a model that is gone, a name that is no key, a list that did not
/// come, Stop, or a turn that was promised to one provider
/// ([`TurnContext::exact_model`]).
pub(crate) async fn under_bare_id(
    base_url: &str,
    key: &str,
    ctx: &TurnContext,
    cancel: &AtomicBool,
) -> Option<TurnContext> {
    if ctx.exact_model {
        return None;
    }
    let asked = ctx.model.as_deref().filter(|name| is_catalog_key(name))?;
    let list = catalog::fetch_catalog_unless_cancelled(base_url, key, cancel)
        .await?
        .ok()?;
    Some(ctx.renamed(list.bare_id_of(asked)?))
}

/// Send `body` to `/v1/messages` and read the stream to its end. A workspace
/// that does not know the model by its key says so before it sends anything:
/// it is asked once more by the provider's id, when that id names the same
/// model ([`under_bare_id`]).
async fn stream_body<F>(
    base_url: &str,
    key: &str,
    ctx: &TurnContext,
    body: &serde_json::Value,
    used_web: bool,
    cancel: &AtomicBool,
    on_event: &mut F,
) -> Result<(), ChatError>
where
    F: FnMut(ChatEvent),
{
    match stream_once(base_url, key, ctx, body, used_web, cancel, on_event).await {
        Err(ChatError::ModelUnavailable) => {
            let Some(again) = under_bare_id(base_url, key, ctx, cancel).await else {
                if cancel.load(Ordering::Relaxed) {
                    on_event(ChatEvent::Done);
                    return Ok(());
                }
                return Err(ChatError::ModelUnavailable);
            };
            let mut body = body.clone();
            again.apply_body(&mut body);
            stream_once(base_url, key, &again, &body, used_web, cancel, on_event).await
        }
        other => other,
    }
}

/// One request to `/v1/messages`, read to its end.
async fn stream_once<F>(
    base_url: &str,
    key: &str,
    ctx: &TurnContext,
    body: &serde_json::Value,
    used_web: bool,
    cancel: &AtomicBool,
    on_event: &mut F,
) -> Result<(), ChatError>
where
    F: FnMut(ChatEvent),
{
    let client = http::client().map_err(|_| ChatError::Network)?;
    let url = http::join(base_url, "/v1/messages");

    let req = client
        .post(url)
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .header("accept", "text/event-stream");
    // Stop does not wait for a workspace that is slow to answer, or that
    // never does: the turn ends as it does when Stop comes mid-stream.
    let sending = ctx.apply_headers(req).json(body).send();
    let Some(sent) = http::unless_cancelled(sending, cancel).await else {
        on_event(ChatEvent::Done);
        return Ok(());
    };
    let resp = sent.map_err(|_| ChatError::Network)?;

    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        // The text of a refusal is waited for with the same patience.
        let Some(text) = http::unless_cancelled(resp.text(), cancel).await else {
            on_event(ChatEvent::Done);
            return Ok(());
        };
        return Err(error_from_response(status, &text.unwrap_or_default()));
    }

    let mut saw_text = false;
    let mut parser = SseParser::new();
    let mut stream = resp.bytes_stream();
    // Buffer bytes so a multi-byte UTF-8 sequence split across chunks decodes
    // correctly (a naive from_utf8_lossy per chunk would corrupt it).
    let mut pending: Vec<u8> = Vec::new();

    // Stop ends the read at once, also while nothing arrives: the turn ends
    // cleanly and keeps what streamed so far.
    while let Some(chunk) = http::next_unless_cancelled(&mut stream, cancel).await {
        let bytes = chunk.map_err(|_| ChatError::Network)?;
        pending.extend_from_slice(&bytes);
        let decoded = take_valid_utf8(&mut pending);
        if decoded.is_empty() {
            continue;
        }
        for event in parser.push(&decoded) {
            match event {
                ChatEvent::Error(msg) => return Err(classify_provider_message(&msg)),
                ChatEvent::Done => {
                    if used_web && !saw_text {
                        return Err(ChatError::SearchEmpty);
                    }
                    on_event(ChatEvent::Done);
                    return Ok(());
                }
                ChatEvent::Truncated => on_event(ChatEvent::Truncated),
                ChatEvent::Signal(signal) => on_event(ChatEvent::Signal(signal)),
                ChatEvent::Token(text) => {
                    if !text.is_empty() {
                        saw_text = true;
                    }
                    on_event(ChatEvent::Token(text));
                }
            }
        }
    }

    if used_web && !saw_text && !cancel.load(Ordering::Relaxed) {
        return Err(ChatError::SearchEmpty);
    }
    // Stream ended (or was cancelled) without an explicit stop — treat as done.
    on_event(ChatEvent::Done);
    Ok(())
}

/// Drain the longest valid UTF-8 prefix from `buf`, leaving any trailing partial
/// multi-byte sequence behind for the next chunk.
pub(crate) fn take_valid_utf8(buf: &mut Vec<u8>) -> String {
    match std::str::from_utf8(buf) {
        Ok(s) => {
            let out = s.to_string();
            buf.clear();
            out
        }
        Err(e) => {
            let valid = e.valid_up_to();
            let out = String::from_utf8_lossy(&buf[..valid]).to_string();
            buf.drain(..valid);
            out
        }
    }
}

/// A model advertised by `/v1/models`, with its provider (`owned_by`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub provider: String,
}

#[derive(Debug, Deserialize)]
struct ModelsResponse {
    #[serde(default)]
    data: Vec<ModelEntry>,
}

#[derive(Debug, Deserialize)]
struct ModelEntry {
    id: String,
    #[serde(default, rename = "owned_by")]
    owned_by: String,
}

/// List available models (id + provider) for the picker. Capability filtering
/// happens client-side because `/v1/models` carries no capability field.
pub async fn list_models(base_url: &str, key: &str) -> Result<Vec<ModelInfo>, ChatError> {
    let client = http::client().map_err(|_| ChatError::Network)?;
    let url = http::join(base_url, "/v1/models");
    let resp = client
        .get(url)
        .header("x-api-key", key)
        .send()
        .await
        .map_err(|_| ChatError::Network)?;

    match resp.status().as_u16() {
        200 => {
            let parsed: ModelsResponse = resp
                .json()
                .await
                .map_err(|e| ChatError::Server(e.to_string()))?;
            Ok(parsed
                .data
                .into_iter()
                .map(|m| ModelInfo {
                    id: m.id,
                    provider: if m.owned_by.is_empty() {
                        "unknown".to_string()
                    } else {
                        m.owned_by
                    },
                })
                .collect())
        }
        401 | 403 => Err(ChatError::Unauthorized),
        404 => Err(ChatError::FeatureDisabled),
        other => Err(ChatError::Server(format!("status {other}"))),
    }
}

/// Extract the human-readable message from a gateway/provider JSON error body
/// (`{"error":{"message":"…"}}`), if present.
fn extract_error_message(body: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .map(str::to_string)
        })
}

fn is_gateway_disabled(message: &str) -> bool {
    let lower = message.to_lowercase();
    lower.contains("gateway") && lower.contains("disab")
}

fn is_model_rejected(message: &str) -> bool {
    let lower = message.to_lowercase();
    (lower.contains("max_tokens") && lower.contains("max_completion_tokens"))
        || lower.contains("thought_signature")
        || lower.contains("thoughtsignature")
        || lower.contains("function tools")
        || lower.contains("reasoning_effort")
        || lower.contains("tools should have a name")
        || lower.contains("harmony")
        || lower.contains("subscription tier")
        || lower.contains("not available in your subscription")
        || lower.contains("not included in your plan")
}

fn classify_provider_message(message: &str) -> ChatError {
    if is_model_rejected(message) {
        ChatError::ModelRejected
    } else {
        ChatError::Server(message.to_string())
    }
}

/// Map a non-2xx response to a [`ChatError`]. Only a genuine `401` is treated as
/// an auth failure of the desktop key; a `403` (e.g. the Messages gateway being
/// disabled, or a scope issue) is NOT — mapping it to `Unauthorized` would wrongly
/// wipe a perfectly valid stored key.
pub(crate) fn error_from_response(status: u16, body: &str) -> ChatError {
    match status {
        401 => ChatError::Unauthorized,
        404 => {
            // On /v1/messages a 404 means the requested model is not resolvable
            // (e.g. none was chosen). It is NOT the desktop feature being off.
            let msg = extract_error_message(body).unwrap_or_default();
            if msg.to_lowercase().contains("model") {
                ChatError::ModelUnavailable
            } else {
                ChatError::FeatureDisabled
            }
        }
        _ => {
            let msg = extract_error_message(body)
                .unwrap_or_else(|| format!("The server returned status {status}."));
            if is_gateway_disabled(&msg) {
                ChatError::GatewayDisabled
            } else {
                classify_provider_message(&msg)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stop_ends_a_turn_the_workspace_never_answers() {
        let (base, _over) = http::silent_server();
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
            flag.store(true, Ordering::Relaxed);
        });
        let msgs = vec![ChatMessage {
            role: "user".into(),
            content: "hi".into(),
        }];
        let mut events = Vec::new();

        let ended = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            stream_chat(
                &base,
                "not-a-key",
                &TurnContext::model("m"),
                &msgs,
                64,
                None,
                &cancel,
                |event| events.push(event),
            ),
        )
        .await;

        assert_eq!(ended, Ok(Ok(())), "Stop must not wait for the answer");
        assert_eq!(events, vec![ChatEvent::Done]);
    }

    #[test]
    fn gateway_disabled_403_is_not_unauthorized() {
        let body = r#"{"type":"error","error":{"type":"permission_error","message":"Messages gateway is disabled on this Synaplan instance."}}"#;
        assert_eq!(error_from_response(403, body), ChatError::GatewayDisabled);
    }

    #[test]
    fn only_401_is_unauthorized() {
        assert_eq!(error_from_response(401, ""), ChatError::Unauthorized);
        // A 403 that is not a gateway message is a server error, never a wipe.
        assert!(matches!(
            error_from_response(403, r#"{"error":{"message":"forbidden"}}"#),
            ChatError::Server(_)
        ));
    }

    /// What the workspace answers when it does not know a model by this name.
    const UNKNOWN_MODEL: &str = r#"{"type":"error","error":{"type":"not_found_error","message":"The model `acme:own-model:chat` does not exist or is not available."}}"#;

    /// A workspace list: `acme` offers `Own:Model`, and two providers offer `shared`.
    const LIST: &str = r#"{"capabilities":{"CHAT":[
        {"id":"acme:own-model:chat","providerId":"Own:Model","service":"acme"},
        {"id":"near:shared:chat","providerId":"shared","service":"near"},
        {"id":"far:shared:chat","providerId":"shared","service":"far"}
    ]}}"#;

    /// One answer of the model as the workspace streams it.
    fn says(text: &str) -> String {
        format!(
            "event: content_block_delta\n\
data: {{\"type\":\"content_block_delta\",\"index\":0,\"delta\":{{\"type\":\"text_delta\",\"text\":\"{text}\"}}}}\n\n\
event: message_stop\n\
data: {{\"type\":\"message_stop\"}}\n\n"
        )
    }

    /// What the workspace was sent, in order: the model of a turn, or `list`
    /// for the lookup of its models, which has no body.
    fn asked_for(sent: &std::sync::Mutex<Vec<String>>) -> Vec<String> {
        sent.lock()
            .unwrap()
            .iter()
            .map(
                |body| match serde_json::from_str::<serde_json::Value>(body) {
                    Ok(body) => body["model"].as_str().unwrap_or_default().to_string(),
                    Err(_) => "list".to_string(),
                },
            )
            .collect()
    }

    async fn ask(base: &str, ctx: &TurnContext) -> Result<String, ChatError> {
        let hi = [ChatMessage {
            role: "user".into(),
            content: "hi".into(),
        }];
        let cancel = AtomicBool::new(false);
        complete_text(base, "not-a-key", ctx, "sys", &hi, 64, &cancel).await
    }

    #[tokio::test]
    async fn a_model_the_workspace_knows_by_its_key_is_asked_for_by_nothing_else() {
        let (base, sent) = http::scripted_replies(vec![(200, says("ok"))]);

        let answer = ask(&base, &TurnContext::model("near:shared:chat")).await;

        assert_eq!(answer.as_deref(), Ok("ok"));
        assert_eq!(asked_for(&sent), ["near:shared:chat"]);
    }

    #[tokio::test]
    async fn a_key_the_workspace_does_not_look_up_is_asked_for_by_the_id_one_provider_lists() {
        let (base, sent) = http::scripted_replies(vec![
            (404, UNKNOWN_MODEL.into()),
            (200, LIST.into()),
            (200, says("ok")),
        ]);
        let ctx = TurnContext {
            effort: Some("high".into()),
            ..TurnContext::model("acme:own-model:chat")
        };

        assert_eq!(ask(&base, &ctx).await.as_deref(), Ok("ok"));
        // The id as the provider spells it, which the middle of the key is not.
        assert_eq!(
            asked_for(&sent),
            ["acme:own-model:chat", "list", "Own:Model"]
        );
        // The second request is the same turn: only the name of the model differs.
        let bodies = sent.lock().unwrap();
        let mut first: serde_json::Value = serde_json::from_str(&bodies[0]).unwrap();
        let second: serde_json::Value = serde_json::from_str(&bodies[2]).unwrap();
        first["model"] = second["model"].clone();
        assert_eq!(first, second);
        assert_eq!(second["output_config"]["effort"], "high");
    }

    #[tokio::test]
    async fn a_turn_promised_to_one_provider_is_never_asked_again_under_another_name() {
        // The list would let the id stand for the key. The workspace may
        // still hold another model under that id, so nothing more is asked:
        // not the list, not the id.
        let (base, sent) = http::scripted_replies(vec![
            (404, UNKNOWN_MODEL.into()),
            (200, LIST.into()),
            (200, says("ok")),
        ]);
        let ctx = TurnContext {
            exact_model: true,
            ..TurnContext::model("acme:own-model:chat")
        };

        assert_eq!(ask(&base, &ctx).await, Err(ChatError::ModelUnavailable));
        assert_eq!(asked_for(&sent), ["acme:own-model:chat"]);
    }

    #[tokio::test]
    async fn an_id_two_providers_list_is_never_asked_for_in_place_of_a_key() {
        // The key is refused, and the id alone would be answered by either
        // provider: the refusal stands.
        let (base, sent) =
            http::scripted_replies(vec![(404, UNKNOWN_MODEL.into()), (200, LIST.into())]);
        assert_eq!(
            ask(&base, &TurnContext::model("near:shared:chat")).await,
            Err(ChatError::ModelUnavailable)
        );
        assert_eq!(asked_for(&sent), ["near:shared:chat", "list"]);

        // A model the list no longer holds has no other name either.
        let (base, sent) =
            http::scripted_replies(vec![(404, UNKNOWN_MODEL.into()), (200, LIST.into())]);
        assert_eq!(
            ask(&base, &TurnContext::model("near:gone:chat")).await,
            Err(ChatError::ModelUnavailable)
        );
        assert_eq!(asked_for(&sent), ["near:gone:chat", "list"]);
    }

    #[tokio::test]
    async fn a_refusal_stands_when_there_is_no_key_no_list_or_a_second_refusal() {
        // A pick from before the catalog is one name: no list is asked for.
        let (base, sent) = http::scripted_replies(vec![(404, UNKNOWN_MODEL.into())]);
        assert_eq!(
            ask(&base, &TurnContext::model("gone")).await,
            Err(ChatError::ModelUnavailable)
        );
        assert_eq!(asked_for(&sent), ["gone"]);

        // The list does not come.
        let (base, sent) = http::scripted_replies(vec![
            (404, UNKNOWN_MODEL.into()),
            (500, r#"{"error":{"message":"down"}}"#.into()),
        ]);
        assert_eq!(
            ask(&base, &TurnContext::model("acme:own-model:chat")).await,
            Err(ChatError::ModelUnavailable)
        );
        assert_eq!(asked_for(&sent).len(), 2);

        // The id is refused too.
        let (base, sent) = http::scripted_replies(vec![
            (404, UNKNOWN_MODEL.into()),
            (200, LIST.into()),
            (404, UNKNOWN_MODEL.into()),
        ]);
        assert_eq!(
            ask(&base, &TurnContext::model("acme:own-model:chat")).await,
            Err(ChatError::ModelUnavailable)
        );
        assert_eq!(
            asked_for(&sent),
            ["acme:own-model:chat", "list", "Own:Model"]
        );
    }

    #[test]
    fn maps_404_and_generic_errors() {
        assert_eq!(error_from_response(404, ""), ChatError::FeatureDisabled);
        let model_body = r#"{"error":{"type":"not_found_error","message":"The model `(none)` does not exist or is not available."}}"#;
        assert_eq!(
            error_from_response(404, model_body),
            ChatError::ModelUnavailable
        );
        assert_eq!(
            error_from_response(500, ""),
            ChatError::Server("The server returned status 500.".to_string())
        );
        let astra = r#"{"error":{"message":"Unsupported parameter: 'max_tokens' is not supported with this model. Use 'max_completion_tokens' instead."}}"#;
        assert_eq!(error_from_response(400, astra), ChatError::ModelRejected);
        assert!(!ChatError::ModelRejected.to_string().contains("max_tokens"));
        let astra_tools = r#"{"error":{"message":"Function tools with reasoning_effort are not supported for gpt-6-astra in /v1/chat/completions. To use function tools, use /v1/responses or set reasoning_effort to 'none'."}}"#;
        assert_eq!(
            error_from_response(400, astra_tools),
            ChatError::ModelRejected
        );
        let mistral =
            r#"{"error":{"message":"This model is not available in your subscription tier"}}"#;
        assert_eq!(error_from_response(400, mistral), ChatError::ModelRejected);
        assert!(!ChatError::ModelRejected
            .to_string()
            .contains("subscription"));
    }

    #[test]
    fn a_question_with_a_system_text_carries_it_and_no_tools() {
        let msgs = vec![ChatMessage {
            role: "user".into(),
            content: "why this one?".into(),
        }];
        let ctx = TurnContext::model("thinker");
        let body = system_body(&ctx, "You know these models.", &msgs, 900);
        assert_eq!(body["system"], "You know these models.");
        assert_eq!(body["model"], "thinker");
        assert_eq!(body["max_tokens"], 900);
        assert_eq!(body["messages"][0]["content"], "why this one?");
        assert!(body.get("tools").is_none());
        // No Assistant and no knowledge folder: nothing of a project goes along.
        let names: Vec<_> = ctx.headers().into_iter().map(|(name, _)| name).collect();
        assert!(!names.contains(&HEADER_AGENT_ID));
        assert!(!names.contains(&HEADER_RAG_GROUP_KEY));
    }

    #[test]
    fn chat_body_carries_the_project_model_and_nothing_else_picks_it() {
        let msgs = vec![ChatMessage {
            role: "user".into(),
            content: "hi".into(),
        }];
        let body = chat_body(&TurnContext::model("llama3.2"), &msgs, 512, None);
        assert_eq!(body["model"], "llama3.2");
        assert_eq!(body["stream"], true);
        assert_eq!(body["max_tokens"], 512);
        assert_eq!(body["messages"][0]["content"], "hi");
        assert!(
            body.get("tools").is_none(),
            "no tools key without a declaration"
        );

        // No model → the key is absent, not an empty string.
        let body = chat_body(&TurnContext::default(), &msgs, 512, None);
        assert!(body.get("model").is_none());
        // No thinking level → the provider decides, and the key is absent.
        assert!(body.get("output_config").is_none());

        let thinking = TurnContext {
            effort: Some("high".into()),
            ..TurnContext::model("claude-test")
        };
        let body = chat_body(&thinking, &msgs, 512, None);
        assert_eq!(
            body["output_config"],
            serde_json::json!({ "effort": "high" })
        );
        let empty = TurnContext {
            effort: Some(String::new()),
            ..TurnContext::model("claude-test")
        };
        assert!(chat_body(&empty, &msgs, 512, None)
            .get("output_config")
            .is_none());

        // A project with web search on declares the server tool; an empty
        // list adds nothing.
        let web = crate::agent::web_search_tool().to_declaration();
        let body = chat_body(&TurnContext::default(), &msgs, 512, Some(&[web]));
        assert_eq!(body["tools"][0]["name"], "web_search");
        let body = chat_body(&TurnContext::default(), &msgs, 512, Some(&[]));
        assert!(body.get("tools").is_none());
    }

    #[test]
    fn turn_context_headers_pin_assistant_and_knowledge_folder() {
        let ctx = TurnContext {
            agent_id: Some(42),
            rag_group_key: Some("DESKTOP:01ARZ3NDEKTSV4RRFFQ69G5FAV".into()),
            ..TurnContext::model("m")
        };
        assert_eq!(
            ctx.headers(),
            vec![
                (HEADER_MEMORIES, "off".to_string()),
                (HEADER_ACTIVITY, "on".to_string()),
                (HEADER_AGENT_ID, "42".to_string()),
                (
                    HEADER_RAG_GROUP_KEY,
                    "DESKTOP:01ARZ3NDEKTSV4RRFFQ69G5FAV".to_string()
                ),
            ]
        );
        let empty_key = TurnContext {
            rag_group_key: Some(String::new()),
            ..TurnContext::default()
        };
        assert_eq!(empty_key.headers(), TurnContext::default().headers());
    }

    #[test]
    fn every_turn_asks_for_no_memories_and_to_be_told_what_happens() {
        let no_memories = vec![
            (HEADER_MEMORIES, "off".to_string()),
            (HEADER_ACTIVITY, "on".to_string()),
        ];
        // A plain chat, a job the computer runs by itself, a turn with a model.
        assert_eq!(TurnContext::default().headers(), no_memories);
        assert_eq!(TurnContext::model("m").headers(), no_memories);
        assert_eq!(HEADER_ACTIVITY, "x-synaplan-activity");

        let pinned = TurnContext {
            agent_id: Some(7),
            rag_group_key: Some("DESKTOP:p".into()),
            ..TurnContext::default()
        };
        assert!(pinned.headers().contains(&no_memories[0]));
        assert!(pinned.headers().contains(&no_memories[1]));
        assert_eq!(HEADER_MEMORIES, "x-synaplan-memories");
    }

    #[test]
    fn only_a_call_that_says_so_tells_the_workspace_to_add_nothing() {
        let context_off = (HEADER_CONTEXT, "off".to_string());
        assert_eq!(HEADER_CONTEXT, "x-synaplan-context");

        // A project turn names its knowledge folder and wants it searched.
        let project = TurnContext {
            rag_group_key: Some("DESKTOP:p".into()),
            ..TurnContext::model("m")
        };
        assert!(!project.headers().contains(&context_off));
        assert!(!TurnContext::default().headers().contains(&context_off));

        let bare = TurnContext {
            context_off: true,
            ..TurnContext::model("m")
        };
        assert!(bare.headers().contains(&context_off));
        // Asked again under another name, the call still says so.
        assert!(bare
            .renamed("other".into())
            .headers()
            .contains(&context_off));
    }

    #[test]
    fn plain_chat_budget_uses_the_catalog_cap_or_the_unknown_default() {
        assert_eq!(plain_chat_max_tokens(None), PLAIN_CHAT_MAX_UNKNOWN);
        assert_eq!(plain_chat_max_tokens(Some(0)), PLAIN_CHAT_MAX_UNKNOWN);
        assert_eq!(plain_chat_max_tokens(Some(4096)), 4096);
        assert_eq!(plain_chat_max_tokens(Some(100_000)), PLAIN_CHAT_MAX_CAP);
    }

    #[test]
    fn take_valid_utf8_keeps_partial_multibyte() {
        // "é" is 0xC3 0xA9. Feed only the first byte first.
        let mut buf = vec![b'h', b'i', 0xC3];
        let out = take_valid_utf8(&mut buf);
        assert_eq!(out, "hi");
        assert_eq!(buf, vec![0xC3]);
        buf.push(0xA9);
        let out2 = take_valid_utf8(&mut buf);
        assert_eq!(out2, "é");
        assert!(buf.is_empty());
    }
}
