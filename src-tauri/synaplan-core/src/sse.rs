//! A pure, streaming parser for the Anthropic-Messages SSE format that Synaplan's
//! `/v1/messages` gateway emits when `stream: true`. Kept free of any network or
//! Tauri dependency so it is unit-tested against a recorded fixture, with no
//! live server (DC3).
//!
//! We only extract what the chat UI needs in Sprint B1:
//! - text deltas (`content_block_delta` → `delta.text_delta`) → [`ChatEvent::Token`]
//! - output budget hit (`message_delta.stop_reason = max_tokens`) → [`ChatEvent::Truncated`]
//! - stream end (`message_stop`) → [`ChatEvent::Done`]
//! - stream errors (`error`) → [`ChatEvent::Error`]
//!
//! - what happens besides the text (a thinking block, a call Synaplan runs
//!   itself) → [`ChatEvent::Signal`]
//!
//! Tool-use blocks (`input_json_delta`) are ignored here; the skill turn has
//! its own parser in `agent.rs`.

use std::collections::HashSet;

use serde_json::Value;

use crate::steps::{is_thinking_block, StreamSignal};

/// A parsed chat event for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatEvent {
    /// A chunk of assistant text to append to the current message.
    Token(String),
    /// The stream finished normally.
    Done,
    /// The model hit `max_tokens`; the reply is incomplete.
    Truncated,
    /// The stream reported an error (message is safe to show).
    Error(String),
    /// Something happens besides the text: the model thinks, or Synaplan runs
    /// a call of its own.
    Signal(StreamSignal),
}

/// Incremental SSE parser. Feed it byte chunks as they arrive; it returns any
/// complete events found so far.
#[derive(Default)]
pub struct SseParser {
    buffer: String,
    /// Indexes of the content blocks that are thinking, while they are open.
    thinking: HashSet<u64>,
}

impl SseParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed a chunk of the response body. Returns the events completed by this
    /// chunk (possibly empty). Events are delimited by a blank line.
    pub fn push(&mut self, chunk: &str) -> Vec<ChatEvent> {
        // Normalise CRLF so a Windows upstream and a Unix one parse identically.
        self.buffer.push_str(&chunk.replace("\r\n", "\n"));
        let mut events = Vec::new();

        while let Some(idx) = self.buffer.find("\n\n") {
            let block: String = self.buffer[..idx].to_string();
            self.buffer.drain(..idx + 2);
            events.extend(self.parse_block(&block));
        }
        events
    }

    /// Parse a complete response body in one shot (used by tests).
    pub fn parse_all(input: &str) -> Vec<ChatEvent> {
        let mut parser = SseParser::new();
        let mut events = parser.push(input);
        // Flush a trailing block that was not terminated by a blank line.
        if !parser.buffer.trim().is_empty() {
            let rest = parser.buffer.clone();
            events.extend(parser.parse_block(&rest));
        }
        events
    }

    /// One block can say two things: a `message_delta` may carry the names of
    /// the tools Synaplan ran and the reason the answer stopped.
    fn parse_block(&mut self, block: &str) -> Vec<ChatEvent> {
        let Some((kind, json)) = read_block(block) else {
            return Vec::new();
        };
        let Some(json) = json else {
            // A bare `event: message_stop` with no JSON still ends the stream.
            return vec![ChatEvent::Done];
        };
        match kind.as_str() {
            "content_block_start" => {
                let block_type = json
                    .get("content_block")
                    .and_then(|b| b.get("type"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if is_thinking_block(block_type) {
                    self.thinking.insert(block_index(&json));
                    return vec![ChatEvent::Signal(StreamSignal::ThinkingStart)];
                }
                Vec::new()
            }
            "content_block_stop" => {
                if self.thinking.remove(&block_index(&json)) {
                    return vec![ChatEvent::Signal(StreamSignal::ThinkingEnd)];
                }
                Vec::new()
            }
            "synaplan_activity" => StreamSignal::from_activity(&json)
                .map(ChatEvent::Signal)
                .into_iter()
                .collect(),
            "message_delta" => {
                let mut events: Vec<ChatEvent> = StreamSignal::from_message_delta(&json)
                    .map(ChatEvent::Signal)
                    .into_iter()
                    .collect();
                events.extend(parse_event(&kind, &json));
                events
            }
            _ => parse_event(&kind, &json).into_iter().collect(),
        }
    }
}

fn block_index(json: &Value) -> u64 {
    json.get("index").and_then(Value::as_u64).unwrap_or(0)
}

/// The kind of a block and its JSON. `Some((kind, None))` is a `message_stop`
/// without data.
fn read_block(block: &str) -> Option<(String, Option<Value>)> {
    let mut event_name: Option<String> = None;
    let mut data = String::new();

    for line in block.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("event:") {
            event_name = Some(rest.trim().to_string());
        } else if let Some(rest) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(rest.trim_start());
        }
        // Comment lines (starting with ':') and unknown fields are ignored.
    }

    let data = data.trim();
    if data.is_empty() || data == "[DONE]" {
        if event_name.as_deref() == Some("message_stop") {
            return Some(("message_stop".to_string(), None));
        }
        return None;
    }

    let json: Value = serde_json::from_str(data).ok()?;
    let kind = json
        .get("type")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or(event_name)?;
    Some((kind, Some(json)))
}

fn parse_event(kind: &str, json: &Value) -> Option<ChatEvent> {
    match Some(kind) {
        Some("content_block_delta") => {
            let delta = json.get("delta")?;
            match delta.get("type").and_then(Value::as_str) {
                Some("text_delta") => delta
                    .get("text")
                    .and_then(Value::as_str)
                    .map(|t| ChatEvent::Token(t.to_string())),
                Some("thinking_delta") => delta
                    .get("thinking")
                    .and_then(Value::as_str)
                    .filter(|t| !t.is_empty())
                    .map(|t| ChatEvent::Signal(StreamSignal::ThinkingText(t.to_string()))),
                _ => None,
            }
        }
        Some("message_delta") => {
            let stop = json
                .get("delta")
                .and_then(|d| d.get("stop_reason"))
                .and_then(Value::as_str);
            if stop == Some("max_tokens") {
                Some(ChatEvent::Truncated)
            } else {
                None
            }
        }
        Some("message_stop") => Some(ChatEvent::Done),
        Some("error") => {
            let msg = json
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("The server reported an error.")
                .to_string();
            Some(ChatEvent::Error(msg))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../../../tests/fixtures/messages_stream.sse");

    #[test]
    fn parses_recorded_stream_to_pong() {
        let events = SseParser::parse_all(SAMPLE);
        assert_eq!(
            events,
            vec![
                ChatEvent::Token("PONG".to_string()),
                ChatEvent::Token("!".to_string()),
                ChatEvent::Done,
            ]
        );
    }

    #[test]
    fn tokens_can_arrive_split_across_chunks() {
        let mut parser = SseParser::new();
        let mut got = Vec::new();
        got.extend(parser.push("event: content_block_delta\n"));
        got.extend(parser.push("data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Hel"));
        // Nothing complete yet (no blank line).
        assert!(got.is_empty());
        got.extend(parser.push("lo\"}}\n\n"));
        assert_eq!(got, vec![ChatEvent::Token("Hello".to_string())]);
    }

    #[test]
    fn surfaces_error_events() {
        let sse = "event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Try again later.\"}}\n\n";
        assert_eq!(
            SseParser::parse_all(sse),
            vec![ChatEvent::Error("Try again later.".to_string())]
        );
    }

    #[test]
    fn ignores_ping_and_unknown_blocks() {
        let sse = "event: ping\ndata: {\"type\":\"ping\"}\n\nevent: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
        assert_eq!(SseParser::parse_all(sse), vec![ChatEvent::Done]);
    }

    #[test]
    fn a_stream_with_thinking_and_two_searches_keeps_their_order() {
        use crate::steps::{StepPhase, StreamSignal};

        let sse = include_str!("../../../tests/fixtures/messages_stream_steps.sse");
        let events = SseParser::parse_all(sse);
        let activity = |phase: StepPhase, detail: Option<&str>, ok: Option<bool>| {
            ChatEvent::Signal(StreamSignal::Activity {
                tool: "web_search".to_string(),
                phase,
                detail: detail.map(str::to_string),
                ok,
            })
        };
        assert_eq!(
            events,
            vec![
                ChatEvent::Signal(StreamSignal::ThinkingStart),
                ChatEvent::Signal(StreamSignal::ThinkingText("Two searches.".to_string())),
                ChatEvent::Signal(StreamSignal::ThinkingEnd),
                activity(StepPhase::Start, Some("eu ai act deadlines"), None),
                activity(StepPhase::End, None, Some(true)),
                activity(StepPhase::Start, Some("eu ai act fines"), None),
                activity(StepPhase::End, None, Some(false)),
                ChatEvent::Token("Here ".to_string()),
                ChatEvent::Token("it is.".to_string()),
                ChatEvent::Signal(StreamSignal::ServerTools(vec!["web_search".to_string()])),
                ChatEvent::Done,
            ]
        );
    }

    #[test]
    fn the_end_of_a_text_block_is_not_the_end_of_thinking() {
        let sse = concat!(
            "event: content_block_start\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "event: content_block_stop\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        );
        assert_eq!(SseParser::parse_all(sse), vec![]);
    }

    #[test]
    fn an_activity_without_a_known_phase_is_dropped() {
        let sse = "event: synaplan_activity\ndata: {\"type\":\"synaplan_activity\",\"tool\":\"web_search\",\"phase\":\"paused\"}\n\n";
        assert_eq!(SseParser::parse_all(sse), vec![]);
    }

    #[test]
    fn a_cut_off_round_says_both_what_ran_and_that_it_was_cut() {
        use crate::steps::StreamSignal;

        let sse = "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\",\"synaplan_server_tools\":[\"web_fetch\"]}}\n\n";
        assert_eq!(
            SseParser::parse_all(sse),
            vec![
                ChatEvent::Signal(StreamSignal::ServerTools(vec!["web_fetch".to_string()])),
                ChatEvent::Truncated,
            ]
        );
    }

    #[test]
    fn surfaces_max_tokens_as_truncated() {
        let sse = concat!(
            "event: message_delta\n",
            "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\"}}\n\n",
            "event: message_stop\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        );
        assert_eq!(
            SseParser::parse_all(sse),
            vec![ChatEvent::Truncated, ChatEvent::Done]
        );
    }
}
