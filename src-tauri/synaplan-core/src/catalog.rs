//! The model catalog behind "This project's models" (`GET /v1/models/catalog`).
//!
//! The workspace tells the desktop which models exist per use (chat, dictation,
//! index files, …) together with their provider and whether they are ready.
//! Each entry's `id` is the stable catalog key `service:providerId:tag`; the UI
//! shows the provider id. When the workspace does not offer the catalog yet
//! (404), the desktop keeps the persisted picks and says so — it never builds a
//! fake catalog. Two narrow, labelled fallbacks exist for the slots a user needs
//! before the catalog ships: `/v1/audio/models` for dictation (it carries the
//! tag, so a real catalog key can be formed) and the flat `/v1/models` list for
//! chat (bare provider ids, remembered as legacy picks and rebound later).

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::http;
use crate::projects::{
    is_catalog_key, ModelSlot, Project, ProjectError, ProjectModels, ProjectPatch, ProjectStore,
};

/// The thinking levels a workspace may list for a model, cheapest first.
pub const EFFORT_LEVELS: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

/// The highest quality figure a workspace sends.
const QUALITY_MAX: f64 = 10.0;

/// What the workspace publishes about a model beyond its name: where it runs,
/// what it costs, how it thinks. Every field is optional. An older workspace
/// sends none of them, and a value this app cannot read counts as not sent:
/// one odd fact must never cost the person the whole model list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFacts {
    /// The catalog's one-line description, in English.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub description: Option<String>,
    /// The catalog's quality figure, 0 to 10.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub quality: Option<f64>,
    /// `Some(false)`: the workspace says it has no published price.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub price_known: Option<bool>,
    /// USD per [`Self::price_in_unit`].
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub price_in: Option<f64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub price_out: Option<f64>,
    /// `per1M` is one million tokens; a model that is not text has another unit.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub price_in_unit: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub price_out_unit: Option<String>,
    /// ISO 3166-1 alpha-2 in upper case, or `EU`: where the data is processed.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub country: Option<String>,
    /// `Some(true)`: the model runs on the workspace operator's own machines.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub local: Option<bool>,
    /// The catalog's feature names (`reasoning`, `vision`, `tool_use`, …).
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub features: Vec<String>,
    /// Tokens in and out together.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub context_window: Option<u64>,
    /// Thinking levels a turn may ask for, cheapest first. Empty: none can be set.
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub effort_levels: Vec<String>,
    /// The level a turn runs at when it names none, where the gateway chooses it.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub effort_default: Option<String>,
}

/// A fact of the wrong type is a fact that was not sent.
fn lenient<'de, D, T>(de: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let value = serde_json::Value::deserialize(de)?;
    Ok(serde_json::from_value(value).ok())
}

/// The names of a list, without anything in it that is not a name.
fn lenient_list<'de, D>(de: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(de)?;
    Ok(match value {
        serde_json::Value::Array(items) => items
            .into_iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    })
}

impl ModelFacts {
    /// Keep only what the contract allows: a country is two letters or `EU`,
    /// a level is one of [`EFFORT_LEVELS`], a quality lies between 0 and 10,
    /// a price is not negative. Everything else becomes "not sent".
    fn cleaned(mut self) -> Self {
        self.description = self
            .description
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty());
        self.quality = self
            .quality
            .filter(|q| q.is_finite() && (0.0..=QUALITY_MAX).contains(q));
        self.price_in = self.price_in.filter(|p| p.is_finite() && *p >= 0.0);
        self.price_out = self.price_out.filter(|p| p.is_finite() && *p >= 0.0);
        self.country = self
            .country
            .map(|c| c.trim().to_ascii_uppercase())
            .filter(|c| c.len() == 2 && c.chars().all(|ch| ch.is_ascii_uppercase()));
        self.features = self
            .features
            .into_iter()
            .map(|f| f.trim().to_ascii_lowercase())
            .filter(|f| !f.is_empty())
            .collect();
        let mut levels: Vec<String> = Vec::new();
        for level in self.effort_levels {
            let level = level.trim().to_ascii_lowercase();
            if EFFORT_LEVELS.contains(&level.as_str()) && !levels.contains(&level) {
                levels.push(level);
            }
        }
        self.effort_default = self
            .effort_default
            .map(|level| level.trim().to_ascii_lowercase())
            .filter(|level| levels.contains(level));
        self.effort_levels = levels;
        self
    }

    /// `true` when the workspace said anything at all about this model.
    pub fn any(&self) -> bool {
        *self != Self::default()
    }
}

/// One selectable model as the workspace advertises it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    /// Catalog key `service:providerId:tag`, or a bare provider id when the
    /// entry came from the flat `/v1/models` fallback.
    pub id: String,
    pub provider_id: String,
    pub service: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_true")]
    pub available: bool,
    #[serde(default)]
    pub unavailable_reason: Option<String>,
    /// `meta.max_output` when the catalog sends it. Absent means unknown.
    #[serde(default)]
    pub max_output: Option<u32>,
    /// Place, price, quality, thinking levels — when the workspace sends them.
    #[serde(flatten)]
    pub facts: ModelFacts,
}

fn default_true() -> bool {
    true
}

/// Where a slot's entries came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotSource {
    /// `GET /v1/models/catalog` — the source of truth.
    Catalog,
    /// `GET /v1/audio/models` — dictation models with a real catalog key.
    AudioModels,
    /// `GET /v1/models` — flat chat list; bare ids, no availability.
    FlatModels,
    /// Nothing reachable; the slot shows only the persisted pick.
    None,
}

/// The eight slots with their entries and provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCatalog {
    /// Keyed by UI slot id (`chat`, `voice`, …). Every slot is present.
    pub slots: BTreeMap<String, Vec<CatalogEntry>>,
    /// Provenance per slot id. `catalog` for all eight when the route exists.
    pub sources: BTreeMap<String, SlotSource>,
    /// `true` when the workspace does not offer `/v1/models/catalog` yet.
    pub catalog_missing: bool,
    /// Workspace DEFAULTMODEL catalog keys, keyed by capability (`VECTORIZE`, …).
    /// Absent when the workspace is older than the `defaults` field.
    #[serde(default)]
    pub defaults: BTreeMap<String, String>,
}

impl ModelCatalog {
    fn empty(source: SlotSource) -> Self {
        let mut slots = BTreeMap::new();
        let mut sources = BTreeMap::new();
        for slot in ModelSlot::ALL {
            slots.insert(slot.id().to_string(), Vec::new());
            sources.insert(slot.id().to_string(), source);
        }
        Self {
            slots,
            sources,
            catalog_missing: false,
            defaults: BTreeMap::new(),
        }
    }

    /// Output budget advertised for this catalog id, when the row carries one.
    pub fn max_output_for(&self, id: &str) -> Option<u32> {
        self.slots
            .values()
            .flatten()
            .find(|entry| entry.id == id)
            .and_then(|entry| entry.max_output)
    }

    /// The entry with this catalog id, in whichever slot it is listed.
    pub fn entry(&self, id: &str) -> Option<&CatalogEntry> {
        self.slots.values().flatten().find(|entry| entry.id == id)
    }

    /// The provider's id of the model with this key, when the id says as much
    /// as the key: the key is on the list, and no other provider is listed
    /// with the same id. Two providers can offer one model under one id, and
    /// a request that names only the id is answered by either.
    pub fn bare_id_of(&self, key: &str) -> Option<String> {
        let entry = self.entry(key)?;
        let id = entry.provider_id.trim();
        if id.is_empty() {
            return None;
        }
        let one_provider = self.slots.values().flatten().all(|other| {
            !other.provider_id.trim().eq_ignore_ascii_case(id)
                || other.service.eq_ignore_ascii_case(&entry.service)
        });
        one_provider.then(|| id.to_string())
    }

    /// The thinking level a turn with this model may send: `wanted` when the
    /// workspace lists it for the model, and nothing otherwise. A level the
    /// catalog does not list is never sent.
    pub fn effort_for(&self, model_id: &str, wanted: Option<&str>) -> Option<String> {
        let wanted = wanted.map(str::trim).filter(|level| !level.is_empty())?;
        let entry = self.entry(model_id)?;
        entry
            .facts
            .effort_levels
            .iter()
            .find(|level| level.as_str() == wanted)
            .cloned()
    }

    pub fn entries(&self, slot: ModelSlot) -> &[CatalogEntry] {
        self.slots.get(slot.id()).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The workspace DEFAULTMODEL key for this slot, when the catalog sent one.
    pub fn default_id(&self, slot: ModelSlot) -> Option<&str> {
        self.defaults
            .get(slot.capability())
            .map(String::as_str)
            .filter(|id| is_catalog_key(id))
    }

    fn set(&mut self, slot: ModelSlot, entries: Vec<CatalogEntry>, source: SlotSource) {
        self.slots.insert(slot.id().to_string(), entries);
        self.sources.insert(slot.id().to_string(), source);
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CatalogError {
    #[error("This computer was disconnected. Pair again.")]
    Unauthorized,
    #[error("Could not reach Synaplan. Check your connection.")]
    Network,
    #[error("The model list could not be read: {0}")]
    Malformed(String),
    #[error("{0}")]
    Server(String),
}

impl CatalogError {
    pub fn code(&self) -> &'static str {
        match self {
            CatalogError::Unauthorized => "unauthorized",
            CatalogError::Network => "network",
            CatalogError::Malformed(_) => "catalog_malformed",
            CatalogError::Server(_) => "server",
        }
    }
}

#[derive(Debug, Deserialize)]
struct CatalogResponse {
    #[serde(default)]
    capabilities: BTreeMap<String, Vec<CatalogEntry>>,
    #[serde(default)]
    defaults: BTreeMap<String, String>,
}

/// Map the server's capability groups onto the eight UI slots. Groups the
/// desktop does not use are ignored; missing groups become empty slots.
pub fn parse_catalog(body: &str) -> Result<ModelCatalog, CatalogError> {
    let parsed: CatalogResponse =
        serde_json::from_str(body).map_err(|e| CatalogError::Malformed(e.to_string()))?;
    let mut catalog = ModelCatalog::empty(SlotSource::Catalog);
    for (capability, entries) in parsed.capabilities {
        if let Some(slot) = ModelSlot::from_capability(&capability) {
            let entries = entries
                .into_iter()
                .filter(|e| !e.id.is_empty())
                .map(|mut e| {
                    e.facts = e.facts.cleaned();
                    e
                })
                .collect::<Vec<_>>();
            catalog.set(slot, entries, SlotSource::Catalog);
        }
    }
    catalog.defaults = parsed
        .defaults
        .into_iter()
        .filter(|(capability, id)| {
            ModelSlot::from_capability(capability).is_some() && is_catalog_key(id)
        })
        .collect();
    Ok(catalog)
}

#[derive(Debug, Deserialize)]
struct ListResponse {
    #[serde(default)]
    data: Vec<ListEntry>,
}

#[derive(Debug, Deserialize)]
struct ListEntry {
    id: String,
    #[serde(default)]
    owned_by: String,
    #[serde(default)]
    tag: String,
}

/// `/v1/audio/models` entries carry `owned_by` and `tag`, so a real catalog
/// key can be formed: `owned_by:id:tag`.
pub fn parse_audio_models(body: &str) -> Result<Vec<CatalogEntry>, CatalogError> {
    let parsed: ListResponse =
        serde_json::from_str(body).map_err(|e| CatalogError::Malformed(e.to_string()))?;
    Ok(parsed
        .data
        .into_iter()
        .filter(|m| !m.id.is_empty() && !m.owned_by.is_empty() && !m.tag.is_empty())
        .map(|m| {
            let service = m.owned_by.to_lowercase();
            let tag = m.tag.to_lowercase();
            CatalogEntry {
                id: format!("{service}:{}:{tag}", m.id),
                provider_id: m.id,
                service,
                name: String::new(),
                available: true,
                unavailable_reason: None,
                max_output: None,
                facts: ModelFacts::default(),
            }
        })
        .collect())
}

/// The flat `/v1/models` list has no tag: entries keep the bare provider id as
/// `id` and carry no availability. Ids that look like a chat model only —
/// embedding, speech and image models are hidden by the same heuristic the
/// old picker used.
pub fn parse_flat_models(body: &str) -> Result<Vec<CatalogEntry>, CatalogError> {
    let parsed: ListResponse =
        serde_json::from_str(body).map_err(|e| CatalogError::Malformed(e.to_string()))?;
    Ok(parsed
        .data
        .into_iter()
        .filter(|m| !m.id.is_empty() && looks_like_chat_model(&m.id))
        .map(|m| CatalogEntry {
            id: m.id.clone(),
            provider_id: m.id,
            service: if m.owned_by.is_empty() {
                "unknown".to_string()
            } else {
                m.owned_by.to_lowercase()
            },
            name: String::new(),
            available: true,
            unavailable_reason: None,
            max_output: None,
            facts: ModelFacts::default(),
        })
        .collect())
}

const NON_CHAT_MARKERS: [&str; 10] = [
    "embed",
    "bge-",
    "whisper",
    "tts",
    "dall-e",
    "image",
    "stable-diffusion",
    "flux",
    "sora",
    "veo",
];
/// Fixture / non-production ids the old picker never offered. Kept out of the
/// fallback list so they cannot become a project binding when the catalog is down.
const FALLBACK_EXCLUDED_IDS: [&str; 2] = ["stub-chat-model", "test-model"];

fn looks_like_chat_model(id: &str) -> bool {
    let lower = id.to_lowercase();
    if FALLBACK_EXCLUDED_IDS.contains(&lower.as_str()) {
        return false;
    }
    !NON_CHAT_MARKERS.iter().any(|m| lower.contains(m))
}

/// Once the real catalog is known, a Chat pick made from the flat list (a bare
/// provider id remembered in `chat_legacy_provider_id`) is upgraded to the
/// catalog key — but only when exactly one catalog Chat entry has that
/// provider id. Ambiguity is left for the user; nothing is guessed.
/// Returns `true` when the binding changed.
pub fn rebind_legacy_chat(models: &mut ProjectModels, catalog: &ModelCatalog) -> bool {
    if catalog.sources.get(ModelSlot::Chat.id()) != Some(&SlotSource::Catalog) {
        return false;
    }
    let Some(legacy) = models.chat_legacy_provider_id.clone() else {
        return false;
    };
    if is_catalog_key(&models.chat) {
        models.chat_legacy_provider_id = None;
        return true;
    }
    let matches: Vec<&CatalogEntry> = catalog
        .entries(ModelSlot::Chat)
        .iter()
        .filter(|e| e.provider_id == legacy)
        .collect();
    if let [only] = matches.as_slice() {
        models.chat = only.id.clone();
        models.chat_legacy_provider_id = None;
        return true;
    }
    false
}

/// The workspace's recommended model for a slot.
///
/// Prefer the workspace DEFAULTMODEL key (`defaults` on the catalog) when that
/// entry is listed — even if a higher-quality cloud row is "available" first.
/// Quality order is not the platform default: VECTORIZE is Ollama bge-m3, not
/// OpenAI text-embedding-3-large. Fall back to the first ready catalog key
/// only when the workspace sent no default or that default is not in the list.
/// The flat `/v1/models` fallback carries bare ids and is never used to guess.
pub fn recommended_entry(catalog: &ModelCatalog, slot: ModelSlot) -> Option<&CatalogEntry> {
    match catalog.sources.get(slot.id()) {
        Some(SlotSource::Catalog) | Some(SlotSource::AudioModels) => {}
        _ => return None,
    }
    if let Some(default_id) = catalog.default_id(slot) {
        if let Some(entry) = catalog
            .entries(slot)
            .iter()
            .find(|e| e.id == default_id && is_catalog_key(&e.id))
        {
            return Some(entry);
        }
    }
    catalog
        .entries(slot)
        .iter()
        .find(|e| e.available && is_catalog_key(&e.id))
}

/// Give every unset slot the workspace's recommended model so a fresh project
/// works right away; slots the user already picked are left alone. Returns
/// the slots that were filled (empty when nothing changed).
pub fn fill_unset_slots(models: &mut ProjectModels, catalog: &ModelCatalog) -> Vec<ModelSlot> {
    let mut filled = Vec::new();
    for slot in ModelSlot::ALL {
        if models.is_set(slot) {
            continue;
        }
        if let Some(entry) = recommended_entry(catalog, slot) {
            models.set(slot, &entry.id);
            filled.push(slot);
        }
    }
    filled
}

/// Write the workspace's recommended models into the slots the project has
/// not set, and bring an older Chat pick up to its catalog key.
///
/// The project is read here, with the catalog already in hand. The lookup of
/// a catalog takes its time, and a model the person picked while it ran is
/// in the project by now: it is kept, and only what is still unset is filled.
/// Returns the project as it stands afterwards.
pub fn apply_defaults(
    store: &ProjectStore,
    project_id: &str,
    catalog: &ModelCatalog,
) -> Result<Project, ProjectError> {
    let project = store.get_project(project_id)?;
    let mut models = project.models.clone();
    let rebound = rebind_legacy_chat(&mut models, catalog);
    let filled = fill_unset_slots(&mut models, catalog);
    if !rebound && filled.is_empty() {
        return Ok(project);
    }
    store.update_project(
        project_id,
        ProjectPatch {
            models: Some(models),
            ..ProjectPatch::default()
        },
    )
}

async fn get(
    client: &reqwest::Client,
    base_url: &str,
    key: &str,
    path: &str,
) -> Result<(u16, String), CatalogError> {
    let resp = client
        .get(http::join(base_url, path))
        .header("x-api-key", key)
        .send()
        .await
        .map_err(|_| CatalogError::Network)?;
    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|_| CatalogError::Network)?;
    Ok((status, body))
}

/// Fetch the catalog. A 404 on the catalog route means the workspace does not
/// offer it yet: the result is flagged `catalog_missing`, dictation is filled
/// from `/v1/audio/models` and chat from `/v1/models` when those answer, and
/// every other slot stays empty. Nothing is invented.
pub async fn fetch_catalog(base_url: &str, key: &str) -> Result<ModelCatalog, CatalogError> {
    let client = http::client().map_err(|_| CatalogError::Network)?;
    let (status, body) = get(&client, base_url, key, "/v1/models/catalog").await?;
    match status {
        200 => return parse_catalog(&body),
        401 => return Err(CatalogError::Unauthorized),
        404 => {}
        other => return Err(CatalogError::Server(format!("status {other}"))),
    }

    let mut catalog = ModelCatalog::empty(SlotSource::None);
    catalog.catalog_missing = true;

    match get(&client, base_url, key, "/v1/audio/models").await {
        Ok((200, body)) => {
            if let Ok(entries) = parse_audio_models(&body) {
                catalog.set(ModelSlot::Voice, entries, SlotSource::AudioModels);
            }
        }
        Ok((401, _)) => return Err(CatalogError::Unauthorized),
        Ok(_) | Err(_) => {}
    }

    match get(&client, base_url, key, "/v1/models").await {
        Ok((200, body)) => {
            if let Ok(entries) = parse_flat_models(&body) {
                catalog.set(ModelSlot::Chat, entries, SlotSource::FlatModels);
            }
        }
        Ok((401, _)) => return Err(CatalogError::Unauthorized),
        Ok(_) | Err(_) => {}
    }

    Ok(catalog)
}

/// [`fetch_catalog`] for a turn the person can stop: `None` once `cancel` is
/// set. The whole lookup ends there, wherever it waits: for the answer, for
/// its text, or for one of the two older lists.
pub async fn fetch_catalog_unless_cancelled(
    base_url: &str,
    key: &str,
    cancel: &AtomicBool,
) -> Option<Result<ModelCatalog, CatalogError>> {
    http::unless_cancelled(fetch_catalog(base_url, key), cancel).await
}

/// [`fetch_catalog`] with an end. The client gives up on a connection that
/// does not open, and on nothing after that: a workspace that takes the
/// request and never answers would hold the caller for good. After `limit`
/// the lookup ends as one the workspace could not be reached for.
pub async fn fetch_catalog_within(
    base_url: &str,
    key: &str,
    limit: std::time::Duration,
) -> Result<ModelCatalog, CatalogError> {
    tokio::time::timeout(limit, fetch_catalog(base_url, key))
        .await
        .unwrap_or(Err(CatalogError::Network))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_lookup_with_an_end_does_not_wait_for_a_workspace_that_never_answers() {
        let (base, _over) = http::silent_server();

        let ended = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            fetch_catalog_within(&base, "not-a-key", std::time::Duration::from_millis(80)),
        )
        .await;

        assert_eq!(
            ended,
            Ok(Err(CatalogError::Network)),
            "the lookup must end by itself, as a workspace that was not reached"
        );
    }

    #[tokio::test]
    async fn stop_ends_a_lookup_the_workspace_never_answers() {
        use std::sync::atomic::Ordering;
        let (base, _over) = http::silent_server();
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
            flag.store(true, Ordering::Relaxed);
        });

        let ended = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            fetch_catalog_unless_cancelled(&base, "not-a-key", &cancel),
        )
        .await;

        assert_eq!(ended, Ok(None), "Stop must not wait for the list");
    }

    #[test]
    fn the_bare_id_stands_for_a_key_only_while_one_provider_lists_it() {
        let body = r#"{
          "capabilities": {
            "CHAT": [
              {"id":"cerebras:gpt-oss-120b:chat","providerId":"gpt-oss-120b","service":"cerebras"},
              {"id":"scaleway:gpt-oss-120b:chat","providerId":"GPT-OSS-120B","service":"scaleway"},
              {"id":"ollama:gpt-oss-20b:chat","providerId":"gpt-oss:20b","service":"ollama"},
              {"id":"openai:gpt-seen:chat","providerId":"gpt-seen","service":"openai"}
            ],
            "PIC2TEXT": [
              {"id":"openai:gpt-seen:chat","providerId":"gpt-seen","service":"OpenAI"},
              {"id":"groq:odd:pic2text","providerId":" ","service":"groq"}
            ]
          }
        }"#;
        let catalog = parse_catalog(body).unwrap();
        // Two providers list this id, in whatever case: it names neither.
        assert_eq!(catalog.bare_id_of("scaleway:gpt-oss-120b:chat"), None);
        assert_eq!(catalog.bare_id_of("cerebras:gpt-oss-120b:chat"), None);
        // The id as the provider spells it, not the middle of the key.
        assert_eq!(
            catalog.bare_id_of("ollama:gpt-oss-20b:chat").as_deref(),
            Some("gpt-oss:20b")
        );
        // One provider, listed for two uses, is still one provider.
        assert_eq!(
            catalog.bare_id_of("openai:gpt-seen:chat").as_deref(),
            Some("gpt-seen")
        );
        // A key the list does not hold has no other name, nor has an empty id.
        assert_eq!(catalog.bare_id_of("scaleway:gone:chat"), None);
        assert_eq!(catalog.bare_id_of("groq:odd:pic2text"), None);
    }

    #[test]
    fn catalog_groups_map_onto_the_eight_slots_and_extras_are_ignored() {
        let body = r#"{
          "object": "catalog",
          "capabilities": {
            "CHAT": [{"id":"ollama:llama3.2:chat","providerId":"llama3.2","service":"ollama","name":"Llama 3.2","available":true,"unavailableReason":null,"maxOutput":16384}],
            "VECTORIZE": [{"id":"ollama:bge-m3:vectorize","providerId":"bge-m3","service":"ollama","name":"","available":false,"unavailableReason":"Provider key missing"}],
            "SORT": [{"id":"x:y:sort","providerId":"y","service":"x"}]
          },
          "defaults": {"VECTORIZE":"ollama:bge-m3:vectorize","CHAT":"ollama:llama3.2:chat"}
        }"#;
        let catalog = parse_catalog(body).unwrap();
        assert_eq!(catalog.slots.len(), 8);
        assert!(!catalog.catalog_missing);
        assert_eq!(catalog.entries(ModelSlot::Chat)[0].provider_id, "llama3.2");
        assert_eq!(catalog.max_output_for("ollama:llama3.2:chat"), Some(16_384));
        assert_eq!(catalog.max_output_for("ollama:bge-m3:vectorize"), None);
        let embed = &catalog.entries(ModelSlot::Embed)[0];
        assert!(!embed.available);
        assert_eq!(
            embed.unavailable_reason.as_deref(),
            Some("Provider key missing")
        );
        assert!(catalog.entries(ModelSlot::Speak).is_empty());
        assert!(catalog.entries(ModelSlot::Video).is_empty());
        assert!(catalog.slots.values().flatten().all(|e| e.id != "x:y:sort"));
        assert!(catalog.sources.values().all(|s| *s == SlotSource::Catalog));
        assert_eq!(
            catalog.default_id(ModelSlot::Embed),
            Some("ollama:bge-m3:vectorize")
        );
        assert_eq!(
            catalog.default_id(ModelSlot::Chat),
            Some("ollama:llama3.2:chat")
        );
    }

    #[test]
    fn malformed_catalog_is_an_error_not_an_empty_list() {
        assert!(matches!(
            parse_catalog("not json"),
            Err(CatalogError::Malformed(_))
        ));
    }

    #[test]
    fn audio_models_become_real_catalog_keys() {
        let body = r#"{"object":"list","data":[
          {"id":"whisper-1","object":"model","created":1,"owned_by":"OpenAI","tag":"SOUND2TEXT"},
          {"id":"","owned_by":"x","tag":"SOUND2TEXT"}
        ]}"#;
        let entries = parse_audio_models(body).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "openai:whisper-1:sound2text");
        assert_eq!(entries[0].provider_id, "whisper-1");
        assert_eq!(entries[0].service, "openai");
    }

    #[test]
    fn flat_models_keep_bare_ids_and_hide_non_chat_models() {
        let body = r#"{"object":"list","data":[
          {"id":"gpt-4o-mini","owned_by":"openai"},
          {"id":"text-embedding-3-small","owned_by":"openai"},
          {"id":"whisper-1","owned_by":"openai"},
          {"id":"llama3.2","owned_by":""},
          {"id":"stub-chat-model","owned_by":"test"},
          {"id":"test-model","owned_by":"test"}
        ]}"#;
        let entries = parse_flat_models(body).unwrap();
        let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["gpt-4o-mini", "llama3.2"]);
        assert_eq!(entries[1].service, "unknown");
        assert!(entries.iter().all(|e| e.id == e.provider_id));
    }

    fn entry(id: &str, provider_id: &str) -> CatalogEntry {
        CatalogEntry {
            id: id.to_string(),
            provider_id: provider_id.to_string(),
            service: id.split(':').next().unwrap_or("").to_string(),
            name: String::new(),
            available: true,
            unavailable_reason: None,
            max_output: None,
            facts: ModelFacts::default(),
        }
    }

    fn legacy_models(chat: &str) -> ProjectModels {
        ProjectModels {
            chat: chat.to_string(),
            chat_legacy_provider_id: Some(chat.to_string()),
            ..ProjectModels::default()
        }
    }

    #[test]
    fn legacy_chat_pick_is_upgraded_only_on_a_unique_catalog_match() {
        let mut catalog = ModelCatalog::empty(SlotSource::Catalog);
        catalog.set(
            ModelSlot::Chat,
            vec![
                entry("openai:gpt-4o-mini:chat", "gpt-4o-mini"),
                entry("groq:llama3:chat", "llama3"),
                entry("ollama:llama3:chat", "llama3"),
            ],
            SlotSource::Catalog,
        );

        let mut unique = legacy_models("gpt-4o-mini");
        assert!(rebind_legacy_chat(&mut unique, &catalog));
        assert_eq!(unique.chat, "openai:gpt-4o-mini:chat");
        assert_eq!(unique.chat_legacy_provider_id, None);

        let mut ambiguous = legacy_models("llama3");
        assert!(!rebind_legacy_chat(&mut ambiguous, &catalog));
        assert_eq!(ambiguous.chat, "llama3");
        assert_eq!(ambiguous.chat_legacy_provider_id.as_deref(), Some("llama3"));

        let mut gone = legacy_models("old-model");
        assert!(!rebind_legacy_chat(&mut gone, &catalog));
        assert_eq!(gone.chat, "old-model");
    }

    #[test]
    fn rebind_never_runs_against_a_fallback_list() {
        let mut fallback = ModelCatalog::empty(SlotSource::None);
        fallback.catalog_missing = true;
        fallback.set(
            ModelSlot::Chat,
            vec![entry("gpt-4o-mini", "gpt-4o-mini")],
            SlotSource::FlatModels,
        );
        let mut models = legacy_models("gpt-4o-mini");
        assert!(!rebind_legacy_chat(&mut models, &fallback));
        assert_eq!(models.chat, "gpt-4o-mini");
    }

    fn ready(id: &str, provider_id: &str, available: bool) -> CatalogEntry {
        CatalogEntry {
            available,
            ..entry(id, provider_id)
        }
    }

    #[test]
    fn unset_slots_take_the_first_ready_catalog_model_and_picks_stay() {
        let mut catalog = ModelCatalog::empty(SlotSource::Catalog);
        catalog.set(
            ModelSlot::Chat,
            vec![
                ready("openai:gpt-4o:chat", "gpt-4o", false),
                ready("ollama:llama3.2:chat", "llama3.2", true),
                ready("groq:llama3:chat", "llama3", true),
            ],
            SlotSource::Catalog,
        );
        catalog.set(
            ModelSlot::Embed,
            vec![
                ready(
                    "openai:text-embedding-3-large:vectorize",
                    "text-embedding-3-large",
                    true,
                ),
                ready("ollama:bge-m3:vectorize", "bge-m3", true),
            ],
            SlotSource::Catalog,
        );
        catalog
            .defaults
            .insert("VECTORIZE".into(), "ollama:bge-m3:vectorize".into());
        catalog.set(
            ModelSlot::Voice,
            vec![ready("openai:whisper-1:sound2text", "whisper-1", true)],
            SlotSource::AudioModels,
        );

        let mut models = ProjectModels {
            embed: "openai:text-embedding-3-small:vectorize".into(),
            ..ProjectModels::default()
        };
        let filled = fill_unset_slots(&mut models, &catalog);

        // The unavailable first entry is skipped; the user's own pick is kept.
        assert_eq!(models.chat, "ollama:llama3.2:chat");
        assert_eq!(models.voice, "openai:whisper-1:sound2text");
        assert_eq!(models.embed, "openai:text-embedding-3-small:vectorize");
        assert_eq!(models.chat_legacy_provider_id, None);
        assert_eq!(filled, vec![ModelSlot::Chat, ModelSlot::Voice]);
        // Slots with no ready model stay unset rather than being guessed.
        assert!(models.docs.is_empty());
        assert!(models.speak.is_empty());

        // Running it again is a no-op.
        assert!(fill_unset_slots(&mut models, &catalog).is_empty());
    }

    #[test]
    fn defaults_fill_what_is_unset_when_the_list_arrives_not_what_was_unset_before() {
        let dir = tempfile::tempdir().unwrap();
        let store = ProjectStore::with_roots(
            dir.path().join("config").join("projects"),
            dir.path().join("Synaplan").join("projects"),
        );
        let id = store
            .ensure_personal(&crate::projects::PersonalSeed::default())
            .unwrap()
            .personal_id;
        let mut catalog = ModelCatalog::empty(SlotSource::Catalog);
        catalog.set(
            ModelSlot::Chat,
            vec![ready("ollama:llama3.2:chat", "llama3.2", true)],
            SlotSource::Catalog,
        );
        catalog.set(
            ModelSlot::Voice,
            vec![ready("openai:whisper-1:sound2text", "whisper-1", true)],
            SlotSource::Catalog,
        );

        // The list is on its way, and the project has no Chat model yet.
        // Meanwhile the person picks one.
        let before = store.get_project(&id).unwrap();
        assert!(!before.models.is_set(ModelSlot::Chat));
        store
            .update_project(
                &id,
                ProjectPatch {
                    models: Some(ProjectModels {
                        chat: "acme:picked:chat".into(),
                        ..before.models
                    }),
                    ..ProjectPatch::default()
                },
            )
            .unwrap();

        // The list is here: the pick stays, and only what is still unset is filled.
        let after = apply_defaults(&store, &id, &catalog).unwrap();
        assert_eq!(after.models.chat, "acme:picked:chat");
        assert_eq!(after.models.voice, "openai:whisper-1:sound2text");
        assert_eq!(store.get_project(&id).unwrap().models, after.models);

        // With nothing left to fill the project is given back as it is.
        let again = apply_defaults(&store, &id, &catalog).unwrap();
        assert_eq!(again, after);
    }

    #[test]
    fn unset_embed_binds_workspace_vectorize_default_not_highest_quality() {
        let mut catalog = ModelCatalog::empty(SlotSource::Catalog);
        catalog.set(
            ModelSlot::Embed,
            vec![
                ready(
                    "openai:text-embedding-3-large:vectorize",
                    "text-embedding-3-large",
                    true,
                ),
                ready("ollama:bge-m3:vectorize", "bge-m3", true),
            ],
            SlotSource::Catalog,
        );
        catalog
            .defaults
            .insert("VECTORIZE".into(), "ollama:bge-m3:vectorize".into());

        let mut models = ProjectModels::default();
        let filled = fill_unset_slots(&mut models, &catalog);
        assert_eq!(models.embed, "ollama:bge-m3:vectorize");
        assert_eq!(filled, vec![ModelSlot::Embed]);
        assert_eq!(
            recommended_entry(&catalog, ModelSlot::Embed).map(|e| e.id.as_str()),
            Some("ollama:bge-m3:vectorize"),
        );
    }

    #[test]
    fn fallback_lists_never_become_a_default() {
        let mut fallback = ModelCatalog::empty(SlotSource::None);
        fallback.catalog_missing = true;
        fallback.set(
            ModelSlot::Chat,
            vec![ready("gpt-4o-mini", "gpt-4o-mini", true)],
            SlotSource::FlatModels,
        );
        let mut models = ProjectModels::default();
        assert!(fill_unset_slots(&mut models, &fallback).is_empty());
        assert!(models.chat.is_empty());
        assert!(recommended_entry(&fallback, ModelSlot::Chat).is_none());
    }

    #[test]
    fn empty_catalog_lists_every_slot() {
        let catalog = ModelCatalog::empty(SlotSource::None);
        let ids: Vec<&String> = catalog.slots.keys().collect();
        assert_eq!(ids.len(), 8);
        for slot in ModelSlot::ALL {
            assert!(catalog.slots.contains_key(slot.id()));
        }
    }

    const FACTS: &str = r#"{
        "capabilities": {
            "CHAT": [
                {
                    "id": "anthropic:claude-test:chat", "providerId": "claude-test", "service": "anthropic",
                    "name": "Test", "available": true,
                    "description": "  Careful and thorough.  ", "quality": 9.5,
                    "priceKnown": true, "priceIn": 3, "priceOut": 15,
                    "priceInUnit": "per1M", "priceOutUnit": "per1M",
                    "country": "us", "features": ["Reasoning", "vision", 7],
                    "contextWindow": 200000,
                    "effortLevels": ["low", "medium", "HIGH", "low", "turbo"],
                    "effortDefault": "medium"
                },
                {
                    "id": "ollama:llama3.2:chat", "providerId": "llama3.2", "service": "ollama",
                    "local": true, "country": "DE", "priceKnown": false
                },
                { "id": "groq:plain:chat", "providerId": "plain", "service": "groq" }
            ]
        }
    }"#;

    #[test]
    fn the_facts_of_a_model_are_read_and_tidied() {
        let catalog = parse_catalog(FACTS).unwrap();
        let facts = &catalog.entry("anthropic:claude-test:chat").unwrap().facts;

        assert_eq!(facts.description.as_deref(), Some("Careful and thorough."));
        assert_eq!(facts.quality, Some(9.5));
        assert_eq!(facts.price_known, Some(true));
        assert_eq!((facts.price_in, facts.price_out), (Some(3.0), Some(15.0)));
        assert_eq!(facts.price_in_unit.as_deref(), Some("per1M"));
        assert_eq!(facts.country.as_deref(), Some("US"));
        assert_eq!(facts.local, None);
        assert_eq!(facts.features, ["reasoning", "vision"]);
        assert_eq!(facts.context_window, Some(200_000));
        // Known names only, each once, in the workspace's order.
        assert_eq!(facts.effort_levels, ["low", "medium", "high"]);
        assert_eq!(facts.effort_default.as_deref(), Some("medium"));
        assert!(facts.any());

        let local = &catalog.entry("ollama:llama3.2:chat").unwrap().facts;
        assert_eq!(local.local, Some(true));
        assert_eq!(local.country.as_deref(), Some("DE"));
        assert_eq!(local.price_known, Some(false));
        assert_eq!(local.price_in, None);
    }

    #[test]
    fn an_entry_without_facts_parses_and_knows_nothing() {
        let catalog = parse_catalog(FACTS).unwrap();
        let entry = catalog.entry("groq:plain:chat").unwrap();

        assert_eq!(entry.facts, ModelFacts::default());
        assert!(!entry.facts.any());
        assert!(entry.available);
        // And nothing is invented on the way to the window.
        let json = serde_json::to_value(entry).unwrap();
        for key in [
            "country",
            "local",
            "quality",
            "priceKnown",
            "effortLevels",
            "features",
        ] {
            assert!(json.get(key).is_none(), "{key} was sent though unknown");
        }
    }

    #[test]
    fn a_fact_of_the_wrong_kind_counts_as_not_sent_and_the_list_still_loads() {
        let body = r#"{"capabilities":{"CHAT":[{
            "id": "openai:odd:chat", "providerId": "odd", "service": "openai",
            "quality": "high", "priceIn": "cheap", "priceOut": -1, "country": "Germany",
            "local": "yes", "features": "vision", "contextWindow": -5,
            "effortLevels": {"a": 1}, "effortDefault": "high", "description": 12
        }]}}"#;

        let catalog = parse_catalog(body).unwrap();
        let entry = catalog.entry("openai:odd:chat").unwrap();

        assert_eq!(entry.provider_id, "odd");
        assert_eq!(entry.facts, ModelFacts::default());
    }

    #[test]
    fn a_quality_outside_the_scale_and_a_default_that_is_not_listed_are_dropped() {
        let body = r#"{"capabilities":{"CHAT":[{
            "id": "openai:m:chat", "providerId": "m", "service": "openai",
            "quality": 11, "country": "EU", "effortLevels": ["low"], "effortDefault": "high"
        }]}}"#;

        let facts = parse_catalog(body)
            .unwrap()
            .entry("openai:m:chat")
            .unwrap()
            .facts
            .clone();

        assert_eq!(facts.quality, None);
        assert_eq!(facts.country.as_deref(), Some("EU"));
        assert_eq!(facts.effort_levels, ["low"]);
        assert_eq!(facts.effort_default, None);
    }

    #[test]
    fn a_level_is_sent_only_when_the_catalog_lists_it_for_that_model() {
        let catalog = parse_catalog(FACTS).unwrap();
        let claude = "anthropic:claude-test:chat";

        assert_eq!(
            catalog.effort_for(claude, Some("high")).as_deref(),
            Some("high")
        );
        assert_eq!(
            catalog.effort_for(claude, Some(" low ")).as_deref(),
            Some("low")
        );
        // Not listed for this model, though it is a level elsewhere.
        assert_eq!(catalog.effort_for(claude, Some("max")), None);
        assert_eq!(catalog.effort_for(claude, Some("")), None);
        assert_eq!(catalog.effort_for(claude, None), None);
        // A model that lists none, and a model the catalog does not know.
        assert_eq!(
            catalog.effort_for("ollama:llama3.2:chat", Some("high")),
            None
        );
        assert_eq!(catalog.effort_for("openai:gone:chat", Some("high")), None);
    }
}
