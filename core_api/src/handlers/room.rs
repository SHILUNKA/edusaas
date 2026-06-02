/*
 * src/handlers/room.rs — 教室管理 (P6: 迁移至 AppError)
 */

use axum::{
    extract::{State, Path},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, Room, CreateRoomPayload, UpdateRoomPayload};

pub async fn get_rooms_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<Room>>> {
    let is_hq = claims.roles.iter().any(|r| r == "role.hq.admin");
    let is_base = claims.roles.iter().any(|r| r == "role.base.admin");
    if !is_hq && !is_base {
        return Err(AppError::Forbidden("无访问权限".into()));
    }

    let rooms = if is_hq {
        sqlx::query_as::<_, Room>(
            "SELECT * FROM rooms WHERE hq_id = $1 ORDER BY base_id, name ASC",
        )
        .bind(claims.hq_id)
        .fetch_all(&state.db_pool)
        .await?
    } else {
        let base_id = claims.base_id
            .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;
        sqlx::query_as::<_, Room>(
            "SELECT * FROM rooms WHERE hq_id = $1 AND base_id = $2 ORDER BY name ASC",
        )
        .bind(claims.hq_id)
        .bind(base_id)
        .fetch_all(&state.db_pool)
        .await?
    };

    Ok(Json(rooms))
}

pub async fn create_room_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateRoomPayload>,
) -> AppResult<Json<Room>> {
    let is_hq = claims.roles.iter().any(|r| r == "role.hq.admin");
    let is_base = claims.roles.iter().any(|r| r == "role.base.admin");
    if !is_hq && !is_base {
        return Err(AppError::Forbidden("无创建权限".into()));
    }

    let final_base_id = if is_hq {
        payload.base_id
    } else {
        claims.base_id.ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?
    };

    let new_room = sqlx::query_as::<_, Room>(
        "INSERT INTO rooms (hq_id, base_id, name, capacity, layout_rows, layout_columns, is_schedulable) VALUES ($1, $2, $3, $4, $5, $6, true) RETURNING *",
    )
    .bind(claims.hq_id)
    .bind(final_base_id)
    .bind(&payload.name)
    .bind(payload.capacity)
    .bind(payload.layout_rows.unwrap_or(5))
    .bind(payload.layout_columns.unwrap_or(6))
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(new_room))
}

pub async fn update_room_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(room_id): Path<Uuid>,
    Json(payload): Json<UpdateRoomPayload>,
) -> AppResult<Json<Room>> {
    if claims.base_id.is_none() && !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("无更新权限".into()));
    }

    let updated = sqlx::query_as::<_, Room>(
        "UPDATE rooms SET name = $1, capacity = $2, layout_rows = $3, layout_columns = $4 WHERE id = $5 AND hq_id = $6 RETURNING *",
    )
    .bind(&payload.name)
    .bind(payload.capacity)
    .bind(payload.layout_rows)
    .bind(payload.layout_columns)
    .bind(room_id)
    .bind(claims.hq_id)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(updated))
}

pub async fn delete_room_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(room_id): Path<Uuid>,
) -> AppResult<StatusCode> {
    if claims.base_id.is_none() && !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("无删除权限".into()));
    }

    let active = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM classes WHERE room_id = $1 AND status = 'scheduled' AND start_time > NOW()",
    )
    .bind(room_id)
    .fetch_one(&state.db_pool)
    .await
    .unwrap_or(0);

    if active > 0 {
        return Err(AppError::Conflict("教室有进行中排课，不可删除".into()));
    }

    let res = sqlx::query("DELETE FROM rooms WHERE id = $1 AND hq_id = $2")
        .bind(room_id)
        .bind(claims.hq_id)
        .execute(&state.db_pool)
        .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("教室不存在".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, put};
    axum::Router::new()
        .route("/api/v1/rooms", get(get_rooms_handler).post(create_room_handler))
        .route("/api/v1/rooms/:id", put(update_room_handler).delete(delete_room_handler))
        .route("/api/v1/hq/rooms", get(get_rooms_handler).post(create_room_handler))
        .route("/api/v1/base/rooms", get(get_rooms_handler))
}
