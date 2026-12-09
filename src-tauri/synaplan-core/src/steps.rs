//! The steps of one turn, as the window shows them.
//!
//! A turn is more than text: the question goes to the model, the model may
//! think, Synaplan may search the web or the project's files, a skill may read
//! and write files on this computer. Each of these is a step with a kind. The
//! window translates the kind; nothing here is a sentence for a person.
//!
//! [`StepTracker`] turns what a stream says into steps, in order. It is pure,
//! so a recorded stream tests it without a server.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What happens in a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// The question went to the model.
    Ask,
    /// The model thinks before it answers.
    Think,
    WebSearch,
    WebFetch,
    KnowledgeSearch,
    ReadDocument,
    ListFiles,
    ReadFile,
    WriteFile,
    RunProgram,
    /// The app reads the website a turn wrote: its links, what it would
    /// load, and its policy line.
    CheckSite,
    /// Anything else that ran.
    Tool,
    /// The first words of the answer arrived.
    Answer,
}

impl StepKind {
    /// The kind for a tool by the name the model called it with.
    pub fn from_tool(name: &str) -> Self {
        match name {
            "web_search" => Self::WebSearch,
            "web_fetch" => Self::WebFetch,
            "knowledge_search" => Self::KnowledgeSearch,
            "read_document" => Self::ReadDocument,
            "list_files" => Self::ListFiles,
            "read_file" => Self::ReadFile,
            "write_file" => Self::WriteFile,
            "run_program" => Self::RunProgram,
            "check_site" => Self::CheckSite,
            _ => Self::Tool,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepPhase {
    Start,
    End,
}

/// One `turn://step` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnStep {
    pub kind: StepKind,
    pub phase: StepPhase,
    /// Search words, a host, a file name, a program name. Shown as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// On `end` only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    /// A file the step wrote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
}

impl TurnStep {
    pub fn start(kind: StepKind, detail: Option<String>) -> Self {
        Self {
            kind,
            phase: StepPhase::Start,
            detail: detail.filter(|d| !d.trim().is_empty()),
            ok: None,
            artifact: None,
        }
    }

    pub fn end(kind: StepKind, ok: bool) -> Self {
        Self {
            kind,
            phase: StepPhase::End,
            detail: None,
            ok: Some(ok),
            artifact: None,
        }
    }

    pub fn with_artifact(mut self, artifact: Option<String>) -> Self {
        self.artifact = artifact;
        self
    }
}

/// What a stream says besides the text of the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamSignal {
    /// A thinking block opened.
    ThinkingStart,
    /// Words of the thinking. Shown while they arrive, never stored.
    ThinkingText(String),
    /// The thinking block closed.
    ThinkingEnd,
    /// Synaplan started or finished a call of its own (`synaplan_activity`).
    Activity {
        tool: String,
        phase: StepPhase,
        detail: Option<String>,
        ok: Option<bool>,
    },
    /// The names of the tools Synaplan ran, told at the end of a round. An
    /// older workspace says only this and sends no `Activity`.
    ServerTools(Vec<String>),
}

impl StreamSignal {
    /// Read a `synaplan_activity` event. `None` when it names no tool or no
    /// phase this app knows.
    pub fn from_activity(json: &Value) -> Option<Self> {
        let tool = json.get("tool").and_then(Value::as_str)?.to_string();
        let phase = match json.get("phase").and_then(Value::as_str)? {
            "start" => StepPhase::Start,
            "end" => StepPhase::End,
            _ => return None,
        };
        Some(Self::Activity {
            tool,
            phase,
            detail: json
                .get("detail")
                .and_then(Value::as_str)
                .map(str::to_string),
            ok: json.get("ok").and_then(Value::as_bool),
        })
    }

    /// Read `delta.synaplan_server_tools` of a `message_delta` event.
    pub fn from_message_delta(json: &Value) -> Option<Self> {
        let names: Vec<String> = json
            .get("delta")?
            .get("synaplan_server_tools")?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        (!names.is_empty()).then_some(Self::ServerTools(names))
    }
}

/// True for the content block types that carry the model's thinking.
pub fn is_thinking_block(block_type: &str) -> bool {
    matches!(block_type, "thinking" | "redacted_thinking")
}

/// The longest detail the window gets. The workspace cuts at 160 too; a
/// workspace that does not is cut here.
pub const DETAIL_MAX_CHARS: usize = 160;

fn clip_detail(detail: Option<String>) -> Option<String> {
    detail.map(|d| {
        let d = d.trim();
        if d.chars().count() <= DETAIL_MAX_CHARS {
            d.to_string()
        } else {
            d.chars().take(DETAIL_MAX_CHARS).collect()
        }
    })
}

/// Turns the signals and the text of one turn into its steps.
#[derive(Debug, Default)]
pub struct StepTracker {
    asking: bool,
    thinking: bool,
    answering: bool,
    /// Kinds Synaplan reported as they ran. The names at the end of a round
    /// then add nothing for them.
    reported: HashSet<StepKind>,
}

impl StepTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// The question is on its way.
    pub fn begin(&mut self) -> Vec<TurnStep> {
        if self.asking {
            return Vec::new();
        }
        self.asking = true;
        vec![TurnStep::start(StepKind::Ask, None)]
    }

    /// Text of the answer arrived.
    pub fn on_text(&mut self, text: &str) -> Vec<TurnStep> {
        if text.is_empty() || self.answering {
            return Vec::new();
        }
        let mut out = self.close_asking();
        out.extend(self.close_thinking());
        self.answering = true;
        out.push(TurnStep::start(StepKind::Answer, None));
        out
    }

    pub fn on_signal(&mut self, signal: &StreamSignal) -> Vec<TurnStep> {
        match signal {
            StreamSignal::ThinkingStart => {
                if self.thinking {
                    return Vec::new();
                }
                let mut out = self.close_waiting();
                self.thinking = true;
                out.push(TurnStep::start(StepKind::Think, None));
                out
            }
            StreamSignal::ThinkingText(_) => Vec::new(),
            StreamSignal::ThinkingEnd => self.close_thinking(),
            StreamSignal::Activity {
                tool,
                phase,
                detail,
                ok,
            } => {
                let kind = StepKind::from_tool(tool);
                self.reported.insert(kind);
                match phase {
                    StepPhase::Start => {
                        let mut out = self.close_waiting();
                        out.push(TurnStep::start(kind, clip_detail(detail.clone())));
                        out
                    }
                    StepPhase::End => vec![TurnStep::end(kind, ok.unwrap_or(true))],
                }
            }
            StreamSignal::ServerTools(names) => {
                let mut out = Vec::new();
                for name in names {
                    let kind = StepKind::from_tool(name);
                    if !self.reported.insert(kind) {
                        continue;
                    }
                    out.push(TurnStep::start(kind, None));
                    out.push(TurnStep::end(kind, true));
                }
                out
            }
        }
    }

    /// The model called a tool in a skill turn. A tool Synaplan runs itself
    /// is only noted (once per kind, and not when it was reported live); a
    /// tool of this computer starts a step.
    pub fn on_tool_start(&mut self, name: &str, detail: Option<String>) -> Vec<TurnStep> {
        if crate::agent::is_server_tool_name(name) {
            return self.on_signal(&StreamSignal::ServerTools(vec![name.to_string()]));
        }
        let mut out = self.close_waiting();
        out.push(TurnStep::start(
            StepKind::from_tool(name),
            clip_detail(detail),
        ));
        out
    }

    /// A tool of this computer finished. Nothing for a tool Synaplan ran: its
    /// step is already closed.
    pub fn on_tool_end(&mut self, name: &str, ok: bool, artifact: Option<String>) -> Vec<TurnStep> {
        if crate::agent::is_server_tool_name(name) {
            return Vec::new();
        }
        vec![TurnStep::end(StepKind::from_tool(name), ok).with_artifact(artifact)]
    }

    /// Whatever waited for the model is over once a call starts: the model is
    /// no longer being asked, no longer thinks, and has stopped writing.
    fn close_waiting(&mut self) -> Vec<TurnStep> {
        let mut out = self.close_asking();
        out.extend(self.close_thinking());
        if self.answering {
            self.answering = false;
            out.push(TurnStep::end(StepKind::Answer, true));
        }
        out
    }

    fn close_asking(&mut self) -> Vec<TurnStep> {
        if !self.asking {
            return Vec::new();
        }
        self.asking = false;
        vec![TurnStep::end(StepKind::Ask, true)]
    }

    fn close_thinking(&mut self) -> Vec<TurnStep> {
        if !self.thinking {
            return Vec::new();
        }
        self.thinking = false;
        vec![TurnStep::end(StepKind::Think, true)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(steps: &[TurnStep]) -> Vec<(StepKind, StepPhase)> {
        steps.iter().map(|s| (s.kind, s.phase)).collect()
    }

    #[test]
    fn a_plain_answer_is_ask_then_answer() {
        let mut tracker = StepTracker::new();
        let mut all = tracker.begin();
        all.extend(tracker.on_text("Hel"));
        all.extend(tracker.on_text("lo"));
        assert_eq!(
            kinds(&all),
            vec![
                (StepKind::Ask, StepPhase::Start),
                (StepKind::Ask, StepPhase::End),
                (StepKind::Answer, StepPhase::Start),
            ]
        );
    }

    #[test]
    fn thinking_and_two_searches_come_in_order() {
        let mut tracker = StepTracker::new();
        let mut all = tracker.begin();
        all.extend(tracker.on_signal(&StreamSignal::ThinkingStart));
        all.extend(tracker.on_signal(&StreamSignal::ThinkingText("hm".into())));
        all.extend(tracker.on_signal(&StreamSignal::ThinkingEnd));
        for query in ["first", "second"] {
            all.extend(tracker.on_signal(&StreamSignal::Activity {
                tool: "web_search".into(),
                phase: StepPhase::Start,
                detail: Some(query.into()),
                ok: None,
            }));
            all.extend(tracker.on_signal(&StreamSignal::Activity {
                tool: "web_search".into(),
                phase: StepPhase::End,
                detail: None,
                ok: Some(true),
            }));
        }
        all.extend(tracker.on_text("Answer"));
        // The names at the end add nothing: both searches were reported live.
        all.extend(tracker.on_signal(&StreamSignal::ServerTools(vec!["web_search".into()])));

        assert_eq!(
            kinds(&all),
            vec![
                (StepKind::Ask, StepPhase::Start),
                (StepKind::Ask, StepPhase::End),
                (StepKind::Think, StepPhase::Start),
                (StepKind::Think, StepPhase::End),
                (StepKind::WebSearch, StepPhase::Start),
                (StepKind::WebSearch, StepPhase::End),
                (StepKind::WebSearch, StepPhase::Start),
                (StepKind::WebSearch, StepPhase::End),
                (StepKind::Answer, StepPhase::Start),
            ]
        );
        assert_eq!(all[4].detail.as_deref(), Some("first"));
        assert_eq!(all[6].detail.as_deref(), Some("second"));
    }

    #[test]
    fn an_older_workspace_still_says_what_it_ran() {
        let mut tracker = StepTracker::new();
        let mut all = tracker.begin();
        all.extend(tracker.on_text("Answer"));
        all.extend(tracker.on_signal(&StreamSignal::ServerTools(vec![
            "web_search".into(),
            "web_fetch".into(),
            "web_search".into(),
        ])));
        assert_eq!(
            kinds(&all[3..]),
            vec![
                (StepKind::WebSearch, StepPhase::Start),
                (StepKind::WebSearch, StepPhase::End),
                (StepKind::WebFetch, StepPhase::Start),
                (StepKind::WebFetch, StepPhase::End),
            ]
        );
    }

    #[test]
    fn a_failed_call_ends_not_ok() {
        let mut tracker = StepTracker::new();
        tracker.begin();
        let steps = tracker.on_signal(&StreamSignal::Activity {
            tool: "web_fetch".into(),
            phase: StepPhase::End,
            detail: None,
            ok: Some(false),
        });
        assert_eq!(steps, vec![TurnStep::end(StepKind::WebFetch, false)]);
    }

    #[test]
    fn a_local_tool_closes_the_wait_and_carries_its_detail() {
        let mut tracker = StepTracker::new();
        tracker.begin();
        let steps = tracker.on_tool_start("write_file", Some("report.md".into()));
        assert_eq!(
            kinds(&steps),
            vec![
                (StepKind::Ask, StepPhase::End),
                (StepKind::WriteFile, StepPhase::Start),
            ]
        );
        assert_eq!(steps[1].detail.as_deref(), Some("report.md"));

        let end = tracker.on_tool_end("write_file", true, Some("/out/report.md".into()));
        assert_eq!(
            end,
            vec![TurnStep::end(StepKind::WriteFile, true)
                .with_artifact(Some("/out/report.md".into()))]
        );
    }

    #[test]
    fn a_skill_turn_writes_calls_a_tool_and_writes_again() {
        let mut tracker = StepTracker::new();
        let mut all = tracker.begin();
        all.extend(tracker.on_text("I will read the file."));
        all.extend(tracker.on_tool_start("read_file", Some("plan.md".into())));
        all.extend(tracker.on_tool_end("read_file", false, None));
        all.extend(tracker.on_text("It is not there."));
        assert_eq!(
            kinds(&all),
            vec![
                (StepKind::Ask, StepPhase::Start),
                (StepKind::Ask, StepPhase::End),
                (StepKind::Answer, StepPhase::Start),
                (StepKind::Answer, StepPhase::End),
                (StepKind::ReadFile, StepPhase::Start),
                (StepKind::ReadFile, StepPhase::End),
                (StepKind::Answer, StepPhase::Start),
            ]
        );
        assert_eq!(all[5].ok, Some(false));
    }

    #[test]
    fn a_tool_synaplan_ran_in_a_skill_turn_is_noted_once_and_never_left_open() {
        let mut tracker = StepTracker::new();
        tracker.begin();
        let first = tracker.on_tool_start("web_fetch", None);
        assert_eq!(
            kinds(&first),
            vec![
                (StepKind::WebFetch, StepPhase::Start),
                (StepKind::WebFetch, StepPhase::End),
            ]
        );
        assert_eq!(tracker.on_tool_end("web_fetch", true, None), vec![]);
        assert_eq!(tracker.on_tool_start("web_fetch", None), vec![]);
    }

    #[test]
    fn an_unknown_tool_is_a_tool_and_a_long_detail_is_cut_on_a_character() {
        assert_eq!(StepKind::from_tool("crm_lookup"), StepKind::Tool);
        let long = "ä".repeat(400);
        let mut tracker = StepTracker::new();
        let steps = tracker.on_tool_start("read_file", Some(long));
        let detail = steps.last().and_then(|s| s.detail.clone()).unwrap();
        assert_eq!(detail.chars().count(), DETAIL_MAX_CHARS);
    }

    #[test]
    fn a_step_goes_to_the_window_in_the_agreed_shape() {
        let start = TurnStep::start(StepKind::WebSearch, Some("eu ai act".into()));
        assert_eq!(
            serde_json::to_value(&start).unwrap(),
            serde_json::json!({ "kind": "web_search", "phase": "start", "detail": "eu ai act" })
        );
        let end = TurnStep::end(StepKind::WriteFile, true).with_artifact(Some("/out/a.md".into()));
        assert_eq!(
            serde_json::to_value(&end).unwrap(),
            serde_json::json!({ "kind": "write_file", "phase": "end", "ok": true, "artifact": "/out/a.md" })
        );
    }
}
