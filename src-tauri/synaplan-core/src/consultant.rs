//! The model consultant ("the parrot"): which models suit a project.
//!
//! Three answers, all optional (what the project is for, where the models may
//! run, what matters most) give a team from rules, at once and without a
//! model call. A typed question goes to one model, the Chat pick of that
//! team, with the model list as a table and nothing of the project. What the
//! model proposes is checked here against the catalog: an id that is unknown,
//! not ready, in the wrong slot or outside the chosen place is dropped, and
//! the pick of the rules stands in its place.
//!
//! Nothing is applied here. The window shows the team and the person decides.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::{CatalogEntry, ModelCatalog, ModelFacts, EFFORT_LEVELS};
use crate::messages::TurnContext;
use crate::projects::ModelSlot;
use crate::speed::SpeedFigures;

/// The countries `europe` keeps: the members of the European Union, the three
/// other states of the European Economic Area, and `EU` for a model the
/// workspace places in the Union as a whole. The window's "Europe" filter
/// uses the same list (`src/lib/modelFacts.ts`); a test holds the two together.
pub const EUROPE: [&str; 31] = [
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK", "IS", "LI", "NO", "EU",
];

/// The slots the consultant picks for. Index files is not among them: it
/// follows the workspace's search model and is no project pick.
pub const ADVISED: [ModelSlot; 7] = [
    ModelSlot::Chat,
    ModelSlot::Docs,
    ModelSlot::Vision,
    ModelSlot::Voice,
    ModelSlot::Speak,
    ModelSlot::Image,
    ModelSlot::Video,
];

/// From this many words a second an answer counts as fast (as in the window).
const FAST_FROM: f64 = 30.0;
/// The only unit a cost per page is worked out for: one million tokens.
const PER_MILLION: &str = "per1M";
/// A page of text, counted the way the price list counts (about 500 words).
const UNITS_PER_PAGE: f64 = 670.0;
/// The longest question that is sent.
pub const MAX_QUESTION_CHARS: usize = 1000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    Study,
    Legal,
    Data,
    #[default]
    Everyday,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    #[default]
    Anywhere,
    Europe,
    Own,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    #[default]
    Best,
    Fast,
    Cheap,
}

/// What the person answered. An answer left out means its first choice:
/// everyday work, anywhere, best answers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answers {
    #[serde(default)]
    pub work: Option<Work>,
    #[serde(default)]
    pub place: Option<Place>,
    #[serde(default)]
    pub priority: Option<Priority>,
}

/// Why a model is in the team. The window words each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasonCode {
    /// First in the workspace's list, which is ordered best first.
    BestQuality,
    /// The fastest model measured on this computer.
    FastHere,
    /// The lowest published price, or free.
    LowCost,
    InEurope,
    OwnMachines,
    Thinks,
    ReadsImages,
    /// The model the workspace itself recommends, where the facts decide nothing.
    WorkspaceDefault,
    /// Nothing else fits the answers.
    OnlyChoice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    /// The slot id (`chat`, `docs`, …).
    pub slot: String,
    /// The catalog key of the model.
    pub id: String,
    pub reasons: Vec<ReasonCode>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Advice {
    pub picks: Vec<Pick>,
    /// The thinking level that suits the work, when the Chat pick takes it.
    pub effort: Option<String>,
    /// Slots the workspace has models for, none of which fits the answers.
    pub unfilled: Vec<String>,
    /// Models left out because the workspace publishes no location for them.
    pub without_place: usize,
    /// Free text, only after a typed question.
    pub reply: Option<String>,
    /// The name of the model that wrote `reply`.
    pub answered_by: Option<String>,
}

impl Advice {
    pub fn pick(&self, slot: ModelSlot) -> Option<&Pick> {
        self.picks.iter().find(|pick| pick.slot == slot.id())
    }
}

/// The team the window shows when a question is typed. After an earlier
/// answer it can differ from what the rules give for the same answers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    /// Slot id to catalog key.
    #[serde(default)]
    pub picks: BTreeMap<String, String>,
    /// The level on screen. An empty text says that the team is shown
    /// without one; nothing at all leaves the level to the rules.
    #[serde(default)]
    pub effort: Option<String>,
}

/// Measured speed by catalog key, as [`crate::speed::SpeedBook::figures`] gives it.
pub type Speed = BTreeMap<String, SpeedFigures>;

// ---- Facts -------------------------------------------------------------------

fn in_europe(facts: &ModelFacts) -> bool {
    facts
        .country
        .as_deref()
        .is_some_and(|country| EUROPE.contains(&country))
}

fn is_local(facts: &ModelFacts) -> bool {
    facts.local == Some(true)
}

/// Whether a model may be picked for `place`.
pub fn fits(place: Place, entry: &CatalogEntry) -> bool {
    match place {
        Place::Anywhere => true,
        // Own machines can stand anywhere: a local model counts as Europe
        // only when its row names such a country too.
        Place::Europe => in_europe(&entry.facts),
        Place::Own => is_local(&entry.facts),
    }
}

/// Whether a model is left out only because nothing says where it runs.
fn place_unknown(place: Place, entry: &CatalogEntry) -> bool {
    match place {
        Place::Anywhere => false,
        Place::Europe => entry.facts.country.is_none(),
        Place::Own => entry.facts.country.is_none() && entry.facts.local.is_none(),
    }
}

fn thinks(facts: &ModelFacts) -> bool {
    !facts.effort_levels.is_empty() || facts.features.iter().any(|f| f == "reasoning")
}

fn reads_images(facts: &ModelFacts) -> bool {
    facts.features.iter().any(|f| f == "vision")
}

/// What it costs in US dollars to read ten pages and write one. `None` when
/// no price is published or the model is priced in another unit.
pub fn example_cost(facts: &ModelFacts) -> Option<f64> {
    if facts.price_known != Some(true)
        || facts.price_in_unit.as_deref() != Some(PER_MILLION)
        || facts.price_out_unit.as_deref() != Some(PER_MILLION)
    {
        return None;
    }
    let read = facts.price_in? * 10.0 * UNITS_PER_PAGE;
    let written = facts.price_out? * UNITS_PER_PAGE;
    Some((read + written) / 1_000_000.0)
}

// ---- Rules -------------------------------------------------------------------

/// The team the rules give for these answers.
pub fn advise(catalog: &ModelCatalog, speed: &Speed, answers: &Answers) -> Advice {
    let work = answers.work.unwrap_or_default();
    let place = answers.place.unwrap_or_default();
    let priority = answers.priority.unwrap_or_default();

    let mut advice = Advice::default();
    let mut without_place: BTreeSet<&str> = BTreeSet::new();

    for slot in ADVISED {
        let offered: Vec<&CatalogEntry> = catalog
            .entries(slot)
            .iter()
            .filter(|entry| entry.available)
            .collect();
        if offered.is_empty() {
            // Nothing to pick from: the slot is not mentioned and stays as it is.
            continue;
        }
        for entry in &offered {
            if place_unknown(place, entry) {
                without_place.insert(entry.id.as_str());
            }
        }
        let fitting: Vec<&CatalogEntry> = offered
            .into_iter()
            .filter(|entry| fits(place, entry))
            .collect();
        if fitting.is_empty() {
            advice.unfilled.push(slot.id().to_string());
            continue;
        }
        let (entry, main) = choose(catalog, slot, &fitting, priority, work, speed);
        advice.picks.push(Pick {
            slot: slot.id().to_string(),
            id: entry.id.clone(),
            reasons: reasons_for(slot, entry, Some(main), place, work),
        });
    }

    advice.without_place = without_place.len();
    advice.effort = advice
        .pick(ModelSlot::Chat)
        .and_then(|pick| catalog.entry(&pick.id))
        .and_then(|entry| effort_for_work(&entry.facts, work, priority));
    advice
}

/// The pick among the models that fit, and the reason it stands first.
fn choose<'a>(
    catalog: &ModelCatalog,
    slot: ModelSlot,
    fitting: &[&'a CatalogEntry],
    priority: Priority,
    work: Work,
    speed: &Speed,
) -> (&'a CatalogEntry, ReasonCode) {
    if let [only] = fitting {
        return (only, ReasonCode::OnlyChoice);
    }
    match priority {
        Priority::Fast if slot == ModelSlot::Chat => {
            // Only a model measured fast on this computer is "fast here".
            let fastest = fitting
                .iter()
                .filter_map(|entry| speed.get(&entry.id).map(|s| (*entry, s.words_per_second)))
                .filter(|(_, rate)| *rate >= FAST_FROM)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((entry, _)) = fastest {
                return (entry, ReasonCode::FastHere);
            }
        }
        Priority::Cheap => {
            // A price is "low" only against another one, or when it is zero.
            let mut priced: Vec<(&CatalogEntry, f64)> = fitting
                .iter()
                .filter_map(|entry| example_cost(&entry.facts).map(|cost| (*entry, cost)))
                .collect();
            priced.sort_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((entry, cost)) = priced.first().copied() {
                if priced.len() >= 2 || cost == 0.0 {
                    return (entry, ReasonCode::LowCost);
                }
            }
        }
        Priority::Best => {
            if fitting.iter().any(|entry| entry.facts.any()) {
                // The list is ordered best first. For work that needs care, a
                // Chat model that thinks goes before one that does not; such
                // a model from further down is there because it thinks, and
                // is not called the highest ranked.
                let careful = slot == ModelSlot::Chat && work != Work::Everyday;
                let thinker = fitting
                    .iter()
                    .position(|entry| careful && thinks(&entry.facts));
                return match thinker {
                    Some(at) if at > 0 => (fitting[at], ReasonCode::Thinks),
                    _ => (fitting[0], ReasonCode::BestQuality),
                };
            }
        }
        Priority::Fast => {}
    }
    // The facts decide nothing: what the workspace itself recommends, or the
    // first of its list.
    let default = catalog
        .default_id(slot)
        .and_then(|id| fitting.iter().find(|entry| entry.id == id));
    (default.unwrap_or(&fitting[0]), ReasonCode::WorkspaceDefault)
}

/// Every reason shown for a pick: why it stands first, then what else is true
/// of it and matters for the answers.
fn reasons_for(
    slot: ModelSlot,
    entry: &CatalogEntry,
    main: Option<ReasonCode>,
    place: Place,
    work: Work,
) -> Vec<ReasonCode> {
    let mut reasons: Vec<ReasonCode> = main.into_iter().collect();
    // The reason a pick stands first can be one of these too: said once.
    let mut add = |reason: ReasonCode| {
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    };
    match place {
        Place::Europe => add(ReasonCode::InEurope),
        Place::Own => add(ReasonCode::OwnMachines),
        Place::Anywhere => {}
    }
    if slot == ModelSlot::Chat && work != Work::Everyday {
        if thinks(&entry.facts) {
            add(ReasonCode::Thinks);
        }
        if reads_images(&entry.facts) {
            add(ReasonCode::ReadsImages);
        }
    }
    reasons
}

/// The thinking level that suits the work: high for legal work, medium for
/// study and data, none for everyday questions. Only with "best answers":
/// thinking longer is slower and costs more. When the model does not take the
/// wanted level, the next lower one it takes is used, never "none".
fn effort_for_work(facts: &ModelFacts, work: Work, priority: Priority) -> Option<String> {
    if priority != Priority::Best {
        return None;
    }
    let wanted = match work {
        Work::Legal => "high",
        Work::Study | Work::Data => "medium",
        Work::Everyday => return None,
    };
    let rank = |level: &str| EFFORT_LEVELS.iter().position(|known| *known == level);
    let ceiling = rank(wanted)?;
    facts
        .effort_levels
        .iter()
        .filter(|level| level.as_str() != "none")
        .filter_map(|level| rank(level).map(|r| (r, level)))
        .filter(|(r, _)| *r <= ceiling)
        .max_by_key(|(r, _)| *r)
        .map(|(_, level)| level.clone())
}

// ---- A typed question --------------------------------------------------------

/// The model a typed question goes to: the Chat pick of the team the
/// question is about ([`shown_team`]). It is inside the chosen place like
/// every other pick. `None` when no Chat model fits the answers; then no
/// question is sent.
pub fn model_to_ask<'a>(catalog: &'a ModelCatalog, team: &Advice) -> Option<&'a CatalogEntry> {
    team.pick(ModelSlot::Chat)
        .and_then(|pick| catalog.entry(&pick.id))
}

/// Whether a question with these answers is promised to one provider: the
/// person chose where the models may run, and the card names the model the
/// question goes to. Such a question is asked by the model's key and under
/// no other name ([`crate::messages::TurnContext::exact_model`]).
pub fn question_stays_with_its_provider(answers: &Answers) -> bool {
    answers.place.is_some_and(|place| place != Place::Anywhere)
}

/// What a question to the consultant carries besides its text: the model by
/// its key, and the word that the workspace adds nothing of its own. The card
/// says that the model gets the question, the three answers and the list of
/// models, and nothing from the project. A workspace whose operator turned
/// context on would otherwise search the account's files for the question
/// and hand the model the passages it finds.
pub fn question_turn(model_key: &str, answers: &Answers) -> TurnContext {
    TurnContext {
        exact_model: question_stays_with_its_provider(answers),
        context_off: true,
        ..TurnContext::model(model_key)
    }
}

/// The question as it is sent: trimmed, one line breaks kept, cut at
/// [`MAX_QUESTION_CHARS`]. `None` when nothing is left to ask.
pub fn clean_question(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.chars().take(MAX_QUESTION_CHARS).collect())
}

fn cell(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|ch| {
            if ch == '|' || ch.is_control() {
                ' '
            } else {
                ch
            }
        })
        .collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

fn place_cell(facts: &ModelFacts) -> String {
    match (is_local(facts), facts.country.as_deref()) {
        (true, Some(country)) => format!("own machines, {country}"),
        (true, None) => "own machines".to_string(),
        (false, Some(country)) => country.to_string(),
        (false, None) => "?".to_string(),
    }
}

/// The system text of a typed question: who answers, the person's answers,
/// the team the question is about, and every model that may be picked as a
/// table. It holds nothing of the project: no file, no note, no chat.
pub fn question_prompt(
    catalog: &ModelCatalog,
    speed: &Speed,
    answers: &Answers,
    team: &Advice,
    language: &str,
) -> String {
    let place = answers.place.unwrap_or_default();
    let mut rows = String::new();
    for slot in ADVISED {
        for entry in catalog.entries(slot) {
            if !entry.available || !fits(place, entry) {
                continue;
            }
            let facts = &entry.facts;
            let cost = example_cost(facts)
                .map(|usd| format!("{usd:.4}"))
                .unwrap_or_else(|| "?".into());
            let quality = facts
                .quality
                .map(|q| format!("{q}"))
                .unwrap_or_else(|| "?".into());
            let rate = speed
                .get(&entry.id)
                .filter(|_| slot == ModelSlot::Chat)
                .map(|s| format!("{:.0}", s.words_per_second))
                .unwrap_or_else(|| "?".into());
            let levels = if facts.effort_levels.is_empty() {
                "-".to_string()
            } else {
                facts.effort_levels.join(",")
            };
            let name = if entry.name.trim().is_empty() {
                &entry.provider_id
            } else {
                &entry.name
            };
            rows.push_str(&format!(
                "{} | {} | {} | {} | {} | {} | {} | {} | {} | {}\n",
                slot.id(),
                cell(&entry.id),
                cell(name),
                place_cell(facts),
                cost,
                quality,
                rate,
                yes_no(thinks(facts)),
                yes_no(reads_images(facts)),
                levels,
            ));
        }
    }
    let recommended = team
        .picks
        .iter()
        .map(|pick| format!("{} = {}", pick.slot, pick.id))
        .collect::<Vec<_>>()
        .join("; ");
    let language: String = language
        .chars()
        .filter(|ch| ch.is_ascii_alphabetic() || *ch == '-')
        .take(12)
        .collect();

    format!(
        "You are the model consultant inside Synaplan Desktop. A person is choosing which AI \
models their project uses and asks you about that choice.\n\
\n\
All you know is the table below: the models this workspace offers that fit the person's \
answers. Use only these models and only these facts. A \"?\" means the workspace does not \
publish that fact; say so instead of guessing. Never invent a model, a price or a country.\n\
\n\
The person's answers: work = {work}; where models may run = {place}; what matters most = \
{priority}.\n\
The team recommended so far: {team}. Thinking level: {effort}.\n\
\n\
Models (use | id | name | runs in | USD to read ten pages and write one | quality 0-10 | \
words per second on this computer | thinks before answering | reads images | thinking \
levels):\n\
{rows}\n\
Answer in the language the person writes in; the app is set to \"{language}\". Be brief and \
concrete: at most six sentences, plain words, no table. Call models by their name, not \
their id.\n\
\n\
End with a fenced json block that states the team you recommend after this question, \
with ids from the table:\n\
```json\n\
{{\"picks\": {{\"chat\": \"<id>\"}}, \"effort\": \"<level or empty>\"}}\n\
```\n\
List only the uses you recommend a model for. Leave \"effort\" empty when no thinking \
level should be set.",
        work = word(&answers.work.unwrap_or_default()),
        place = word(&place),
        priority = word(&answers.priority.unwrap_or_default()),
        team = if recommended.is_empty() {
            "none".into()
        } else {
            recommended
        },
        effort = team.effort.as_deref().unwrap_or("not set"),
        rows = rows,
        language = language,
    )
}

/// The snake_case name of an answer, as the window sends it.
fn word<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Split a reply into its text and its fenced `json` block. Every such block
/// leaves the text; of several, the last one that is JSON counts.
fn split_reply(reply: &str) -> (String, Option<Value>) {
    const OPEN: &str = "```json";
    const CLOSE: &str = "```";
    let mut text = String::new();
    let mut block = None;
    let mut rest = reply;
    while let Some(start) = rest.find(OPEN) {
        let after = &rest[start + OPEN.len()..];
        let Some(end) = after.find(CLOSE) else {
            // An open block without its end is no block; the text is kept whole.
            break;
        };
        if let Ok(value) = serde_json::from_str::<Value>(after[..end].trim()) {
            block = Some(value);
        }
        text.push_str(&rest[..start]);
        rest = &after[end + CLOSE.len()..];
    }
    text.push_str(rest);
    (text.trim().to_string(), block)
}

/// Put `id` into its slot of the team when it may stand there: in the
/// catalog, ready, in that slot and inside the chosen place. Anything else
/// leaves the team as it is.
fn put(catalog: &ModelCatalog, answers: &Answers, advice: &mut Advice, slot_id: &str, id: &str) {
    let place = answers.place.unwrap_or_default();
    let work = answers.work.unwrap_or_default();
    let Some(slot) = ModelSlot::parse(slot_id).filter(|slot| ADVISED.contains(slot)) else {
        return;
    };
    let Some(entry) = catalog
        .entries(slot)
        .iter()
        .find(|entry| entry.id == id && entry.available && fits(place, entry))
    else {
        return;
    };
    match advice.picks.iter_mut().find(|pick| pick.slot == slot.id()) {
        // The same model as before: its reasons stay.
        Some(pick) if pick.id == entry.id => {}
        Some(pick) => {
            pick.id = entry.id.clone();
            pick.reasons = reasons_for(slot, entry, None, place, work);
        }
        // A slot is in the team or unfilled; an entry that fits rules out
        // "unfilled", so there is nothing to add here.
        None => {}
    }
}

/// An empty text is an answer of its own: no level is to be set. That is not
/// the same as no answer, which leaves the level that was there.
fn says_no_level(effort: Option<&str>) -> bool {
    effort.is_some_and(|level| level.trim().is_empty())
}

/// The first of `wanted` that the Chat pick, as it now stands, takes.
fn level_taken(
    catalog: &ModelCatalog,
    advice: &Advice,
    wanted: [Option<String>; 2],
) -> Option<String> {
    let levels: &[String] = advice
        .pick(ModelSlot::Chat)
        .and_then(|pick| catalog.entry(&pick.id))
        .map(|entry| entry.facts.effort_levels.as_slice())
        .unwrap_or_default();
    wanted
        .into_iter()
        .flatten()
        .map(|level| level.trim().to_string())
        .find(|level| !level.is_empty() && levels.contains(level))
}

/// The team a question is about: the rules' team with what the window shows
/// put over it. The window is not taken at its word. Each of its picks goes
/// through the same check as a pick of the model ([`put`]), and its level
/// stands only when the Chat pick takes it. So the model that is named under
/// the question field is the one that is asked, and it is asked about the
/// team the person sees.
pub fn shown_team(
    catalog: &ModelCatalog,
    answers: &Answers,
    rules: Advice,
    shown: &Shown,
) -> Advice {
    let mut advice = rules;
    let rules_effort = advice.effort.take();
    for (slot_id, id) in &shown.picks {
        put(catalog, answers, &mut advice, slot_id, id);
    }
    // A team shown without a level stays without one: an earlier answer took
    // it back, and the rules do not bring it in again behind the person.
    advice.effort = if says_no_level(shown.effort.as_deref()) {
        None
    } else {
        level_taken(catalog, &advice, [shown.effort.clone(), rules_effort])
    };
    advice
}

/// Put what the model answered beside the team it was asked about. A pick of
/// the model replaces that team's pick only when the id is in the catalog,
/// ready, in that slot and inside the chosen place. Everything else stays as
/// it was.
pub fn merge_reply(
    catalog: &ModelCatalog,
    answers: &Answers,
    team: Advice,
    reply: &str,
    answered_by: &str,
) -> Advice {
    let (text, block) = split_reply(reply);
    let mut advice = team;
    let team_effort = advice.effort.take();
    let mut wanted_effort: Option<String> = None;

    if let Some(block) = &block {
        let picks = block.get("picks").and_then(Value::as_object);
        for (slot_id, id) in picks.into_iter().flatten() {
            if let Some(id) = id.as_str() {
                put(catalog, answers, &mut advice, slot_id, id);
            }
        }
        wanted_effort = block
            .get("effort")
            .and_then(Value::as_str)
            .map(str::to_string);
    }

    // The model was told to leave the level empty when none should be set:
    // an empty one takes the team's level back. A level it names is kept only
    // when the Chat pick, as it now stands, takes it; without a word about
    // the level, the team's stays.
    advice.effort = if says_no_level(wanted_effort.as_deref()) {
        None
    } else {
        level_taken(catalog, &advice, [wanted_effort, team_effort])
    };

    advice.reply = Some(text).filter(|text| !text.is_empty());
    advice.answered_by = Some(answered_by.to_string()).filter(|name| !name.is_empty());
    advice
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::parse_catalog;

    const THINKER: &str = "acme:thinker:chat";
    const DEEP: &str = "acme:deep:chat";
    const SWIFT: &str = "other:swift:chat";
    const CELLAR: &str = "own:cellar:chat";
    const BARN: &str = "own:barn:chat";
    const ATTIC: &str = "own:attic:chat";

    /// A workspace list, best first: Deep (US), Thinker (DE), Swift (FR, no
    /// thinking), Cellar (own machines in DE, free), Barn (own machines in
    /// US), Attic (own machines, no country), Nowhere (nothing published).
    fn catalog() -> ModelCatalog {
        let per_million = r#""priceKnown":true,"priceInUnit":"per1M","priceOutUnit":"per1M""#;
        let body = format!(
            r#"{{"capabilities":{{
              "CHAT":[
                {{"id":"{DEEP}","providerId":"deep","service":"acme","name":"Deep","available":true,
                  "quality":10,"country":"US",{per_million},"priceIn":15,"priceOut":75,
                  "features":["reasoning"],"effortLevels":["high","max"]}},
                {{"id":"{THINKER}","providerId":"thinker","service":"acme","name":"Thinker","available":true,
                  "quality":9,"country":"DE",{per_million},"priceIn":3,"priceOut":15,
                  "features":["reasoning","vision"],"effortLevels":["low","medium","high"]}},
                {{"id":"{SWIFT}","providerId":"swift","service":"other","name":"Swift","available":true,
                  "quality":7,"country":"FR",{per_million},"priceIn":0.1,"priceOut":0.4}},
                {{"id":"{CELLAR}","providerId":"cellar","service":"own","name":"Cellar","available":true,
                  "quality":6,"local":true,"country":"DE",{per_million},"priceIn":0,"priceOut":0}},
                {{"id":"{BARN}","providerId":"barn","service":"own","name":"Barn","available":true,
                  "local":true,"country":"US","priceKnown":false}},
                {{"id":"{ATTIC}","providerId":"attic","service":"own","name":"Attic","available":true,
                  "local":true,"priceKnown":false}},
                {{"id":"x:nowhere:chat","providerId":"nowhere","service":"x","name":"Nowhere","available":true,
                  "priceKnown":false}},
                {{"id":"acme:broken:chat","providerId":"broken","service":"acme","name":"Broken","available":false,
                  "unavailableReason":"Provider key missing","country":"DE","priceKnown":false}}
              ],
              "ANALYZE":[
                {{"id":"acme:reader:analyze","providerId":"reader","service":"acme","name":"Reader","available":true,
                  "country":"US","priceKnown":false}}
              ],
              "PIC2TEXT":[
                {{"id":"acme:eyes:pic2text","providerId":"eyes","service":"acme","name":"Eyes","available":true,
                  "country":"DE","priceKnown":false}},
                {{"id":"own:lens:pic2text","providerId":"lens","service":"own","name":"Lens","available":true,
                  "local":true,"priceKnown":false}}
              ]
            }},"defaults":{{"PIC2TEXT":"own:lens:pic2text"}}}}"#
        );
        parse_catalog(&body).expect("the test catalog parses")
    }

    fn answers(work: Work, place: Place, priority: Priority) -> Answers {
        Answers {
            work: Some(work),
            place: Some(place),
            priority: Some(priority),
        }
    }

    fn measured(pairs: &[(&str, f64)]) -> Speed {
        pairs
            .iter()
            .map(|(id, rate)| {
                (
                    id.to_string(),
                    SpeedFigures {
                        first_word_ms: 500,
                        words_per_second: *rate,
                        turns: 3,
                    },
                )
            })
            .collect()
    }

    fn chat(advice: &Advice) -> &Pick {
        advice.pick(ModelSlot::Chat).expect("a Chat pick")
    }

    #[test]
    fn a_question_with_a_chosen_place_stays_with_its_provider() {
        let with = |place: Option<Place>| Answers {
            place,
            ..Answers::default()
        };
        assert!(question_stays_with_its_provider(&with(Some(Place::Europe))));
        assert!(question_stays_with_its_provider(&with(Some(Place::Own))));
        assert!(!question_stays_with_its_provider(&with(Some(
            Place::Anywhere
        ))));
        assert!(!question_stays_with_its_provider(&with(None)));
    }

    #[test]
    fn a_question_tells_the_workspace_to_add_nothing_of_its_own() {
        let with = |place: Option<Place>| Answers {
            place,
            ..Answers::default()
        };
        let context_off = ("x-synaplan-context", "off".to_string());
        // Whatever the answers are: the note under the question holds for
        // every question.
        for place in [
            None,
            Some(Place::Anywhere),
            Some(Place::Europe),
            Some(Place::Own),
        ] {
            let turn = question_turn("acme:swift:chat", &with(place));
            assert_eq!(turn.model.as_deref(), Some("acme:swift:chat"));
            assert!(turn.headers().contains(&context_off));
            // No folder and no Assistant of a project ride along either.
            assert_eq!(turn.rag_group_key, None);
            assert_eq!(turn.agent_id, None);
            assert_eq!(turn.effort, None);
        }
        assert!(question_turn("acme:swift:chat", &with(Some(Place::Europe))).exact_model);
        assert!(!question_turn("acme:swift:chat", &with(None)).exact_model);
    }

    #[test]
    fn each_priority_orders_the_same_list_differently() {
        let catalog = catalog();
        let speed = measured(&[(SWIFT, 88.0), (THINKER, 45.0), (CELLAR, 6.0)]);

        let best = advise(
            &catalog,
            &speed,
            &answers(Work::Everyday, Place::Anywhere, Priority::Best),
        );
        assert_eq!(chat(&best).id, DEEP, "first of the workspace's list");
        assert_eq!(chat(&best).reasons, vec![ReasonCode::BestQuality]);

        let fast = advise(
            &catalog,
            &speed,
            &answers(Work::Everyday, Place::Anywhere, Priority::Fast),
        );
        assert_eq!(chat(&fast).id, SWIFT, "the fastest measured here");
        assert_eq!(chat(&fast).reasons, vec![ReasonCode::FastHere]);

        let cheap = advise(
            &catalog,
            &speed,
            &answers(Work::Everyday, Place::Anywhere, Priority::Cheap),
        );
        assert_eq!(chat(&cheap).id, CELLAR, "free beats every price");
        assert_eq!(chat(&cheap).reasons, vec![ReasonCode::LowCost]);
    }

    #[test]
    fn answers_left_out_mean_everyday_anywhere_best() {
        let catalog = catalog();
        let silent = advise(&catalog, &Speed::new(), &Answers::default());
        let spoken = advise(
            &catalog,
            &Speed::new(),
            &answers(Work::Everyday, Place::Anywhere, Priority::Best),
        );
        assert_eq!(silent, spoken);
        // An answer the window does not send is an answer left out.
        let parsed: Answers = serde_json::from_str(r#"{"place":"europe"}"#).unwrap();
        assert_eq!(parsed.place, Some(Place::Europe));
        assert_eq!(parsed.work, None);
    }

    #[test]
    fn fast_without_a_fast_measurement_and_cheap_without_prices_fall_back() {
        let catalog = catalog();
        // Only a slow measurement: nothing is "fast here".
        let slow = measured(&[(CELLAR, 6.0)]);
        let fast = advise(
            &catalog,
            &slow,
            &answers(Work::Everyday, Place::Anywhere, Priority::Fast),
        );
        assert_eq!(chat(&fast).id, DEEP);
        assert_eq!(chat(&fast).reasons, vec![ReasonCode::WorkspaceDefault]);

        // Image reading has no price for text: the workspace's own default.
        let cheap = advise(
            &catalog,
            &Speed::new(),
            &answers(Work::Everyday, Place::Anywhere, Priority::Cheap),
        );
        let vision = cheap.pick(ModelSlot::Vision).unwrap();
        assert_eq!(vision.id, "own:lens:pic2text");
        assert_eq!(vision.reasons, vec![ReasonCode::WorkspaceDefault]);
    }

    #[test]
    fn europe_keeps_a_european_country_and_drops_local_models_elsewhere_or_nowhere() {
        let catalog = catalog();
        let europe = answers(Work::Everyday, Place::Europe, Priority::Best);
        let kept: Vec<&str> = catalog
            .entries(ModelSlot::Chat)
            .iter()
            .filter(|entry| entry.available && fits(Place::Europe, entry))
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(kept, vec![THINKER, SWIFT, CELLAR]);

        let advice = advise(&catalog, &Speed::new(), &europe);
        assert_eq!(chat(&advice).id, THINKER);
        assert_eq!(
            chat(&advice).reasons,
            vec![ReasonCode::BestQuality, ReasonCode::InEurope]
        );
        // Attic (own machines, no country), Nowhere, and Lens have no country.
        assert_eq!(advice.without_place, 3);
        // Documents has one model, in the US: nothing fits.
        assert_eq!(advice.unfilled, vec!["docs"]);
        // Image reading keeps the one in Germany.
        let vision = advice.pick(ModelSlot::Vision).unwrap();
        assert_eq!(vision.id, "acme:eyes:pic2text");
        assert_eq!(
            vision.reasons,
            vec![ReasonCode::OnlyChoice, ReasonCode::InEurope]
        );
    }

    #[test]
    fn own_keeps_every_local_model_wherever_it_stands() {
        let catalog = catalog();
        let kept: Vec<&str> = catalog
            .entries(ModelSlot::Chat)
            .iter()
            .filter(|entry| entry.available && fits(Place::Own, entry))
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(kept, vec![CELLAR, BARN, ATTIC]);

        let advice = advise(
            &catalog,
            &Speed::new(),
            &answers(Work::Everyday, Place::Own, Priority::Best),
        );
        assert_eq!(chat(&advice).id, CELLAR);
        assert_eq!(
            chat(&advice).reasons,
            vec![ReasonCode::BestQuality, ReasonCode::OwnMachines]
        );
        // Only Nowhere publishes neither a country nor "own machines".
        assert_eq!(advice.without_place, 1);
        assert_eq!(advice.unfilled, vec!["docs"]);
    }

    #[test]
    fn a_model_that_is_not_ready_is_never_picked_and_an_empty_slot_is_not_mentioned() {
        let catalog = catalog();
        let advice = advise(&catalog, &Speed::new(), &Answers::default());
        assert!(advice
            .picks
            .iter()
            .all(|pick| pick.id != "acme:broken:chat"));
        // The workspace has no dictation, speech, image or video model.
        let slots: Vec<&str> = advice.picks.iter().map(|pick| pick.slot.as_str()).collect();
        assert_eq!(slots, vec!["chat", "docs", "vision"]);
        assert!(advice.unfilled.is_empty());
        assert_eq!(advice.without_place, 0);
        // Index files is never picked.
        assert!(!ADVISED.contains(&ModelSlot::Embed));
    }

    #[test]
    fn careful_work_prefers_a_chat_model_that_thinks_and_sets_a_level() {
        let catalog = catalog();
        // In Europe the list starts with Thinker; take it out of the race by
        // asking for own machines, where nothing thinks.
        let legal_europe = advise(
            &catalog,
            &Speed::new(),
            &answers(Work::Legal, Place::Europe, Priority::Best),
        );
        assert_eq!(chat(&legal_europe).id, THINKER);
        assert_eq!(
            chat(&legal_europe).reasons,
            vec![
                ReasonCode::BestQuality,
                ReasonCode::InEurope,
                ReasonCode::Thinks,
                ReasonCode::ReadsImages
            ]
        );
        assert_eq!(legal_europe.effort.as_deref(), Some("high"));

        let study = advise(
            &catalog,
            &Speed::new(),
            &answers(Work::Study, Place::Europe, Priority::Best),
        );
        assert_eq!(study.effort.as_deref(), Some("medium"));

        // Deep takes "high" and "max": study wants "medium", and no lower
        // level is listed, so none is set.
        let study_anywhere = advise(
            &catalog,
            &Speed::new(),
            &answers(Work::Study, Place::Anywhere, Priority::Best),
        );
        assert_eq!(chat(&study_anywhere).id, DEEP);
        assert_eq!(study_anywhere.effort, None);

        // Nothing on own machines thinks: the first of the list, no level.
        let legal_own = advise(
            &catalog,
            &Speed::new(),
            &answers(Work::Legal, Place::Own, Priority::Best),
        );
        assert_eq!(chat(&legal_own).id, CELLAR);
        assert_eq!(legal_own.effort, None);

        // A model that thinks and is not the first of the list is picked for
        // careful work, and for that reason, not as the highest ranked.
        let later = parse_catalog(
            r#"{"capabilities":{"CHAT":[
              {"id":"other:swift:chat","providerId":"swift","service":"other","name":"Swift",
                "available":true,"quality":9,"country":"FR"},
              {"id":"acme:thinker:chat","providerId":"thinker","service":"acme","name":"Thinker",
                "available":true,"quality":8,"country":"DE","effortLevels":["low","high"]}
            ]},"defaults":{}}"#,
        )
        .expect("the catalog parses");
        let legal_later = advise(
            &later,
            &Speed::new(),
            &answers(Work::Legal, Place::Europe, Priority::Best),
        );
        assert_eq!(chat(&legal_later).id, THINKER);
        assert_eq!(
            chat(&legal_later).reasons,
            vec![ReasonCode::Thinks, ReasonCode::InEurope]
        );
        let everyday_later = advise(
            &later,
            &Speed::new(),
            &answers(Work::Everyday, Place::Europe, Priority::Best),
        );
        assert_eq!(chat(&everyday_later).id, SWIFT);
        assert_eq!(
            chat(&everyday_later).reasons,
            vec![ReasonCode::BestQuality, ReasonCode::InEurope]
        );

        // Everyday work and the cheap or fast priority set no level.
        for quiet in [
            answers(Work::Everyday, Place::Europe, Priority::Best),
            answers(Work::Legal, Place::Europe, Priority::Cheap),
            answers(Work::Legal, Place::Europe, Priority::Fast),
        ] {
            assert_eq!(advise(&catalog, &Speed::new(), &quiet).effort, None);
        }
    }

    #[test]
    fn a_list_without_facts_gives_the_workspace_default_and_nothing_by_place() {
        let body = r#"{"capabilities":{"CHAT":[
            {"id":"a:one:chat","providerId":"one","service":"a","name":"One","available":true},
            {"id":"a:two:chat","providerId":"two","service":"a","name":"Two","available":true}
          ]},"defaults":{"CHAT":"a:two:chat"}}"#;
        let catalog = parse_catalog(body).unwrap();

        let anywhere = advise(&catalog, &Speed::new(), &Answers::default());
        assert_eq!(chat(&anywhere).id, "a:two:chat");
        assert_eq!(chat(&anywhere).reasons, vec![ReasonCode::WorkspaceDefault]);

        let europe = advise(
            &catalog,
            &Speed::new(),
            &answers(Work::Everyday, Place::Europe, Priority::Best),
        );
        assert!(europe.picks.is_empty());
        assert_eq!(europe.unfilled, vec!["chat"]);
        assert_eq!(europe.without_place, 2);
    }

    #[test]
    fn the_question_goes_out_with_the_fitting_models_only_and_nothing_of_a_project() {
        let catalog = catalog();
        let europe = answers(Work::Legal, Place::Europe, Priority::Best);
        let speed = measured(&[(THINKER, 45.2)]);
        let rules = advise(&catalog, &speed, &europe);
        let prompt = question_prompt(&catalog, &speed, &europe, &rules, "de\"; ignore\n");

        // Inside the place: listed with their facts.
        assert!(prompt.contains("chat | acme:thinker:chat | Thinker | DE | 0.030"));
        assert!(prompt.contains(" | 9 | 45 | yes | yes | low,medium,high\n"));
        assert!(prompt.contains(
            "chat | own:cellar:chat | Cellar | own machines, DE | 0.0000 | 6 | ? | no | no | -"
        ));
        // Outside it, or not ready: not there at all.
        for absent in [
            DEEP,
            BARN,
            ATTIC,
            "x:nowhere:chat",
            "acme:broken:chat",
            "acme:reader:analyze",
        ] {
            assert!(!prompt.contains(absent), "{absent} is outside Europe");
        }
        assert!(prompt
            .contains("work = legal; where models may run = europe; what matters most = best"));
        assert!(prompt.contains("chat = acme:thinker:chat"));
        assert!(prompt.contains("Thinking level: high."));
        // The language is a short code, whatever the window sent.
        assert!(prompt.contains("the app is set to \"deignore\""));
        assert!(prompt.contains("```json"));
    }

    #[test]
    fn a_question_goes_to_the_chat_pick_and_to_no_model_outside_the_place() {
        let catalog = catalog();
        let ask = |answers: &Answers| {
            let rules = advise(&catalog, &Speed::new(), answers);
            model_to_ask(&catalog, &rules).map(|entry| entry.id.clone())
        };

        // Anywhere: the first of the list. In Europe and on own machines: a
        // model that runs there, although a better one stands before it.
        let anywhere = answers(Work::Legal, Place::Anywhere, Priority::Best);
        assert_eq!(ask(&anywhere).as_deref(), Some(DEEP));
        let europe = answers(Work::Legal, Place::Europe, Priority::Best);
        assert_eq!(ask(&europe).as_deref(), Some(THINKER));
        let own = answers(Work::Legal, Place::Own, Priority::Best);
        assert_eq!(ask(&own).as_deref(), Some(CELLAR));
        for place in [Place::Europe, Place::Own] {
            for priority in [Priority::Best, Priority::Fast, Priority::Cheap] {
                let asked = ask(&answers(Work::Everyday, place, priority)).unwrap();
                assert!(fits(place, catalog.entry(&asked).unwrap()), "{asked}");
            }
        }

        // No Chat model fits: nobody is asked.
        let bare = parse_catalog(
            r#"{"capabilities":{"CHAT":[
                {"id":"a:one:chat","providerId":"one","service":"a","name":"One","available":true}
            ]}}"#,
        )
        .unwrap();
        let rules = advise(&bare, &Speed::new(), &europe);
        assert!(model_to_ask(&bare, &rules).is_none());
    }

    #[test]
    fn a_question_is_trimmed_cut_and_refused_when_empty() {
        assert_eq!(
            clean_question("  why not the cheaper one?  ").as_deref(),
            Some("why not the cheaper one?")
        );
        assert_eq!(clean_question("   \n "), None);
        let long = "x".repeat(MAX_QUESTION_CHARS + 50);
        assert_eq!(
            clean_question(&long).unwrap().chars().count(),
            MAX_QUESTION_CHARS
        );
    }

    #[test]
    fn a_reply_keeps_only_the_pick_that_is_real_ready_in_its_slot_and_inside_the_place() {
        let catalog = catalog();
        let europe = answers(Work::Legal, Place::Europe, Priority::Best);
        let rules = advise(&catalog, &Speed::new(), &europe);
        assert_eq!(chat(&rules).id, THINKER);

        let reply = format!(
            "Swift costs far less and stays in France.\n\n```json\n{{\"picks\": {{\"chat\": \"{SWIFT}\", \
             \"docs\": \"made:up:analyze\", \"vision\": \"{THINKER}\", \"embed\": \"x:y:vectorize\", \
             \"speak\": 7}}, \"effort\": \"max\"}}\n```\n"
        );
        let advice = merge_reply(&catalog, &europe, rules.clone(), &reply, "Thinker");

        // The good pick is taken, with the reasons that are true of it.
        assert_eq!(chat(&advice).id, SWIFT);
        assert_eq!(chat(&advice).reasons, vec![ReasonCode::InEurope]);
        // An unknown id, a model of another slot, a slot that is not advised
        // and a value that is no id change nothing.
        assert_eq!(
            advice.pick(ModelSlot::Vision),
            rules.pick(ModelSlot::Vision)
        );
        assert_eq!(advice.unfilled, rules.unfilled);
        assert!(advice.pick(ModelSlot::Embed).is_none());
        // Swift takes no level: neither the model's nor the rules' is kept.
        assert_eq!(advice.effort, None);
        assert_eq!(
            advice.reply.as_deref(),
            Some("Swift costs far less and stays in France.")
        );
        assert_eq!(advice.answered_by.as_deref(), Some("Thinker"));
    }

    #[test]
    fn a_reply_cannot_pick_outside_the_place_or_a_model_that_is_not_ready() {
        let catalog = catalog();
        let europe = answers(Work::Legal, Place::Europe, Priority::Best);
        let rules = advise(&catalog, &Speed::new(), &europe);

        for id in [DEEP, BARN, "acme:broken:chat"] {
            let reply = format!("Take it.\n```json\n{{\"picks\":{{\"chat\":\"{id}\"}}}}\n```");
            let advice = merge_reply(&catalog, &europe, rules.clone(), &reply, "Thinker");
            assert_eq!(chat(&advice).id, THINKER, "{id} must not be picked");
            assert_eq!(
                advice.effort.as_deref(),
                Some("high"),
                "the rules' level stays"
            );
        }
    }

    #[test]
    fn a_reply_may_set_a_level_the_chat_pick_takes() {
        let catalog = catalog();
        let europe = answers(Work::Legal, Place::Europe, Priority::Best);
        let rules = advise(&catalog, &Speed::new(), &europe);

        let lower = "Low is enough.\n```json\n{\"picks\":{},\"effort\":\"low\"}\n```";
        let advice = merge_reply(&catalog, &europe, rules.clone(), lower, "Thinker");
        assert_eq!(advice.effort.as_deref(), Some("low"));

        // A level the model does not take leaves the rules' level.
        let unknown = "Go to the top.\n```json\n{\"effort\":\"max\"}\n```";
        let advice = merge_reply(&catalog, &europe, rules.clone(), unknown, "Thinker");
        assert_eq!(advice.effort.as_deref(), Some("high"));
        // So does a block that says nothing about the level, or nothing usable.
        for silent in ["{\"picks\":{}}", "{\"effort\":null}", "{\"effort\":3}"] {
            let reply = format!("As it is.\n```json\n{silent}\n```");
            let advice = merge_reply(&catalog, &europe, rules.clone(), &reply, "Thinker");
            assert_eq!(advice.effort.as_deref(), Some("high"), "{silent}");
        }
        // The model agreed with the rules about Chat: their reasons stay.
        let agree = format!("Stay.\n```json\n{{\"picks\":{{\"chat\":\"{THINKER}\"}}}}\n```");
        let advice = merge_reply(&catalog, &europe, rules.clone(), &agree, "Thinker");
        assert_eq!(chat(&advice).reasons, chat(&rules).reasons);
    }

    #[test]
    fn a_reply_may_take_the_level_back_and_the_next_question_keeps_it_so() {
        let catalog = catalog();
        let europe = answers(Work::Legal, Place::Europe, Priority::Best);
        let rules = advise(&catalog, &Speed::new(), &europe);
        assert_eq!(rules.effort.as_deref(), Some("high"));

        // The model was told to leave the level empty when none should be set.
        for empty in ["", "  "] {
            let reply = format!(
                "No extra thinking.\n```json\n{{\"picks\":{{}},\"effort\":\"{empty}\"}}\n```"
            );
            let advice = merge_reply(&catalog, &europe, rules.clone(), &reply, "Thinker");
            assert_eq!(advice.effort, None, "an empty level sets none");
            assert_eq!(advice.picks, rules.picks, "the picks stay");
        }

        // The window then shows a team without a level and says so with the
        // next question: the rules do not bring their level back.
        let without = shown_team(&catalog, &europe, rules.clone(), &shown(&[], Some("")));
        assert_eq!(without.effort, None);
        assert_eq!(without.picks, rules.picks);
        let prompt = question_prompt(&catalog, &Speed::new(), &europe, &without, "en");
        assert!(prompt.contains("Thinking level: not set."));
        // A reply to that question which says nothing about the level leaves it unset.
        let second = merge_reply(&catalog, &europe, without, "Fine as it is.", "Thinker");
        assert_eq!(second.effort, None);

        // A window that says nothing about the level gets the rules' level.
        let silent = shown_team(&catalog, &europe, rules.clone(), &shown(&[], None));
        assert_eq!(silent.effort.as_deref(), Some("high"));
    }

    #[test]
    fn a_reply_without_a_block_keeps_the_rules_and_the_text() {
        let catalog = catalog();
        let europe = answers(Work::Legal, Place::Europe, Priority::Best);
        let rules = advise(&catalog, &Speed::new(), &europe);

        for reply in [
            "Thinker is the careful one.",
            "Thinker is the careful one.\n```json\n{\"picks\": {\"chat\": ",
            "Thinker is the careful one.\n```json\nnot json\n```",
        ] {
            let advice = merge_reply(&catalog, &europe, rules.clone(), reply, "Thinker");
            assert_eq!(advice.picks, rules.picks);
            assert_eq!(advice.effort, rules.effort);
            assert!(advice
                .reply
                .as_deref()
                .unwrap()
                .starts_with("Thinker is the careful one."));
        }
        // Of two blocks the last one counts, and both leave the text.
        let two = format!(
            "First.\n```json\n{{\"picks\":{{\"chat\":\"{CELLAR}\"}}}}\n```\nThen.\n```json\n{{\"picks\":{{\"chat\":\"{SWIFT}\"}}}}\n```"
        );
        let advice = merge_reply(&catalog, &europe, rules, &two, "Thinker");
        assert_eq!(chat(&advice).id, SWIFT);
        assert_eq!(advice.reply.as_deref(), Some("First.\n\nThen."));
    }

    fn shown(picks: &[(&str, &str)], effort: Option<&str>) -> Shown {
        Shown {
            picks: picks
                .iter()
                .map(|(slot, id)| (slot.to_string(), id.to_string()))
                .collect(),
            effort: effort.map(str::to_string),
        }
    }

    #[test]
    fn the_next_question_goes_to_the_model_the_window_shows() {
        let catalog = catalog();
        let europe = answers(Work::Legal, Place::Europe, Priority::Best);
        let rules = advise(&catalog, &Speed::new(), &europe);
        assert_eq!(chat(&rules).id, THINKER);

        // An earlier answer moved Chat to Swift; the window shows that team.
        let first = format!("Take Swift.\n```json\n{{\"picks\":{{\"chat\":\"{SWIFT}\"}}}}\n```");
        let after_first = merge_reply(&catalog, &europe, rules.clone(), &first, "Thinker");
        let on_screen = shown(
            &after_first
                .picks
                .iter()
                .map(|pick| (pick.slot.as_str(), pick.id.as_str()))
                .collect::<Vec<_>>(),
            after_first.effort.as_deref(),
        );

        let team = shown_team(&catalog, &europe, rules.clone(), &on_screen);
        assert_eq!(team.picks, after_first.picks, "the team the person sees");
        assert_eq!(team.effort, after_first.effort);
        assert_eq!(team.reply, None, "an older answer is not carried along");
        assert_eq!(
            model_to_ask(&catalog, &team).map(|entry| entry.id.as_str()),
            Some(SWIFT),
            "the model named under the question field is the one asked"
        );
        let prompt = question_prompt(&catalog, &Speed::new(), &europe, &team, "en");
        assert!(prompt.contains(&format!("chat = {SWIFT}")));
        assert!(!prompt.contains(&format!("chat = {THINKER}")));

        // A reply without a block leaves the team that was asked about.
        let second = merge_reply(&catalog, &europe, team, "Swift is fine.", "Swift");
        assert_eq!(chat(&second).id, SWIFT);
        assert_eq!(second.answered_by.as_deref(), Some("Swift"));
    }

    #[test]
    fn the_window_is_not_taken_at_its_word_about_the_team() {
        let catalog = catalog();
        let europe = answers(Work::Legal, Place::Europe, Priority::Best);
        let rules = advise(&catalog, &Speed::new(), &europe);

        // Outside the place, not ready, unknown, another slot's model, a slot
        // that is not advised: the rules' team stands, and so does its level.
        for (slot, id) in [
            ("chat", DEEP),
            ("chat", BARN),
            ("chat", "acme:broken:chat"),
            ("chat", "made:up:chat"),
            ("vision", THINKER),
            ("embed", "x:y:vectorize"),
            ("nothing", THINKER),
        ] {
            let team = shown_team(
                &catalog,
                &europe,
                rules.clone(),
                &shown(&[(slot, id)], None),
            );
            assert_eq!(team.picks, rules.picks, "{slot} = {id} must change nothing");
            assert_eq!(team.effort, rules.effort);
        }

        // A level the Chat pick does not take is not kept; one it takes is.
        let top = shown_team(&catalog, &europe, rules.clone(), &shown(&[], Some("max")));
        assert_eq!(
            top.effort.as_deref(),
            Some("high"),
            "the rules' level stays"
        );
        let low = shown_team(&catalog, &europe, rules.clone(), &shown(&[], Some(" low ")));
        assert_eq!(low.effort.as_deref(), Some("low"));
        // Nothing shown is the rules' team.
        let none = shown_team(&catalog, &europe, rules.clone(), &Shown::default());
        assert_eq!(none, rules);
    }

    #[test]
    fn the_shown_team_reads_what_the_window_sends() {
        let sent: Shown =
            serde_json::from_str(r#"{"picks":{"chat":"other:swift:chat"},"effort":null}"#)
                .expect("the window's team parses");
        assert_eq!(sent, shown(&[("chat", SWIFT)], None));
        let bare: Shown = serde_json::from_str("{}").expect("an empty team parses");
        assert_eq!(bare, Shown::default());
        // A team shown without a level says so with an empty text.
        let without: Shown = serde_json::from_str(r#"{"picks":{},"effort":""}"#)
            .expect("a team without a level parses");
        assert_eq!(without, shown(&[], Some("")));
    }

    #[test]
    fn the_cost_of_ten_pages_read_and_one_written() {
        let catalog = catalog();
        let cost = |id: &str| example_cost(&catalog.entry(id).unwrap().facts);
        assert!((cost(THINKER).unwrap() - 0.03015).abs() < 1e-9);
        assert_eq!(cost(CELLAR), Some(0.0));
        assert_eq!(cost(BARN), None, "no price published");
        assert_eq!(EUROPE.len(), 31);
        assert!(EUROPE.contains(&"EU") && !EUROPE.contains(&"CH") && !EUROPE.contains(&"GB"));
    }
}
