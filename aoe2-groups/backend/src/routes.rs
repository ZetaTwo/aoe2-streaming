use std::sync::Arc;

use anyhow::anyhow;
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use serde::Serialize;
use tower_http::trace::{DefaultMakeSpan, DefaultOnFailure, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::{
    config::{Bracket, Config, Tournament},
    error::AppError,
    parse::{BracketStanding, ValueRange, parse_bracket, parse_brackets},
    sheets::{SheetsClient, a1_range},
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
    let ranges = fetch_ranges(&state, tournament, &tournament.brackets).await?;
    Ok(Json(TournamentResponse {
        brackets: parse_brackets(&tournament.brackets, &ranges),
    }))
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
    let ranges = fetch_ranges(&state, tournament, std::slice::from_ref(config)).await?;
    Ok(Json(parse_bracket(config, &ranges)))
}

fn find_tournament<'a>(state: &'a AppState, slug: &str) -> Result<&'a Tournament, AppError> {
    state
        .config
        .tournament(slug)
        .ok_or_else(|| AppError::UnknownTournament(slug.to_string()))
}

/// Fetches the group ranges of `brackets`, in order.
async fn fetch_ranges(
    state: &AppState,
    tournament: &Tournament,
    brackets: &[Bracket],
) -> Result<Vec<ValueRange>, AppError> {
    let ranges: Vec<String> = brackets
        .iter()
        .flat_map(|b| b.group_ranges.iter().map(move |r| a1_range(&b.name, r)))
        .collect();

    // Placeholder tournaments (no brackets yet) have nothing to fetch, and
    // may not have a sheet_id yet.
    if ranges.is_empty() {
        return Ok(Vec::new());
    }

    let upstream = |source| AppError::Upstream {
        tournament: tournament.slug.clone(),
        source,
    };
    // Config validation requires a sheet_id for any tournament with brackets.
    let sheet_id = tournament
        .sheet_id
        .as_ref()
        .ok_or_else(|| upstream(anyhow!("no sheet_id configured")))?;
    let response = state
        .sheets
        .batch_get(sheet_id, &ranges)
        .await
        .map_err(upstream)?;
    // The parsers match value ranges to groups by position.
    if response.value_ranges.len() != ranges.len() {
        return Err(upstream(anyhow!(
            "Sheets returned {} value ranges for {} requested",
            response.value_ranges.len(),
            ranges.len()
        )));
    }
    Ok(response.value_ranges)
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use pretty_assertions::assert_eq;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::config::ServerConfig;

    /// A real tournament (whose Sheets paths these tests never hit) and a
    /// placeholder, which is served without calling Sheets.
    async fn app() -> Router {
        // Ignored: fails only if another test already installed it.
        #[expect(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let config = Config {
            server: ServerConfig {
                bind_addr: "127.0.0.1".into(),
                port: 0,
            },
            tournaments: vec![
                Tournament {
                    slug: "real".into(),
                    name: "Real".into(),
                    sheet_id: Some("unused".into()),
                    brackets: vec![Bracket {
                        name: "Pikemen".into(),
                        group_ranges: vec!["G4:P9".into()],
                    }],
                },
                Tournament {
                    slug: "placeholder".into(),
                    name: "Placeholder".into(),
                    sheet_id: None,
                    brackets: vec![],
                },
            ],
        };
        // Building the client makes no network calls.
        let sheets = SheetsClient::new().await.expect("build Sheets client");
        router(Arc::new(AppState { config, sheets }))
    }

    async fn get(path: &str) -> (StatusCode, Vec<u8>) {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = app().await.oneshot(request).await.unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, body.to_vec())
    }

    async fn get_json(path: &str) -> (StatusCode, Value) {
        let (status, body) = get(path).await;
        (status, serde_json::from_slice(&body).unwrap())
    }

    #[tokio::test]
    async fn healthz_returns_ok() {
        assert_eq!(get("/api/healthz").await, (StatusCode::OK, b"OK".to_vec()));
    }

    #[tokio::test]
    async fn lists_tournaments_in_config_order() {
        let (status, body) = get_json("/api/tournaments").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({ "tournaments": [
                { "slug": "real", "name": "Real", "brackets": ["Pikemen"] },
                { "slug": "placeholder", "name": "Placeholder", "brackets": [] },
            ]})
        );
    }

    #[tokio::test]
    async fn placeholder_tournament_returns_no_brackets() {
        let (status, body) = get_json("/api/tournaments/placeholder").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "brackets": [] }));
    }

    #[tokio::test]
    async fn unknown_tournament_is_404() {
        let (status, body) = get_json("/api/tournaments/nope").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body, json!({ "error": "tournament 'nope' not found" }));
    }

    #[tokio::test]
    async fn unknown_bracket_is_404() {
        let (status, body) = get_json("/api/tournaments/real/brackets/Nope").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(
            body,
            json!({ "error": "bracket 'Nope' not found in tournament 'real'" })
        );
    }

    #[tokio::test]
    async fn paths_outside_api_are_404() {
        let (status, _) = get("/tournaments").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
