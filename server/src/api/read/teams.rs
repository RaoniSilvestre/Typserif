use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;

use super::database_error;
use crate::AppState;
use crate::api::authentication::{ApiScope, authenticate};
use crate::teams::handlers::{TeamSummary, user_teams};

pub async fn list_teams(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<TeamSummary>>, Response> {
    let caller = authenticate(&state, &headers, ApiScope::Read).await?;
    user_teams(&state, &caller.user_id)
        .await
        .map(Json)
        .map_err(database_error)
}
