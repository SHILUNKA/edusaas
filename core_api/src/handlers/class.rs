/*
 * src/handlers/class.rs — 排课管理 (P6: 迁移至 AppError)
 */

use axum::{
    extract::{State, Query, Path},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use sqlx::QueryBuilder;
use uuid::Uuid;
use chrono::{DateTime, Utc, Duration};

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, Class, CreateClassPayload, ClassDetail};

#[derive(Debug, Deserialize)]
pub struct GetClassesQuery {
    pub date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateClassPayload {
    pub teacher_ids: Option<Vec<Uuid>>,
    pub room_id: Option<Uuid>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
}

pub async fn get_base_classes_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(query): Query<GetClassesQuery>,
) -> AppResult<Json<Vec<ClassDetail>>> {
    let hq_id = claims.hq_id;
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

    let mut qb: QueryBuilder<sqlx::Postgres> = QueryBuilder::new(
        r#"
        SELECT
            c.id, c.hq_id, c.base_id, c.course_id, c.room_id, c.start_time, c.end_time, c.max_capacity, c.status,
            co.name_key AS course_name_key,
            r.name AS room_name,
            r.layout_rows AS room_rows,
            r.layout_columns AS room_columns,
            STRING_AGG(DISTINCT u.full_name, ', ') AS teacher_names
        FROM classes c
        LEFT JOIN courses co ON c.course_id = co.id
        LEFT JOIN rooms r ON c.room_id = r.id
        LEFT JOIN class_teachers ct ON c.id = ct.class_id
        LEFT JOIN teachers t ON ct.teacher_id = t.user_id
        LEFT JOIN users u ON t.user_id = u.id
        WHERE c.hq_id =
        "#,
    );
    qb.push_bind(hq_id);
    qb.push(" AND c.base_id = ");
    qb.push_bind(base_id);

    if let Some(date_filter) = query.date {
        if date_filter == "today" {
            qb.push(" AND c.start_time::date = CURRENT_DATE ");
        }
    }
    qb.push(" GROUP BY c.id, co.name_key, r.name, r.layout_rows, r.layout_columns ORDER BY c.start_time ASC ");

    let classes = qb.build_query_as::<ClassDetail>()
        .fetch_all(&state.db_pool)
        .await?;

    Ok(Json(classes))
}

pub async fn create_base_class_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateClassPayload>,
) -> AppResult<Json<Vec<Class>>> {
    let hq_id = claims.hq_id;
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

    let recurrence = payload.recurrence_type.as_deref().unwrap_or("none");
    let count = if recurrence == "none" { 1 } else { payload.repeat_count.unwrap_or(1) };
    if count > 50 {
        return Err(AppError::BadRequest("重复次数不能超过 50".into()));
    }

    let mut created = Vec::new();
    let mut tx = state.db_pool.begin().await?;

    for i in 0..count {
        let days_offset = match recurrence {
            "weekly" => i * 7,
            "biweekly" => i * 14,
            _ => 0,
        };
        let start = payload.start_time + Duration::days(days_offset as i64);
        let end = payload.end_time + Duration::days(days_offset as i64);

        let new_class = sqlx::query_as::<_, Class>(
            r#"
            INSERT INTO classes (hq_id, base_id, course_id, room_id, start_time, end_time, max_capacity, status)
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'scheduled')
            RETURNING *
            "#,
        )
        .bind(hq_id)
        .bind(base_id)
        .bind(payload.course_id)
        .bind(payload.room_id)
        .bind(start)
        .bind(end)
        .bind(payload.max_capacity)
        .fetch_one(&mut *tx)
        .await?;

        for teacher_id in &payload.teacher_ids {
            sqlx::query("INSERT INTO class_teachers (class_id, teacher_id) VALUES ($1, $2)")
                .bind(new_class.id)
                .bind(teacher_id)
                .execute(&mut *tx)
                .await?;
        }

        created.push(new_class);
    }

    tx.commit().await?;
    Ok(Json(created))
}

pub async fn update_class_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(class_id): Path<Uuid>,
    Json(payload): Json<UpdateClassPayload>,
) -> AppResult<StatusCode> {
    let hq_id = claims.hq_id;
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

    let mut tx = state.db_pool.begin().await?;

    if payload.room_id.is_some() || payload.start_time.is_some() || payload.end_time.is_some() {
        let mut qb: QueryBuilder<sqlx::Postgres> = QueryBuilder::new("UPDATE classes SET ");
        let mut sep = qb.separated(", ");
        if let Some(rid) = payload.room_id { sep.push("room_id = "); sep.push_bind_unseparated(rid); }
        if let Some(st) = payload.start_time { sep.push("start_time = "); sep.push_bind_unseparated(st); }
        if let Some(et) = payload.end_time { sep.push("end_time = "); sep.push_bind_unseparated(et); }
        qb.push(" WHERE id = "); qb.push_bind(class_id);
        qb.push(" AND hq_id = "); qb.push_bind(hq_id);
        qb.push(" AND base_id = "); qb.push_bind(base_id);
        qb.build().execute(&mut *tx).await?;
    }

    if let Some(teacher_ids) = payload.teacher_ids {
        sqlx::query("DELETE FROM class_teachers WHERE class_id = $1")
            .bind(class_id)
            .execute(&mut *tx)
            .await?;
        for tid in teacher_ids {
            sqlx::query("INSERT INTO class_teachers (class_id, teacher_id) VALUES ($1, $2)")
                .bind(class_id)
                .bind(tid)
                .execute(&mut *tx)
                .await?;
        }
    }

    tx.commit().await?;
    Ok(StatusCode::OK)
}

pub async fn delete_class_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(class_id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let hq_id = claims.hq_id;
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

    let result = sqlx::query(
        "DELETE FROM classes WHERE id = $1 AND hq_id = $2 AND base_id = $3",
    )
    .bind(class_id)
    .bind(hq_id)
    .bind(base_id)
    .execute(&state.db_pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("课程不存在".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{post, patch};
    axum::Router::new()
        .route("/api/v1/base/classes", post(create_base_class_handler).get(get_base_classes_handler))
        .route("/api/v1/base/classes/:id", patch(update_class_handler).delete(delete_class_handler))
}
