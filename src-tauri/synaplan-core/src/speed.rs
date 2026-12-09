//! How fast a model answers on this computer.
//!
//! The workspace has no speed figure, so the app measures: for a plain chat
//! turn, the time to the first word and how many words then arrive in how
//! long. The last twenty counted turns per model are kept in
//! `model-speed.json` in the config folder, and nothing else: no question, no
//! answer, no project. The two figures the window shows are worked out when
//! the file is read, so they are the same before and after a restart.
//!
//! A turn counts only when it is comparable with a turn of another model: no
//! web search, no thinking step, no call by the workspace, not stopped, not
//! failed, and long enough to say something about speed.
//!
//! Words are what stands between spaces. An answer in a script that writes
//! without spaces has few of them, is "too short", and is not counted: the
//! model then shows no speed instead of a wrong one.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};

/// The file keeps this many turns per model and drops the oldest.
pub const MAX_SAMPLES: usize = 20;
/// An answer shorter than this says nothing about speed.
pub const MIN_WORDS: u64 = 10;
/// The name of the file in the config folder.
pub const FILE_NAME: &str = "model-speed.json";

const FILE_VERSION: u32 = 1;

/// One counted turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedSample {
    /// From the send to the first word, in milliseconds.
    pub first_word_ms: u64,
    /// Words of the answer.
    pub words: u64,
    /// From the first word to the last, in milliseconds.
    pub stream_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct ModelSpeed {
    /// Oldest first.
    #[serde(default)]
    samples: Vec<SpeedSample>,
}

/// What the window shows for one model.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedFigures {
    /// The mean time to the first word, in milliseconds.
    pub first_word_ms: u64,
    /// All words over all streaming time.
    pub words_per_second: f64,
    /// How many turns the figures rest on.
    pub turns: usize,
}

/// The measurements of every model, as the file holds them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeedBook {
    version: u32,
    #[serde(default)]
    models: BTreeMap<String, ModelSpeed>,
}

impl Default for SpeedBook {
    fn default() -> Self {
        Self {
            version: FILE_VERSION,
            models: BTreeMap::new(),
        }
    }
}

impl SpeedBook {
    /// Read the file. A missing file, a file that cannot be read, and a file
    /// of another version all start an empty book: speed is measured again,
    /// and nothing else depends on it.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Self>(&text).ok())
            .filter(|book| book.version == FILE_VERSION)
            .map(Self::trimmed)
            .unwrap_or_default()
    }

    /// Write the file next to its old self and swap it in, so a crash leaves
    /// either the old file or the new one.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    }

    /// Add a turn at the end and drop the oldest past [`MAX_SAMPLES`].
    pub fn record(&mut self, model: &str, sample: SpeedSample) {
        let model = model.trim();
        if model.is_empty() {
            return;
        }
        let samples = &mut self.models.entry(model.to_string()).or_default().samples;
        samples.push(sample);
        if samples.len() > MAX_SAMPLES {
            let extra = samples.len() - MAX_SAMPLES;
            samples.drain(..extra);
        }
    }

    /// The figures of every model that has at least one counted turn.
    pub fn figures(&self) -> BTreeMap<String, SpeedFigures> {
        self.models
            .iter()
            .filter_map(|(model, speed)| figures_of(&speed.samples).map(|f| (model.clone(), f)))
            .collect()
    }

    /// A file written by hand, or by a later app, may hold more than the limit.
    fn trimmed(mut self) -> Self {
        for speed in self.models.values_mut() {
            if speed.samples.len() > MAX_SAMPLES {
                let extra = speed.samples.len() - MAX_SAMPLES;
                speed.samples.drain(..extra);
            }
        }
        self
    }
}

fn figures_of(samples: &[SpeedSample]) -> Option<SpeedFigures> {
    if samples.is_empty() {
        return None;
    }
    let turns = samples.len();
    let first_word_sum: u64 = samples.iter().map(|s| s.first_word_ms).sum();
    let words: u64 = samples.iter().map(|s| s.words).sum();
    let stream_ms: u64 = samples.iter().map(|s| s.stream_ms).sum();
    if stream_ms == 0 {
        return None;
    }
    Some(SpeedFigures {
        first_word_ms: first_word_sum / turns as u64,
        words_per_second: words as f64 * 1000.0 / stream_ms as f64,
        turns,
    })
}

/// Measures one turn. The clock is handed in, so a test needs no waiting.
#[derive(Debug, Clone)]
pub struct SpeedMeter {
    started: Instant,
    first_word: Option<Instant>,
    last_word: Option<Instant>,
    words: u64,
    in_word: bool,
    counts: bool,
}

impl SpeedMeter {
    /// The question went out at `now`.
    pub fn start(now: Instant) -> Self {
        Self {
            started: now,
            first_word: None,
            last_word: None,
            words: 0,
            in_word: false,
            counts: true,
        }
    }

    /// Text of the answer arrived. Pieces may cut a word in two; a word is
    /// counted once.
    pub fn on_text(&mut self, text: &str, now: Instant) {
        let mut saw_word = false;
        for ch in text.chars() {
            if ch.is_whitespace() {
                self.in_word = false;
            } else {
                if !self.in_word {
                    self.words += 1;
                    self.in_word = true;
                }
                saw_word = true;
            }
        }
        if saw_word {
            self.first_word.get_or_insert(now);
            self.last_word = Some(now);
        }
    }

    /// The turn did something that makes it slower for another reason than
    /// the model's own speed (it thought first, or the workspace searched).
    pub fn discount(&mut self) {
        self.counts = false;
    }

    /// The turn ran to its end. `None` when it does not count.
    pub fn finish(self) -> Option<SpeedSample> {
        if !self.counts || self.words < MIN_WORDS {
            return None;
        }
        let first = self.first_word?;
        let last = self.last_word?;
        let stream_ms = millis(last.duration_since(first));
        if stream_ms == 0 {
            return None;
        }
        Some(SpeedSample {
            first_word_ms: millis(first.duration_since(self.started)),
            words: self.words,
            stream_ms,
        })
    }
}

fn millis(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn sample(first_word_ms: u64, words: u64, stream_ms: u64) -> SpeedSample {
        SpeedSample {
            first_word_ms,
            words,
            stream_ms,
        }
    }

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_turn_is_measured_from_the_send_to_the_first_and_the_last_word() {
        let t0 = Instant::now();
        let mut meter = SpeedMeter::start(t0);
        meter.on_text("   ", at(t0, 300)); // no word yet
        meter.on_text("One two th", at(t0, 800));
        meter.on_text("ree four five six", at(t0, 1800));
        meter.on_text(" seven eight nine ten.\n", at(t0, 2800));
        meter.on_text("  \n", at(t0, 9000)); // trailing blank: no word, no time

        assert_eq!(meter.finish(), Some(sample(800, 10, 2000)));
    }

    #[test]
    fn a_word_cut_in_two_by_the_stream_is_one_word() {
        let t0 = Instant::now();
        let mut meter = SpeedMeter::start(t0);
        for (i, piece) in ["Ver", "trags", "klausel"].into_iter().enumerate() {
            meter.on_text(piece, at(t0, 100 * (i as u64 + 1)));
        }
        assert_eq!(meter.words, 1);
    }

    #[test]
    fn a_turn_that_is_not_comparable_does_not_count() {
        let t0 = Instant::now();
        let ten = "one two three four five six seven eight nine ten";

        // Too short to say anything.
        let mut short = SpeedMeter::start(t0);
        short.on_text("Yes.", at(t0, 500));
        short.on_text(" Sure.", at(t0, 900));
        assert_eq!(short.finish(), None);

        // The model thought first, or the workspace searched.
        let mut thought = SpeedMeter::start(t0);
        thought.discount();
        thought.on_text(ten, at(t0, 500));
        thought.on_text(" eleven", at(t0, 900));
        assert_eq!(thought.finish(), None);

        // Everything in one piece: there is no time to divide by.
        let mut at_once = SpeedMeter::start(t0);
        at_once.on_text(ten, at(t0, 500));
        assert_eq!(at_once.finish(), None);

        // No word at all.
        assert_eq!(SpeedMeter::start(t0).finish(), None);
    }

    #[test]
    fn the_book_keeps_the_last_twenty_turns_of_a_model_and_drops_the_oldest() {
        let mut book = SpeedBook::default();
        for i in 0..(MAX_SAMPLES as u64 + 5) {
            book.record("openai:gpt-test:chat", sample(1000 + i, 100, 5000));
        }
        book.record("  ", sample(1, 1, 1)); // no model, nothing kept

        let kept = &book.models["openai:gpt-test:chat"].samples;
        assert_eq!(kept.len(), MAX_SAMPLES);
        assert_eq!(kept.first().unwrap().first_word_ms, 1005);
        assert_eq!(kept.last().unwrap().first_word_ms, 1024);
        assert_eq!(book.models.len(), 1);
    }

    #[test]
    fn the_figures_are_a_mean_and_a_rate_over_all_kept_turns() {
        let mut book = SpeedBook::default();
        book.record("a:fast:chat", sample(400, 300, 5000));
        book.record("a:fast:chat", sample(600, 100, 3000));
        book.record("b:slow:chat", sample(3000, 40, 8000));

        let figures = book.figures();
        let fast = figures["a:fast:chat"];
        assert_eq!(fast.first_word_ms, 500);
        assert_eq!(fast.words_per_second, 50.0); // 400 words in 8 s
        assert_eq!(fast.turns, 2);
        assert_eq!(figures["b:slow:chat"].words_per_second, 5.0);
        assert!(SpeedBook::default().figures().is_empty());
    }

    #[test]
    fn the_file_gives_the_same_figures_after_it_is_written_and_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config").join(FILE_NAME);
        assert_eq!(SpeedBook::load(&path), SpeedBook::default());

        let mut book = SpeedBook::default();
        book.record("a:fast:chat", sample(840, 212, 6730));
        book.record("a:fast:chat", sample(910, 180, 5100));
        book.save(&path).unwrap();

        let back = SpeedBook::load(&path);
        assert_eq!(back, book);
        assert_eq!(back.figures(), book.figures());

        // The file is what the contract says, and holds nothing but numbers.
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(
            json["models"]["a:fast:chat"]["samples"][0],
            serde_json::json!({ "firstWordMs": 840, "words": 212, "streamMs": 6730 })
        );
    }

    #[test]
    fn a_file_that_cannot_be_used_starts_an_empty_book() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);

        std::fs::write(&path, "not json").unwrap();
        assert_eq!(SpeedBook::load(&path), SpeedBook::default());

        std::fs::write(
            &path,
            r#"{"version":2,"models":{"a:b:chat":{"samples":[]}}}"#,
        )
        .unwrap();
        assert_eq!(SpeedBook::load(&path), SpeedBook::default());

        // More turns than the limit, written by hand: the newest are kept.
        let many: Vec<_> = (0..30)
            .map(|i| serde_json::json!({ "firstWordMs": i, "words": 50, "streamMs": 1000 }))
            .collect();
        let text =
            serde_json::json!({ "version": 1, "models": { "a:b:chat": { "samples": many } } });
        std::fs::write(&path, text.to_string()).unwrap();
        let book = SpeedBook::load(&path);
        assert_eq!(book.models["a:b:chat"].samples.len(), MAX_SAMPLES);
        assert_eq!(book.models["a:b:chat"].samples[0].first_word_ms, 10);
    }
}
