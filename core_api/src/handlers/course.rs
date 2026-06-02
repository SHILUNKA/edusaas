/*
 * src/handlers/course.rs — 课程管理 (P6: 迁移至 AppError)
 */

use axum::{
    extract::{State, Path},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use super::{AppError, AppResult, AppState, toggle_status_common};
use crate::models::{Claims, Course, CreateCoursePayload, UpdateStatusPayload, UpdateCoursePayload};

pub async fn get_courses_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<Course>>> {
    let courses = sqlx::query_as::<_, Course>(
        "SELECT * FROM courses WHERE hq_id = $1 ORDER BY name_key ASC",
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;
    Ok(Json(courses))
}

pub async fn create_course_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateCoursePayload>,
) -> AppResult<Json<Course>> {
    if !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("仅 HQ 管理员可创建课程".into()));
    }

    let new_course = sqlx::query_as::<_, Course>(
        r#"
        INSERT INTO courses (
            hq_id, name_key, description_key, target_audience_key,
            default_duration_minutes, points_awarded, prerequisite_course_id,
            cover_url, introduction
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING *
        "#,
    )
    .bind(claims.hq_id)
    .bind(&payload.name_key)
    .bind(payload.description_key)
    .bind(payload.target_audience_key)
    .bind(payload.default_duration_minutes.unwrap_or(60))
    .bind(payload.points_awarded.unwrap_or(0))
    .bind(payload.prerequisite_course_id)
    .bind(payload.cover_url)
    .bind(payload.introduction)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(new_course))
}

pub async fn update_course_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateCoursePayload>,
) -> AppResult<Json<Course>> {
    if !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("仅 HQ 管理员可更新课程".into()));
    }

    let updated = sqlx::query_as::<_, Course>(
        r#"
        UPDATE courses SET
            name_key = $1, description_key = $2, target_audience_key = $3,
            default_duration_minutes = $4, points_awarded = $5,
            cover_url = $6, introduction = $7
        WHERE id = $8 AND hq_id = $9
        RETURNING *
        "#,
    )
    .bind(&payload.name_key)
    .bind(payload.description_key)
    .bind(payload.target_audience_key)
    .bind(payload.default_duration_minutes)
    .bind(payload.points_awarded)
    .bind(payload.cover_url)
    .bind(payload.introduction)
    .bind(id)
    .bind(claims.hq_id)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(updated))
}

pub async fn toggle_course_status_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateStatusPayload>,
) -> AppResult<StatusCode> {
    if !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("仅 HQ 管理员可变更课程状态".into()));
    }
    toggle_status_common(&state.db_pool, "courses", id, claims.hq_id, payload.is_active).await
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{post, put, patch};
    axum::Router::new()
        .route("/api/v1/courses", post(create_course_handler).get(get_courses_handler))
        .route("/api/v1/courses/:id", put(update_course_handler))
        .route("/api/v1/courses/:id/status", patch(toggle_course_status_handler))
}
