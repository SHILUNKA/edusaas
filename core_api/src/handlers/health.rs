/*
 * src/handlers/health.rs
 * 职责: 健康检查 (P7: 迁移至 AppError)
 */

use axum::{extract::State, Json};
use serde_json::Value;

use super::{AppError, AppResult, AppState};
use crate::models::Tenant;

pub async fn db_health_handler(
    State(state): State<AppState>,
) -> AppResult<Json<Tenant>> {
    let hq = sqlx::query_as::<_, Tenant>("SELECT id, name FROM hqs LIMIT 1")
        .fetch_one(&state.db_pool)
        .await?;
    Ok(Json(hq))
}

pub async fn ai_health_handler(
    State(state): State<AppState>,
) -> AppResult<Json<Value>> {
    let url = format!("{}/health", state.ai_api_url);
    tracing::info!("Calling AI service at: {}", url);
    let response = state.http_client.get(&url).send().await
        .map_err(|e| AppError::Internal(format!("AI service unreachable: {}", e)))?;
    if response.status().is_success() {
        let ai_response = response.json::<Value>().await.unwrap_or_default();
        Ok(Json(ai_response))
    } else {
        Err(AppError::Internal(format!("AI service returned {}", response.status())))
    }
}

pub fn public_routes() -> axum::Router<AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route("/health/db", get(db_health_handler))
        .route("/health/ai", get(ai_health_handler))
}
