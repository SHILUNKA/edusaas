/*
 * src/handlers/procurement.rs — 采购管理 (P6: 迁移至 AppError)
 */
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sqlx::Row;
use uuid::Uuid;

use super::{AppError, AppResult, AppState};
use crate::models::{
    Claims, CreateProcurementPayload, ProcurementItem, ProcurementOrder,
    ProcurementStatus, UpdateProcurementStatusPayload,
};

pub async fn create_procurement_order(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateProcurementPayload>,
) -> AppResult<Json<ProcurementOrder>> {
    let hq_id = claims.hq_id;
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

    let mut tx = state.db_pool.begin().await?;

    let order_id: Uuid = sqlx::query_scalar(
        "INSERT INTO procurement_orders (hq_id, base_id, applicant_id, status, submit_note) VALUES ($1, $2, $3, 'pending', $4) RETURNING id",
    )
    .bind(hq_id)
    .bind(base_id)
    .bind(Uuid::parse_str(&claims.sub).unwrap_or_default())
    .bind(&payload.submit_note)
    .fetch_one(&mut *tx)
    .await?;

    for item in &payload.items {
        sqlx::query(
            "INSERT INTO procurement_items (order_id, material_id, quantity) VALUES ($1, $2, $3)",
        )
        .bind(order_id)
        .bind(item.material_id)
        .bind(item.quantity)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    Ok(Json(ProcurementOrder {
        id: order_id,
        hq_id,
        base_id,
        base_name: None,
        applicant_name: None,
        status: ProcurementStatus::Pending,
        submit_note: payload.submit_note,
        reject_reason: None,
        logistics_company: None,
        tracking_number: None,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    }))
}

pub async fn get_procurement_orders(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<ProcurementOrder>>> {
    let hq_id = claims.hq_id;
    let sql = r#"
        SELECT o.*, b.name as base_name, u.full_name as applicant_name
        FROM procurement_orders o
        LEFT JOIN bases b ON o.base_id = b.id
        LEFT JOIN users u ON o.applicant_id = u.id
        WHERE o.hq_id = $1
    "#;

    let orders = if let Some(base_id) = claims.base_id {
        sqlx::query_as::<_, ProcurementOrder>(&format!(
            "{} AND o.base_id = $2 ORDER BY o.created_at DESC", sql
        ))
        .bind(hq_id)
        .bind(base_id)
        .fetch_all(&state.db_pool)
        .await?
    } else {
        sqlx::query_as::<_, ProcurementOrder>(&format!(
            "{} ORDER BY o.created_at DESC", sql
        ))
        .bind(hq_id)
        .fetch_all(&state.db_pool)
        .await?
    };

    Ok(Json(orders))
}

pub async fn get_procurement_details(
    State(state): State<AppState>,
    _claims: Claims,
    Path(order_id): Path<Uuid>,
) -> AppResult<Json<Vec<ProcurementItem>>> {
    let items = sqlx::query_as::<_, ProcurementItem>(
        r#"
        SELECT pi.id, pi.material_id, pi.quantity,
               m.name_key as material_name, m.unit_of_measure as unit
        FROM procurement_items pi
        JOIN materials m ON pi.material_id = m.id
        WHERE pi.order_id = $1
        "#,
    )
    .bind(order_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(items))
}

pub async fn update_procurement_status(
    State(state): State<AppState>,
    claims: Claims,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<UpdateProcurementStatusPayload>,
) -> AppResult<StatusCode> {
    let mut tx = state.db_pool.begin().await?;

    let row = sqlx::query(
        "SELECT base_id, status FROM procurement_orders WHERE id = $1 FOR UPDATE",
    )
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("采购单不存在".into()))?;

    let base_id: Uuid = row.get("base_id");
    let is_hq = claims.base_id.is_none();

    match payload.status {
        ProcurementStatus::Approved | ProcurementStatus::Rejected | ProcurementStatus::Shipped => {
            if !is_hq {
                return Err(AppError::Forbidden("仅总部可执行此操作".into()));
            }
        }
        ProcurementStatus::Received => {
            if is_hq {
                return Err(AppError::Forbidden("仅基地可确认收货".into()));
            }
        }
        _ => return Err(AppError::BadRequest("不支持的状态".into())),
    }

    sqlx::query(
        "UPDATE procurement_orders SET status = $1, reject_reason = $2, logistics_company = $3, tracking_number = $4, updated_at = NOW() WHERE id = $5",
    )
    .bind(payload.status)
    .bind(payload.reject_reason)
    .bind(payload.logistics_company)
    .bind(payload.tracking_number)
    .bind(order_id)
    .execute(&mut *tx)
    .await?;

    if payload.status == ProcurementStatus::Received {
        let items = sqlx::query_as::<_, ProcurementItem>(
            "SELECT pi.id, pi.material_id, pi.quantity, '' as material_name, '' as unit FROM procurement_items pi WHERE pi.order_id = $1",
        )
        .bind(order_id)
        .fetch_all(&mut *tx)
        .await?;

        for item in items {
            sqlx::query(
                "INSERT INTO material_stock_changes (material_id, base_id, change_amount, reason_key) VALUES ($1, $2, $3, 'stock.reason.procurement_in')",
            )
            .bind(item.material_id)
            .bind(base_id)
            .bind(item.quantity)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;
    Ok(StatusCode::OK)
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post, put};
    axum::Router::new()
        .route("/api/v1/procurements", post(create_procurement_order).get(get_procurement_orders))
        .route("/api/v1/procurements/:id/items", get(get_procurement_details))
        .route("/api/v1/procurements/:id/status", put(update_procurement_status))
}
