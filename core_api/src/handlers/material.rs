/*
 * src/handlers/material.rs — 物料管理 (P5: 迁移至 AppError)
 */

use axum::{extract::State, Json};

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, Material, CreateMaterialPayload};

pub async fn get_materials_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<Material>>> {
    let materials = sqlx::query_as::<_, Material>(
        "SELECT id, hq_id, name_key, description_key, sku, unit_of_measure
         FROM materials WHERE hq_id = $1 ORDER BY name_key ASC",
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(materials))
}

pub async fn create_material_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateMaterialPayload>,
) -> AppResult<Json<Material>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("仅 HQ 管理员可创建物料".into()));
    }

    let new_material = sqlx::query_as::<_, Material>(
        r#"
        INSERT INTO materials (hq_id, name_key, description_key, sku, unit_of_measure)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING *
        "#,
    )
    .bind(claims.hq_id)
    .bind(&payload.name_key)
    .bind(payload.description_key)
    .bind(payload.sku)
    .bind(payload.unit_of_measure)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(new_material))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::post;
    axum::Router::new()
        .route("/api/v1/materials", post(create_material_handler).get(get_materials_handler))
}
