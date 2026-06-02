/*
 * src/handlers/asset.rs
 * 职责: 固定资产全生命周期管理 (P7: 迁移至 AppError)
 */

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use super::{AppError, AppResult, AppState};
use crate::models::{
    Asset, AssetDetail, AssetQuery, AssetStatus, AssetType, Claims, CreateAssetPayload, CreateAssetTypePayload, TransferAssetPayload,
};

pub async fn get_all_assets_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(params): Query<AssetQuery>,
) -> AppResult<Json<Vec<AssetDetail>>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.finance") {
        return Err(AppError::Forbidden("hq.admin or hq.finance required".to_string()));
    }

    let mut query = String::from(
        r#"
        SELECT
            a.id, a.name, a.model_number, a.serial_number,
            a.status,
            a.purchase_date, a.warranty_until, a.price_in_cents,
            t.name_key as type_name,
            b.id as base_id, b.name as base_name
        FROM assets a
        LEFT JOIN asset_types t ON a.asset_type_id = t.id
        LEFT JOIN bases b ON a.base_id = b.id
        WHERE a.hq_id = $1
        "#,
    );

    if let Some(bid) = params.base_id {
        query.push_str(&format!(" AND a.base_id = '{}'", bid));
    }
    if let Some(s) = params.status {
        query.push_str(&format!(" AND a.status = '{}'", s));
    }
    if let Some(k) = params.keyword {
        if !k.is_empty() {
            let safe_k = k.replace("'", "");
            query.push_str(&format!(
                " AND (a.name ILIKE '%{}%' OR a.serial_number ILIKE '%{}%')",
                safe_k, safe_k
            ));
        }
    }
    query.push_str(" ORDER BY a.created_at DESC LIMIT 500");

    let assets = sqlx::query_as::<_, AssetDetail>(&query)
        .bind(claims.hq_id)
        .fetch_all(&state.db_pool)
        .await?;

    Ok(Json(assets))
}

pub async fn create_asset_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateAssetPayload>,
) -> AppResult<Json<Asset>> {
    if !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("hq.admin required".to_string()));
    }

    let price_cents = (payload.price.unwrap_or(0.0) * 100.0) as i32;
    let status = payload.status.unwrap_or(AssetStatus::InStock);

    let new_asset = sqlx::query_as::<_, Asset>(
        r#"
        INSERT INTO assets (
            hq_id, base_id, asset_type_id, name, model_number,
            serial_number, status, purchase_date, warranty_until, price_in_cents
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING *
        "#,
    )
    .bind(claims.hq_id)
    .bind(payload.base_id)
    .bind(payload.asset_type_id)
    .bind(&payload.name)
    .bind(payload.model_number)
    .bind(payload.serial_number)
    .bind(status)
    .bind(payload.purchase_date)
    .bind(payload.warranty_until)
    .bind(price_cents)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(new_asset))
}

pub async fn transfer_asset_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(id): Path<Uuid>,
    Json(payload): Json<TransferAssetPayload>,
) -> AppResult<StatusCode> {
    if !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("hq.admin required".to_string()));
    }

    let result = sqlx::query(
        "UPDATE assets SET base_id = $1, updated_at = NOW() WHERE id = $2 AND hq_id = $3",
    )
    .bind(payload.target_base_id)
    .bind(id)
    .bind(claims.hq_id)
    .execute(&state.db_pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("asset not found".to_string()));
    }
    Ok(StatusCode::OK)
}

pub async fn delete_asset_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    if !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("hq.admin required".to_string()));
    }

    let res = sqlx::query("DELETE FROM assets WHERE id = $1 AND hq_id = $2")
        .bind(id)
        .bind(claims.hq_id)
        .execute(&state.db_pool)
        .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("asset not found".to_string()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_asset_types_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<AssetType>>> {
    let asset_types = sqlx::query_as::<_, AssetType>(
        r#"
        SELECT id, hq_id, name_key, description_key
        FROM asset_types
        WHERE hq_id = $1
        ORDER BY name_key ASC
        "#,
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(asset_types))
}

pub async fn create_asset_type_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateAssetTypePayload>,
) -> AppResult<Json<AssetType>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("hq.admin required".to_string()));
    }

    let new_asset_type = sqlx::query_as::<_, AssetType>(
        r#"
        INSERT INTO asset_types (hq_id, name_key, description_key)
        VALUES ($1, $2, $3)
        RETURNING *
        "#,
    )
    .bind(claims.hq_id)
    .bind(&payload.name_key)
    .bind(payload.description_key)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(new_asset_type))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post, put, delete};
    axum::Router::new()
        .route("/api/v1/asset-types", post(create_asset_type_handler).get(get_asset_types_handler))
        .route("/api/v1/hq/assets", get(get_all_assets_handler).post(create_asset_handler))
        .route("/api/v1/hq/assets/:id", delete(delete_asset_handler))
        .route("/api/v1/hq/assets/:id/transfer", put(transfer_asset_handler))
}
