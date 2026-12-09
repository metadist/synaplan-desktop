//! The model consultant's commands. Wiring only: the rules, the text of a
//! question and the check of a reply live in `synaplan_core::consultant`.
//!
//! Nothing here changes a project. The window shows the team and writes it
//! with the ordinary project update when the person says so.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use synaplan_core::catalog::{fetch_catalog_within, CatalogError, ModelCatalog};
use synaplan_core::config::DesktopConfig;
use synaplan_core::consultant::{self, Advice, Answers, Shown};
use synaplan_core::messages::{self, ChatMessage, TurnContext};
use synaplan_core::speed::SpeedBook;
use tauri::{AppHandle, State};

use super::{classify_turn_error, AppState, CommandError};

/// The longest answer a question gets. The answer itself is a few sentences;
/// the rest is room for a model that thinks before it writes them.
const REPLY_MAX_TOKENS: u32 = 4096;
/// How long a question may take before the panel gives up on it.
const REPLY_TIMEOUT: Duration = Duration::from_secs(90);
/// How long the workspace may take to give its model list. The panel waits
/// for it with every answer and every question, so the wait has an end.
const LIST_TIMEOUT: Duration = Duration::from_secs(30);

/// No Chat model fits the answers, so there is no model to ask.
const NO_MODEL: &str = "parrot_no_model";
/// The question was empty.
const NO_QUESTION: &str = "parrot_no_question";
/// The model did not answer in time.
const TIMEOUT: &str = "parrot_timeout";
/// The model answered without a word the person could read.
const NO_ANSWER: &str = "parrot_no_answer";

async fn workspace_catalog(
    app: &AppHandle,
    state: &AppState,
    base: &str,
    key: &str,
) -> Result<ModelCatalog, CommandError> {
    match fetch_catalog_within(base, key, LIST_TIMEOUT).await {
        Err(CatalogError::Unauthorized) => {
            state.wipe_if_key_revoked(app, base, key).await;
            Err(CatalogError::Unauthorized.into())
        }
        other => Ok(other?),
    }
}

/// The team the rules give for these answers. No model is asked.
#[tauri::command]
pub async fn parrot_advise(
    app: AppHandle,
    state: State<'_, AppState>,
    answers: Answers,
) -> Result<Advice, CommandError> {
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    let base = cfg.api_base_url.ok_or_else(CommandError::not_paired)?;
    let key = state.secret.get()?.ok_or_else(CommandError::not_paired)?;
    let catalog = workspace_catalog(&app, &state, &base, &key).await?;
    let speed = SpeedBook::load(&state.app_dirs.speed_file()).figures();
    Ok(consultant::advise(&catalog, &speed, &answers))
}

/// One typed question about the choice of models. The model that answers is
/// the Chat pick of the team, so it is inside the chosen place like every
/// other pick. It is sent the question, the answers and the model list, and
/// nothing of a project: no file, no note, no chat, no Assistant, no
/// knowledge folder.
///
/// `team` is what the window shows. An earlier answer may have changed it, so
/// the question is about that team and goes to its Chat pick, after each pick
/// passed the same check as a pick of the model. Without it the rules' team
/// is the one.
#[tauri::command]
pub async fn parrot_ask(
    app: AppHandle,
    state: State<'_, AppState>,
    answers: Answers,
    question: String,
    language: String,
    team: Option<Shown>,
) -> Result<Advice, CommandError> {
    let question = consultant::clean_question(&question)
        .ok_or_else(|| CommandError::new(NO_QUESTION, "There is no question to ask."))?;
    let cfg = DesktopConfig::load(&state.app_dirs.config_file())?;
    let base = cfg.api_base_url.ok_or_else(CommandError::not_paired)?;
    let key = state.secret.get()?.ok_or_else(CommandError::not_paired)?;
    let catalog = workspace_catalog(&app, &state, &base, &key).await?;
    let speed = SpeedBook::load(&state.app_dirs.speed_file()).figures();
    let rules = consultant::advise(&catalog, &speed, &answers);
    let team = match &team {
        Some(shown) => consultant::shown_team(&catalog, &answers, rules, shown),
        None => rules,
    };

    let no_model = || {
        CommandError::new(
            NO_MODEL,
            "No Chat model fits these answers, so there is no model to ask.",
        )
    };
    let asked = consultant::model_to_ask(&catalog, &team).ok_or_else(no_model)?;
    let name = if asked.name.trim().is_empty() {
        asked.provider_id.clone()
    } else {
        asked.name.clone()
    };

    let system = consultant::question_prompt(&catalog, &speed, &answers, &team, &language);
    // By its key: the card names the provider the question goes to, and
    // another provider may offer a model under the same id. With a chosen
    // place the question is asked under no other name at all.
    let ctx = TurnContext {
        exact_model: consultant::question_stays_with_its_provider(&answers),
        ..TurnContext::model(asked.id.clone())
    };
    let ask = [ChatMessage {
        role: "user".into(),
        content: question.clone(),
    }];
    // The text of the question is the person's and stays out of the log.
    state.debug_log.log(
        "parrot",
        &format!(
            "ask model={} question_chars={}",
            asked.id,
            question.chars().count()
        ),
    );

    let cancel = AtomicBool::new(false);
    let answer = tokio::time::timeout(
        REPLY_TIMEOUT,
        messages::complete_text(&base, &key, &ctx, &system, &ask, REPLY_MAX_TOKENS, &cancel),
    )
    .await;
    let reply = match answer {
        Err(_) => {
            state
                .debug_log
                .log("parrot", "ask gave up: no answer in time");
            return Err(CommandError::new(
                TIMEOUT,
                "The model took too long to answer.",
            ));
        }
        Ok(Err(err)) => {
            let (code, message) = classify_turn_error(&app, &state, &base, &key, err).await;
            state
                .debug_log
                .log("parrot", &format!("ask failed code={code}"));
            return Err(CommandError::new(&code, message));
        }
        Ok(Ok(text)) => text,
    };

    let advice = consultant::merge_reply(&catalog, &answers, team, &reply, &name);
    if advice.reply.is_none() {
        // A team that changed without a word of why is no answer to a question.
        state.debug_log.log("parrot", "ask got no words back");
        return Err(CommandError::new(NO_ANSWER, "The model gave no answer."));
    }
    state.debug_log.log(
        "parrot",
        &format!(
            "answer chars={} picks={} level={}",
            reply.chars().count(),
            advice.picks.len(),
            advice.effort.as_deref().unwrap_or("-")
        ),
    );
    Ok(advice)
}
