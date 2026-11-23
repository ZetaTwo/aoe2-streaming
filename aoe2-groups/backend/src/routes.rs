use std::sync::Arc;

use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};
use serde::Serialize;
use tower_http::trace::{DefaultMakeSpan, DefaultOnFailure, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::{
    config::{Bracket, Config, Tournament},
    error::AppError,
    parse::{parse_brackets, BracketStanding},
    sheets::SheetsClient,
};

pub struct AppState {
    pub config: Config,
    pub sheets: SheetsClient,
}

#[derive(Serialize)]
pub struct TournamentList {
    pub tournaments: Vec<TournamentSummary>,
}

#[derive(Serialize)]
pub struct TournamentSummary {
    pub slug: String,
    pub name: String,
    pub brackets: Vec<String>,
}

#[derive(Serialize)]
pub struct TournamentResponse {
    pub brackets: Vec<BracketStanding>,
}

/// Everything lives under /api: the Ingress sends /api to this service and
/// every other path to the frontend.
pub fn router(state: Arc<AppState>) -> Router {
    let api = Router::new()
        .route("/healthz", get(healthz))
        .route("/tournaments", get(list_tournaments))
        .route("/tournaments/{slug}", get(get_tournament))
        .route("/tournaments/{slug}/brackets/{bracket}", get(get_bracket))
        .with_state(state);
    Router::new().nest("/api", api).layer(
        // tower-http's defaults are DEBUG, which the "info" default filter
        // would otherwise drop; raise to INFO so every request is logged.
        TraceLayer::new_for_http()
            .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
            .on_response(DefaultOnResponse::new().level(Level::INFO))
            // AppError::into_response already logs one self-contained ERROR
            // line per 5xx (with tournament/upstream context). Leaving this
            // at its default ERROR would add a second, context-free
            // "response failed" line for the same request, and Vector
            // forwards only one ERROR line per app per 30s to Discord, so
            // the two would compete for the alert slot.
            .on_failure(DefaultOnFailure::new().level(Level::WARN)),
    )
}

async fn healthz() -> &'static str {
    "OK"
}

/// Served from config alone, without calling Sheets.
async fn list_tournaments(State(state): State<Arc<AppState>>) -> Json<TournamentList> {
    let tournaments = state
        .config
        .tournaments
        .iter()
        .map(|t| TournamentSummary {
            slug: t.slug.clone(),
            name: t.name.clone(),
            brackets: t.brackets.iter().map(|b| b.name.clone()).collect(),
        })
        .collect();
    Json(TournamentList { tournaments })
}

async fn get_tournament(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Result<Json<TournamentResponse>, AppError> {
    let tournament = find_tournament(&state, &slug)?;
    let brackets = fetch_brackets(&state, tournament, &tournament.brackets).await?;
    Ok(Json(TournamentResponse { brackets }))
}

/// Fetches only this bracket's ranges, so a single-bracket overlay doesn't
/// pull the whole tournament from Sheets.
async fn get_bracket(
    State(state): State<Arc<AppState>>,
    Path((slug, bracket)): Path<(String, String)>,
) -> Result<Json<BracketStanding>, AppError> {
    let tournament = find_tournament(&state, &slug)?;
    let config = tournament
        .bracket(&bracket)
        .ok_or_else(|| AppError::UnknownBracket {
            tournament: slug.clone(),
            bracket: bracket.clone(),
        })?;
    let mut brackets = fetch_brackets(&state, tournament, std::slice::from_ref(config)).await?;
    // parse_brackets returns exactly one entry per bracket passed in.
    Ok(Json(brackets.remove(0)))
}

fn find_tournament<'a>(state: &'a AppState, slug: &str) -> Result<&'a Tournament, AppError> {
    state
        .config
        .tournament(slug)
        .ok_or_else(|| AppError::UnknownTournament(slug.to_string()))
}

async fn fetch_brackets(
    state: &AppState,
    tournament: &Tournament,
    brackets: &[Bracket],
) -> Result<Vec<BracketStanding>, AppError> {
    let ranges: Vec<String> = brackets
        .iter()
        .flat_map(|b| {
            b.group_ranges
                .iter()
                .map(move |r| format!("'{}'!{}", b.name, r))
        })
        .collect();

    // Placeholder tournaments (no brackets yet) have nothing to fetch, and
    // may not have a sheet_id yet.
    if ranges.is_empty() {
        return Ok(parse_brackets(brackets, &[]));
    }

    let response = state
        .sheets
        .batch_get(&tournament.sheet_id, &ranges)
        .await
        .map_err(|source| AppError::Upstream {
            tournament: tournament.slug.clone(),
            sheet_id: tournament.sheet_id.clone(),
            source,
        })?;
    Ok(parse_brackets(brackets, &response.value_ranges))
}
