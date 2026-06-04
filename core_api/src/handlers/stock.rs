/*
 * src/handlers/stock.rs — 基地库存 (P5: 迁移至 AppError)
 */
use axum::{extract::State, Json};

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, StockAlert};

const STOCK_QUERY: &str = r#"
    SELECT
        m.id as material_id,
        m.name_key,
        COALESCE(SUM(s.change_amount), 0) AS current_stock
    FROM materials m
    LEFT JOIN material_stock_changes s ON m.id = s.material_id AND s.base_id = $1
    WHERE m.hq_id = $2
    GROUP BY m.id, m.name_key
"#;

pub async fn get_stock_alerts_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<StockAlert>>> {
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

    let alerts = sqlx::query_as::<_, StockAlert>(
        &format!("{} HAVING COALESCE(SUM(s.change_amount), 0) < 5", STOCK_QUERY),
    )
    .bind(base_id)
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(alerts))
}

pub async fn get_base_stock_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<StockAlert>>> {
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

    let stocks = sqlx::query_as::<_, StockAlert>(
        &format!("{} ORDER BY current_stock DESC, m.name_key ASC", STOCK_QUERY),
    )
    .bind(base_id)
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(stocks))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route("/api/v1/base/stock/alerts", get(get_stock_alerts_handler))
        .route("/api/v1/base/stock", get(get_base_stock_handler))
}
