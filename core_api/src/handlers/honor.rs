/*
 * src/handlers/honor.rs — 荣誉等级管理 (P5: 迁移至 AppError)
 */

use axum::{
    extract::{State, Path},
    Json,
};
use uuid::Uuid;

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, HonorRank, CreateHonorRankPayload, UpdateHonorRankPayload};

pub async fn get_honor_ranks(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<HonorRank>>> {
    let ranks = sqlx::query_as::<_, HonorRank>(
        "SELECT * FROM honor_ranks WHERE hq_id = $1 ORDER BY rank_level ASC",
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(ranks))
}

pub async fn create_honor_rank(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateHonorRankPayload>,
) -> AppResult<Json<HonorRank>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("仅 HQ 管理员可创建荣誉等级".into()));
    }

    let new_rank = sqlx::query_as::<_, HonorRank>(
        r#"
        INSERT INTO honor_ranks (hq_id, name_key, rank_level, points_required, badge_icon_url)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING *
        "#,
    )
    .bind(claims.hq_id)
    .bind(&payload.name_key)
    .bind(payload.rank_level)
    .bind(payload.points_required)
    .bind(payload.badge_icon_url)
    .fetch_one(&state.db_pool)
    .await
    .map_err(|e| {
        if let Some(db_err) = e.as_database_error() {
            if db_err.is_unique_violation() {
                return AppError::Conflict(format!(
                    "等级 {} 或名称 {} 已存在",
                    payload.rank_level, payload.name_key
                ));
            }
        }
        AppError::Db(e)
    })?;

    Ok(Json(new_rank))
}

pub async fn update_honor_rank(
    State(state): State<AppState>,
    claims: Claims,
    Path(rank_id): Path<Uuid>,
    Json(payload): Json<UpdateHonorRankPayload>,
) -> AppResult<Json<HonorRank>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("仅 HQ 管理员可更新荣誉等级".into()));
    }

    let updated = sqlx::query_as::<_, HonorRank>(
        r#"
        UPDATE honor_ranks
        SET points_required = $1
        WHERE id = $2 AND hq_id = $3
        RETURNING *
        "#,
    )
    .bind(payload.points_required)
    .bind(rank_id)
    .bind(claims.hq_id)
    .fetch_optional(&state.db_pool)
    .await?
    .ok_or_else(|| AppError::NotFound("荣誉等级不存在".into()))?;

    Ok(Json(updated))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{post, put};
    axum::Router::new()
        .route("/api/v1/honor-ranks", post(create_honor_rank).get(get_honor_ranks))
        .route("/api/v1/honor-ranks/:id", put(update_honor_rank))
}
