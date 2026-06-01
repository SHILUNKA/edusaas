/*
 * src/handlers/equipment.rs
 * Track C: Equipment / Device Management
 * Handles VR headsets, projectors, tablets and other teaching hardware
 */
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use super::AppState;
use crate::models::{
    Claims, CreateEquipmentPayload, CreateFaultReportPayload, Equipment,
    EquipmentFaultReport, EquipmentStats, ResolveFaultPayload, UpdateEquipmentStatusPayload,
};

// GET /api/v1/base/equipment
pub async fn get_base_equipment_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<Equipment>>, StatusCode> {
    let base_id = claims.base_id.ok_or(StatusCode::FORBIDDEN)?;

    let items = sqlx::query_as::<_, Equipment>(
        r#"
        SELECT e.*,
               b.name AS base_name,
               (SELECT COUNT(*) FROM equipment_fault_reports f
                WHERE f.equipment_id = e.id AND f.resolved_at IS NULL) AS fault_count
        FROM equipment e
        LEFT JOIN bases b ON e.base_id = b.id
        WHERE e.base_id = $1
        ORDER BY e.created_at DESC
        "#,
    )
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await
    .map_err(|e| {
        tracing::error!("get_base_equipment failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(items))
}

// GET /api/v1/hq/equipment
pub async fn get_hq_equipment_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<Equipment>>, StatusCode> {
    let hq_id = claims.hq_id;

    let items = sqlx::query_as::<_, Equipment>(
        r#"
        SELECT e.*,
               b.name AS base_name,
               (SELECT COUNT(*) FROM equipment_fault_reports f
                WHERE f.equipment_id = e.id AND f.resolved_at IS NULL) AS fault_count
        FROM equipment e
        LEFT JOIN bases b ON e.base_id = b.id
        WHERE e.hq_id = $1
        ORDER BY e.base_id, e.created_at DESC
        "#,
    )
    .bind(hq_id)
    .fetch_all(&state.db_pool)
    .await
    .map_err(|e| {
        tracing::error!("get_hq_equipment failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(items))
}

// GET /api/v1/hq/equipment/stats
pub async fn get_equipment_stats_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<EquipmentStats>, StatusCode> {
    let hq_id = claims.hq_id;

    let row = sqlx::query!(
        r#"
        SELECT
            COUNT(*) AS "total!",
            COUNT(*) FILTER (WHERE status = 'idle') AS "idle!",
            COUNT(*) FILTER (WHERE status = 'in_use') AS "in_use!",
            COUNT(*) FILTER (WHERE status = 'fault') AS "fault!",
            COUNT(*) FILTER (WHERE status = 'maintenance') AS "maintenance!"
        FROM equipment
        WHERE hq_id = $1 AND status != 'retired'
        "#,
        hq_id
    )
    .fetch_one(&state.db_pool)
    .await
    .map_err(|e| {
        tracing::error!("get_equipment_stats failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(EquipmentStats {
        total: row.total,
        idle: row.idle,
        in_use: row.in_use,
        fault: row.fault,
        maintenance: row.maintenance,
    }))
}

// POST /api/v1/base/equipment
pub async fn create_equipment_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateEquipmentPayload>,
) -> Result<Json<Equipment>, StatusCode> {
    let base_id = payload.base_id.or(claims.base_id);
    let hq_id = claims.hq_id;

    let item = sqlx::query_as::<_, Equipment>(
        r#"
        INSERT INTO equipment (hq_id, base_id, name, equipment_type, model_number, serial_number, purchased_at, notes)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING *, NULL::text AS base_name, 0::bigint AS fault_count
        "#,
    )
    .bind(hq_id)
    .bind(base_id)
    .bind(&payload.name)
    .bind(&payload.equipment_type)
    .bind(&payload.model_number)
    .bind(&payload.serial_number)
    .bind(payload.purchased_at)
    .bind(&payload.notes)
    .fetch_one(&state.db_pool)
    .await
    .map_err(|e| {
        tracing::error!("create_equipment failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(item))
}

// PUT /api/v1/base/equipment/:id/status
pub async fn update_equipment_status_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateEquipmentStatusPayload>,
) -> Result<StatusCode, StatusCode> {
    let hq_id = claims.hq_id;

    let valid_statuses = ["idle", "in_use", "fault", "maintenance", "retired"];
    if !valid_statuses.contains(&payload.status.as_str()) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let rows = sqlx::query!(
        r#"
        UPDATE equipment
        SET status = $1, notes = COALESCE($2, notes), last_checked_at = NOW(), updated_at = NOW()
        WHERE id = $3 AND hq_id = $4
        "#,
        payload.status,
        payload.notes,
        id,
        hq_id,
    )
    .execute(&state.db_pool)
    .await
    .map_err(|e| {
        tracing::error!("update_equipment_status failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    if rows.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }

    Ok(StatusCode::OK)
}

// POST /api/v1/base/equipment/fault-reports
pub async fn create_fault_report_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateFaultReportPayload>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let hq_id = claims.hq_id;
    let base_id = claims.base_id;

    let severity = payload.severity.as_deref().unwrap_or("medium");
    let valid_severities = ["low", "medium", "high", "critical"];
    if !valid_severities.contains(&severity) {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Security: Verify equipment belongs to caller's tenant scope before insert
    let equipment_owned: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM equipment
            WHERE id = $1 AND hq_id = $2 AND ($3::uuid IS NULL OR base_id = $3)
        )
        "#,
    )
    .bind(payload.equipment_id)
    .bind(hq_id)
    .bind(base_id)
    .fetch_one(&state.db_pool)
    .await
    .unwrap_or(false);

    if !equipment_owned {
        return Err(StatusCode::NOT_FOUND);
    }

    let user_id: Option<Uuid> = sqlx::query_scalar!(
        "SELECT id FROM users WHERE email = $1",
        claims.sub
    )
    .fetch_optional(&state.db_pool)
    .await
    .unwrap_or(None);

    let mut tx = state.db_pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let report_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO equipment_fault_reports (equipment_id, reported_by, description, severity)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind(payload.equipment_id)
    .bind(user_id)
    .bind(&payload.description)
    .bind(severity)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("create_fault_report insert failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // Auto-update equipment status to 'fault' if severity is high/critical (scoped to hq_id)
    if severity == "high" || severity == "critical" {
        let _ = sqlx::query!(
            "UPDATE equipment SET status = 'fault', updated_at = NOW() WHERE id = $1 AND hq_id = $2",
            payload.equipment_id,
            hq_id,
        )
        .execute(&mut *tx)
        .await;
    }

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({ "id": report_id, "message": "Fault report created" })))
}

// GET /api/v1/base/equipment/fault-reports
pub async fn get_fault_reports_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<EquipmentFaultReport>>, StatusCode> {
    let hq_id = claims.hq_id;
    let base_filter = claims.base_id;

    let reports = if let Some(base_id) = base_filter {
        sqlx::query_as::<_, EquipmentFaultReport>(
            r#"
            SELECT fr.*, u.full_name AS reporter_name, e.name AS equipment_name
            FROM equipment_fault_reports fr
            JOIN equipment e ON fr.equipment_id = e.id
            LEFT JOIN users u ON fr.reported_by = u.id
            WHERE e.base_id = $1
            ORDER BY fr.created_at DESC
            "#,
        )
        .bind(base_id)
        .fetch_all(&state.db_pool)
        .await
    } else {
        sqlx::query_as::<_, EquipmentFaultReport>(
            r#"
            SELECT fr.*, u.full_name AS reporter_name, e.name AS equipment_name
            FROM equipment_fault_reports fr
            JOIN equipment e ON fr.equipment_id = e.id
            LEFT JOIN users u ON fr.reported_by = u.id
            WHERE e.hq_id = $1
            ORDER BY fr.created_at DESC
            "#,
        )
        .bind(hq_id)
        .fetch_all(&state.db_pool)
        .await
    };

    let reports = reports.map_err(|e| {
        tracing::error!("get_fault_reports failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(reports))
}

// PUT /api/v1/base/equipment/fault-reports/:id/resolve
pub async fn resolve_fault_report_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(id): Path<Uuid>,
    Json(payload): Json<ResolveFaultPayload>,
) -> Result<StatusCode, StatusCode> {
    let hq_id = claims.hq_id;

    let user_id: Option<Uuid> = sqlx::query_scalar!(
        "SELECT id FROM users WHERE email = $1",
        claims.sub
    )
    .fetch_optional(&state.db_pool)
    .await
    .unwrap_or(None);

    let mut tx = state.db_pool.begin().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Security: First verify the fault report's equipment belongs to caller's HQ
    let owned: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM equipment_fault_reports fr
            JOIN equipment e ON fr.equipment_id = e.id
            WHERE fr.id = $1 AND e.hq_id = $2 AND fr.resolved_at IS NULL
        )
        "#,
    )
    .bind(id)
    .bind(hq_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap_or(false);

    if !owned {
        return Err(StatusCode::NOT_FOUND);
    }

    let equipment_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        UPDATE equipment_fault_reports
        SET resolved_at = NOW(), resolved_by = $1, resolution_notes = $2
        WHERE id = $3 AND resolved_at IS NULL
        RETURNING equipment_id
        "#,
    )
    .bind(user_id)
    .bind(&payload.resolution_notes)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("resolve_fault_report failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::NOT_FOUND)?;

    // If no more open faults, set equipment back to idle
    let open_faults: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM equipment_fault_reports WHERE equipment_id = $1 AND resolved_at IS NULL",
        equipment_id
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap_or(Some(1))
    .unwrap_or(1);

    if open_faults == 0 {
        let _ = sqlx::query!(
            "UPDATE equipment SET status = 'idle', updated_at = NOW() WHERE id = $1 AND status = 'fault'",
            equipment_id
        )
        .execute(&mut *tx)
        .await;
    }

    tx.commit().await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::OK)
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, put};
    axum::Router::new()
        .route("/api/v1/base/equipment", get(get_base_equipment_handler).post(create_equipment_handler))
        .route("/api/v1/base/equipment/:id/status", put(update_equipment_status_handler))
        .route("/api/v1/base/equipment/fault-reports", get(get_fault_reports_handler).post(create_fault_report_handler))
        .route("/api/v1/base/equipment/fault-reports/:id/resolve", put(resolve_fault_report_handler))
        .route("/api/v1/hq/equipment", get(get_hq_equipment_handler))
        .route("/api/v1/hq/equipment/stats", get(get_equipment_stats_handler))
}
