/*
 * src/handlers/base.rs — 基地管理 (P6: 迁移至 AppError)
 */
use axum::{
    extract::{State, Path},
    Json,
};
use uuid::Uuid;
use super::{AppError, AppResult, AppState};
use crate::models::{Base, Claims, CreateBasePayload, UpdateBasePayload};

pub async fn get_hq_bases_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<Base>>> {
    let bases = sqlx::query_as::<_, Base>(
        r#"
        SELECT
            b.id, b.hq_id, b.name, b.address, b.code,
            b.logo_url, b.status, b.operation_mode,
            b.auth_start_date, b.auth_end_date,
            (
                SELECT COUNT(p.id)
                FROM participants p
                JOIN customers c ON p.customer_id = c.id
                WHERE c.base_id = b.id
            ) as student_count,
            COALESCE((
                SELECT SUM(o.paid_amount_cents)
                FROM orders o
                WHERE o.base_id = b.id
                  AND o.created_at >= date_trunc('month', CURRENT_DATE)
                  AND o.type = 'b2c'
            ), 0)::float8 as revenue_toc,
            COALESCE((
                SELECT SUM(o.paid_amount_cents)
                FROM orders o
                WHERE o.base_id = b.id
                  AND o.created_at >= date_trunc('month', CURRENT_DATE)
                  AND o.type IN ('b2b', 'b2g')
            ), 0)::float8 as revenue_tob
        FROM bases b
        WHERE b.hq_id = $1
        ORDER BY b.created_at DESC
        "#,
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(bases))
}

pub async fn create_hq_base_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateBasePayload>,
) -> AppResult<Json<Base>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("仅 HQ 管理员可创建基地".into()));
    }

    let code = payload.code.trim().to_uppercase();
    if code.len() < 2 || code.len() > 5 {
        return Err(AppError::BadRequest("基地代码长度须为 2-5 位".into()));
    }

    let new_base = sqlx::query_as::<_, Base>(
        r#"
        INSERT INTO bases (hq_id, name, address, code, auth_start_date, auth_end_date)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING
            id, hq_id, name, code, address, logo_url, status, operation_mode,
            auth_start_date, auth_end_date,
            0::bigint as student_count,
            0::float8 as revenue_toc,
            0::float8 as revenue_tob
        "#,
    )
    .bind(claims.hq_id)
    .bind(&payload.name)
    .bind(&payload.address)
    .bind(&code)
    .bind(payload.auth_start_date)
    .bind(payload.auth_end_date)
    .fetch_one(&state.db_pool)
    .await
    .map_err(|e| {
        if let Some(db) = e.as_database_error() {
            if db.is_unique_violation() {
                return AppError::Conflict(format!("基地代码 {} 已存在", code));
            }
        }
        AppError::Db(e)
    })?;

    Ok(Json(new_base))
}

pub async fn update_hq_base_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(base_id): Path<Uuid>,
    Json(payload): Json<UpdateBasePayload>,
) -> AppResult<Json<Base>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("仅 HQ 管理员可更新基地".into()));
    }

    let code = payload.code.trim().to_uppercase();
    if code.len() < 2 || code.len() > 5 {
        return Err(AppError::BadRequest("基地代码长度须为 2-5 位".into()));
    }

    let updated_base = sqlx::query_as::<_, Base>(
        r#"
        UPDATE bases
        SET name = $1, address = $2, code = $3, logo_url = $4, status = $5, operation_mode = $6,
            auth_start_date = $7, auth_end_date = $8
        WHERE id = $9 AND hq_id = $10
        RETURNING
            id, hq_id, name, code, address, logo_url, status, operation_mode,
            auth_start_date, auth_end_date,
            (
                SELECT COUNT(p.id)
                FROM participants p
                JOIN customers c ON p.customer_id = c.id
                WHERE c.base_id = bases.id
            ) as student_count,
            COALESCE((SELECT SUM(paid_amount_cents) FROM orders WHERE base_id = bases.id AND created_at >= date_trunc('month', CURRENT_DATE) AND type = 'b2c'), 0)::float8 as revenue_toc,
            COALESCE((SELECT SUM(paid_amount_cents) FROM orders WHERE base_id = bases.id AND created_at >= date_trunc('month', CURRENT_DATE) AND type IN ('b2b', 'b2g')), 0)::float8 as revenue_tob
        "#,
    )
    .bind(&payload.name)
    .bind(&payload.address)
    .bind(&code)
    .bind(&payload.logo_url)
    .bind(&payload.status)
    .bind(&payload.operation_mode)
    .bind(payload.auth_start_date)
    .bind(payload.auth_end_date)
    .bind(base_id)
    .bind(claims.hq_id)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(updated_base))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, put};
    axum::Router::new()
        .route("/api/v1/bases", get(get_hq_bases_handler).post(create_hq_base_handler))
        .route("/api/v1/bases/:id", put(update_hq_base_handler))
}
