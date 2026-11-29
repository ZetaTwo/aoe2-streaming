use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

// The Display text is returned to the client, so it must not include the
// upstream cause. Nothing here carries the sheet_id: it grants edit access to
// the sheet, and ERROR fields are forwarded to Discord.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("tournament '{0}' not found")]
    UnknownTournament(String),
    #[error("bracket '{bracket}' not found in tournament '{tournament}'")]
    UnknownBracket { tournament: String, bracket: String },
    #[error("upstream Sheets error for tournament '{tournament}'")]
    Upstream {
        tournament: String,
        source: anyhow::Error,
    },
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let message = self.to_string();
        let (status, tournament, cause) = match &self {
            AppError::UnknownTournament(slug) => (StatusCode::NOT_FOUND, slug.as_str(), None),
            AppError::UnknownBracket { tournament, .. } => {
                (StatusCode::NOT_FOUND, tournament.as_str(), None)
            }
            AppError::Upstream { tournament, source } => (
                StatusCode::BAD_GATEWAY,
                tournament.as_str(),
                Some(format!("{source:#}")),
            ),
        };
        let cause = cause.as_deref();
        if status.is_server_error() {
            tracing::error!(status = status.as_u16(), tournament, cause, error = %message, "request failed");
        } else {
            tracing::warn!(status = status.as_u16(), tournament, cause, error = %message, "request failed");
        }
        (status, Json(json!({ "error": message }))).into_response()
    }
}
