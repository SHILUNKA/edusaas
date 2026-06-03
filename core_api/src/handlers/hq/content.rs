/*
 * src/handlers/hq/content.rs
 * 职责: 总部内容中心 — License 管理、内容包 CRUD 与授权
 */
use axum::{extract::{Path, State}, http::StatusCode, Json};
use uuid::Uuid;
use crate::handlers::{AppError, AppResult, AppState};
use crate::models::{
    Claims, ContentPackage, CreateContentPackagePayload,
    UpdateLicenseTierPayload, GrantContentAccessPayload,
};

pub async fn update_base_license_tier_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(base_id): Path<Uuid>,
    Json(payload): Json<UpdateLicenseTierPayload>,
) -> AppResult<StatusCode> {
    claims.require_hq_admin()?;

    let valid_tiers = ["STANDARD", "PREMIUM", "ENTERPRISE"];
    if !valid_tiers.contains(&payload.license_tier.as_str()) {
        return Err(AppError::BadRequest(format!("invalid license_tier: {}", payload.license_tier)));
    }

    let rows = sqlx::query(
        r#"
        UPDATE bases
        SET license_tier = $1,
            auth_start_date = COALESCE($2, auth_start_date),
            auth_end_date = COALESCE($3, auth_end_date)
        WHERE id = $4 AND hq_id = $5
        "#,
    )
    .bind(&payload.license_tier)
    .bind(payload.auth_start_date)
    .bind(payload.auth_end_date)
    .bind(base_id)
    .bind(claims.hq_id)
    .execute(&state.db_pool)
    .await?;

    if rows.rows_affected() == 0 {
        return Err(AppError::NotFound("base not found".to_string()));
    }
    Ok(StatusCode::OK)
}

pub async fn list_content_packages_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<ContentPackage>>> {
    if !claims.roles.iter().any(|r| r.starts_with("role.hq.")) {
        return Err(AppError::Forbidden("hq role required".to_string()));
    }

    let packages = sqlx::query_as::<_, ContentPackage>(
        r#"
        SELECT id, hq_id, name, description, package_type, tier_required,
               file_url, cover_url, is_active, created_at
        FROM content_packages
        WHERE hq_id = $1
        ORDER BY tier_required, package_type, name
        "#,
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(packages))
}

pub async fn create_content_package_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateContentPackagePayload>,
) -> AppResult<Json<ContentPackage>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.operation") {
        return Err(AppError::Forbidden("hq.admin or hq.operation required".to_string()));
    }

    let valid_tiers = ["STANDARD", "PREMIUM", "ENTERPRISE"];
    if !valid_tiers.contains(&payload.tier_required.as_str()) {
        return Err(AppError::BadRequest(format!("invalid tier_required: {}", payload.tier_required)));
    }

    let pkg = sqlx::query_as::<_, ContentPackage>(
        r#"
        INSERT INTO content_packages (hq_id, name, description, package_type, tier_required, file_url, cover_url)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING *
        "#,
    )
    .bind(claims.hq_id)
    .bind(&payload.name)
    .bind(&payload.description)
    .bind(&payload.package_type)
    .bind(&payload.tier_required)
    .bind(&payload.file_url)
    .bind(&payload.cover_url)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(pkg))
}

pub async fn grant_content_access_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<GrantContentAccessPayload>,
) -> AppResult<Json<serde_json::Value>> {
    claims.require_hq_admin()?;

    let hq_id = claims.hq_id;

    let base_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM bases WHERE id = $1 AND hq_id = $2)"
    )
    .bind(payload.base_id)
    .bind(hq_id)
    .fetch_one(&state.db_pool)
    .await
    .unwrap_or(false);

    let pkg_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM content_packages WHERE id = $1 AND hq_id = $2)"
    )
    .bind(payload.package_id)
    .bind(hq_id)
    .fetch_one(&state.db_pool)
    .await
    .unwrap_or(false);

    if !base_ok || !pkg_ok {
        return Err(AppError::Forbidden("base or package not found in this HQ".to_string()));
    }

    let user_id: Option<Uuid> = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM users WHERE email = $1"
    )
    .bind(&claims.sub)
    .fetch_optional(&state.db_pool)
    .await
    .unwrap_or(None);

    sqlx::query(
        r#"
        INSERT INTO base_content_access (base_id, package_id, granted_by)
        VALUES ($1, $2, $3)
        ON CONFLICT (base_id, package_id) DO NOTHING
        "#,
    )
    .bind(payload.base_id)
    .bind(payload.package_id)
    .bind(user_id)
    .execute(&state.db_pool)
    .await?;

    Ok(Json(serde_json::json!({ "message": "Access granted" })))
}

pub async fn get_base_content_packages_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<ContentPackage>>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let packages = sqlx::query_as::<_, ContentPackage>(
        r#"
        SELECT cp.id, cp.hq_id, cp.name, cp.description, cp.package_type,
               cp.tier_required, cp.file_url, cp.cover_url, cp.is_active, cp.created_at
        FROM content_packages cp
        JOIN bases b ON b.hq_id = cp.hq_id
        WHERE b.id = $1
          AND cp.is_active = true
          AND (
              cp.tier_required = 'STANDARD'
              OR EXISTS (
                  SELECT 1 FROM base_content_access bca
                  WHERE bca.base_id = $1 AND bca.package_id = cp.id
              )
              OR b.license_tier = 'ENTERPRISE'
              OR (b.license_tier = 'PREMIUM' AND cp.tier_required IN ('STANDARD', 'PREMIUM'))
          )
        ORDER BY cp.package_type, cp.name
        "#,
    )
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(packages))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post, put};
    axum::Router::new()
        .route("/api/v1/hq/bases/:id/license", put(update_base_license_tier_handler))
        .route("/api/v1/hq/content-packages", get(list_content_packages_handler).post(create_content_package_handler))
        .route("/api/v1/hq/content-access", post(grant_content_access_handler))
        .route("/api/v1/base/content-packages", get(get_base_content_packages_handler))
}
