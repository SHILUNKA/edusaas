/*
 * src/handlers/schedule_ai.rs
 * 职责: 智能排课 (AI Bridge) & 教师配置 (P7: 迁移至 AppError)
 */
use axum::{extract::{State, Path}, http::StatusCode, Json};
use uuid::Uuid;
use serde::{Deserialize, Serialize};
use serde_json::json;
use chrono::{Datelike, Utc, DateTime};

use super::{AppError, AppResult, AppState};
use crate::models::{
    Claims,
    TeacherSkill, TeacherAvailability,
    UpdateTeacherSkillsPayload, CreateAvailabilityPayload
};

#[derive(Serialize)]
struct AiRequest {
    base_id: Uuid,
    start_date: String,
    teachers: Vec<AiTeacher>,
    courses: Vec<AiCourse>,
    rooms: Vec<AiRoom>,
    density: i32,
}

#[derive(Serialize, sqlx::FromRow)]
struct AiTeacher { id: Uuid, name: String, skills: Vec<Uuid>, availability: Vec<TeacherAvailability> }

#[derive(Serialize, sqlx::FromRow)]
struct AiCourse { id: Uuid, name: String, duration: i32 }

#[derive(Serialize, sqlx::FromRow)]
struct AiRoom { id: Uuid, name: String, capacity: i32 }

#[derive(Deserialize)]
struct AiResponse {
    results: Vec<AiResultClass>,
}

#[derive(Deserialize)]
struct AiResultClass {
    course_id: Uuid,
    teacher_id: Uuid,
    room_id: Uuid,
    start_time: String,
    end_time: String,
}

#[derive(sqlx::FromRow)]
struct TeacherRow { id: Uuid, name: Option<String> }

pub async fn get_teacher_config_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(teacher_id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    super::verify_teacher_in_scope(&state.db_pool, &claims, teacher_id).await?;

    let skills = sqlx::query_as::<_, TeacherSkill>(
        "SELECT tqc.course_id, c.name_key as course_name FROM teacher_qualified_courses tqc JOIN courses c ON tqc.course_id = c.id WHERE tqc.teacher_id = $1"
    ).bind(teacher_id).fetch_all(&state.db_pool).await?;

    let availability = sqlx::query_as::<_, TeacherAvailability>(
        "SELECT * FROM teacher_availability WHERE teacher_id = $1 ORDER BY day_of_week ASC, start_time ASC"
    ).bind(teacher_id).fetch_all(&state.db_pool).await?;

    Ok(Json(json!({ "skills": skills, "availability": availability })))
}

pub async fn update_teacher_skills_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(teacher_id): Path<Uuid>,
    Json(payload): Json<UpdateTeacherSkillsPayload>,
) -> AppResult<StatusCode> {
    claims.require_hq_or_base_admin()?;
    super::verify_teacher_in_scope(&state.db_pool, &claims, teacher_id).await?;

    let mut tx = state.db_pool.begin().await?;

    sqlx::query("DELETE FROM teacher_qualified_courses WHERE teacher_id = $1")
        .bind(teacher_id).execute(&mut *tx).await?;

    for course_id in payload.course_ids {
        sqlx::query("INSERT INTO teacher_qualified_courses (teacher_id, course_id) VALUES ($1, $2)")
            .bind(teacher_id).bind(course_id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::OK)
}

pub async fn add_teacher_availability_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(teacher_id): Path<Uuid>,
    Json(payload): Json<CreateAvailabilityPayload>,
) -> AppResult<StatusCode> {
    super::verify_teacher_in_scope(&state.db_pool, &claims, teacher_id).await?;

    let start = chrono::NaiveTime::parse_from_str(&payload.start_time, "%H:%M")
        .map_err(|_| AppError::BadRequest("invalid start_time format, use HH:MM".to_string()))?;
    let end = chrono::NaiveTime::parse_from_str(&payload.end_time, "%H:%M")
        .map_err(|_| AppError::BadRequest("invalid end_time format, use HH:MM".to_string()))?;

    sqlx::query("INSERT INTO teacher_availability (teacher_id, day_of_week, start_time, end_time) VALUES ($1, $2, $3, $4)")
        .bind(teacher_id).bind(payload.day_of_week).bind(start).bind(end)
        .execute(&state.db_pool).await?;

    Ok(StatusCode::CREATED)
}

pub async fn delete_teacher_availability_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(availability_id): Path<Uuid>,
) -> AppResult<StatusCode> {
    // 排班按 availability_id 删除：作用域直接写进 WHERE，仅允许删除本租户
    // （HQ 全域 / 基地限本基地）教师名下的记录，杜绝跨基地/跨 HQ 删除。
    let result = sqlx::query(
        "DELETE FROM teacher_availability WHERE id = $1 AND teacher_id IN \
         (SELECT user_id FROM teachers WHERE hq_id = $2 AND ($3::uuid IS NULL OR base_id = $3))",
    )
    .bind(availability_id)
    .bind(claims.hq_id)
    .bind(claims.base_id)
    .execute(&state.db_pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::Forbidden("无权操作该排班或记录不存在".to_string()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn trigger_auto_schedule_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;
    let hq_id = claims.hq_id;

    let courses = sqlx::query_as::<_, AiCourse>(
        "SELECT id, name_key as name, default_duration_minutes as duration FROM courses WHERE hq_id = $1 AND is_active = true"
    )
    .bind(hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    let rooms = sqlx::query_as::<_, AiRoom>(
        "SELECT id, name, COALESCE(capacity, 10) as capacity FROM rooms WHERE base_id = $1"
    )
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await?;

    let raw_teachers = sqlx::query_as::<_, TeacherRow>(
        "SELECT t.user_id as id, u.full_name as name FROM teachers t JOIN users u ON t.user_id = u.id WHERE t.base_id = $1 AND t.is_active = true"
    )
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await?;

    let mut ai_teachers = Vec::new();
    for t in raw_teachers {
        let skills: Vec<Uuid> = sqlx::query_scalar(
            "SELECT course_id FROM teacher_qualified_courses WHERE teacher_id = $1"
        ).bind(t.id).fetch_all(&state.db_pool).await.unwrap_or_default();

        let availability = sqlx::query_as::<_, TeacherAvailability>(
            "SELECT * FROM teacher_availability WHERE teacher_id = $1"
        ).bind(t.id).fetch_all(&state.db_pool).await.unwrap_or_default();

        ai_teachers.push(AiTeacher { id: t.id, name: t.name.unwrap_or_default(), skills, availability });
    }

    let today = Utc::now().date_naive();
    let days_from_monday = today.weekday().num_days_from_monday();
    let monday = today - chrono::Duration::days(days_from_monday as i64);

    let payload = AiRequest {
        base_id,
        start_date: monday.to_string(),
        teachers: ai_teachers,
        courses,
        rooms,
        density: 3,
    };

    let client = reqwest::Client::new();
    let ai_res = client.post(format!("{}/schedule/generate", state.ai_api_url))
        .json(&payload)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("AI service unavailable: {}", e)))?;

    if !ai_res.status().is_success() {
        return Err(AppError::Internal("AI service returned error".to_string()));
    }

    let ai_data: AiResponse = ai_res.json().await
        .map_err(|e| AppError::Internal(format!("AI response parse failed: {}", e)))?;

    let mut tx = state.db_pool.begin().await?;
    let mut count = 0;

    for cls in ai_data.results {
        let start = DateTime::parse_from_rfc3339(&cls.start_time)
            .map_err(|_| AppError::BadRequest("invalid start_time from AI".to_string()))?
            .with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339(&cls.end_time)
            .map_err(|_| AppError::BadRequest("invalid end_time from AI".to_string()))?
            .with_timezone(&Utc);

        let class_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO classes (hq_id, base_id, course_id, room_id, start_time, end_time, max_capacity, status)
            VALUES ($1, $2, $3, $4, $5, $6, 10, 'scheduled')
            RETURNING id
            "#
        )
        .bind(hq_id).bind(base_id).bind(cls.course_id).bind(cls.room_id).bind(start).bind(end)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query("INSERT INTO class_teachers (class_id, teacher_id) VALUES ($1, $2)")
            .bind(class_id).bind(cls.teacher_id)
            .execute(&mut *tx)
            .await?;

        count += 1;
    }

    tx.commit().await?;

    Ok(Json(json!({
        "status": "success",
        "classes_created": count,
        "message": format!("AI 成功生成了 {} 节排课", count)
    })))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post, put, delete};
    axum::Router::new()
        .route("/api/v1/base/schedule/auto-generate", post(trigger_auto_schedule_handler))
        .route("/api/v1/teachers/:id/config", get(get_teacher_config_handler))
        .route("/api/v1/teachers/:id/skills", put(update_teacher_skills_handler))
        .route("/api/v1/teachers/:id/availability", post(add_teacher_availability_handler))
        .route("/api/v1/teachers/availability/:id", delete(delete_teacher_availability_handler))
}
