/*
 * src/handlers/trial_class.rs
 * 职责: 试听课管理 (P7: 迁移至 AppError)
 */
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use super::{AppError, AppResult, AppState};
use crate::models::Claims;

#[derive(Serialize)]
pub struct TrialClassItem {
    pub id: uuid::Uuid,
    pub base_id: uuid::Uuid,
    pub lead_id: Option<uuid::Uuid>,
    pub student_name: String,
    pub student_age: Option<i32>,
    pub student_grade: Option<String>,
    pub parent_name: String,
    pub parent_phone: String,
    pub parent_wechat: Option<String>,
    pub scheduled_at: String,
    pub duration: i32,
    pub teacher_id: Option<uuid::Uuid>,
    pub teacher_name: Option<String>,
    pub classroom: Option<String>,
    pub course_type: Option<String>,
    pub status: String,
    pub student_performance: Option<i32>,
    pub parent_satisfaction: Option<i32>,
    pub conversion_intent: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Deserialize)]
pub struct CreateTrialClassPayload {
    pub lead_id: Option<uuid::Uuid>,
    pub student_name: String,
    pub student_age: Option<i32>,
    pub student_grade: Option<String>,
    pub parent_name: String,
    pub parent_phone: String,
    pub parent_wechat: Option<String>,
    pub scheduled_at: String,
    pub duration: Option<i32>,
    pub teacher_id: Option<uuid::Uuid>,
    pub classroom: Option<String>,
    pub course_type: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateTrialClassPayload {
    pub scheduled_at: Option<String>,
    pub duration: Option<i32>,
    pub teacher_id: Option<uuid::Uuid>,
    pub classroom: Option<String>,
    pub course_type: Option<String>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
pub struct TrialClassFeedback {
    pub feedback: String,
    pub student_performance: i32,
    pub parent_satisfaction: i32,
    pub conversion_intent: String,
}

#[derive(Deserialize)]
pub struct TrialClassQuery {
    pub status: Option<String>,
}

#[derive(sqlx::FromRow)]
struct TrialClassRow {
    id: uuid::Uuid,
    base_id: uuid::Uuid,
    lead_id: Option<uuid::Uuid>,
    student_name: String,
    student_age: Option<i32>,
    student_grade: Option<String>,
    parent_name: String,
    parent_phone: String,
    parent_wechat: Option<String>,
    scheduled_at: chrono::DateTime<chrono::Utc>,
    duration: i32,
    teacher_id: Option<uuid::Uuid>,
    teacher_name: Option<String>,
    classroom: Option<String>,
    course_type: Option<String>,
    status: String,
    student_performance: Option<i32>,
    parent_satisfaction: Option<i32>,
    conversion_intent: Option<String>,
    notes: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
}

fn row_to_item(row: TrialClassRow) -> TrialClassItem {
    TrialClassItem {
        id: row.id, base_id: row.base_id, lead_id: row.lead_id,
        student_name: row.student_name, student_age: row.student_age,
        student_grade: row.student_grade, parent_name: row.parent_name,
        parent_phone: row.parent_phone, parent_wechat: row.parent_wechat,
        scheduled_at: row.scheduled_at.to_rfc3339(), duration: row.duration,
        teacher_id: row.teacher_id, teacher_name: row.teacher_name,
        classroom: row.classroom, course_type: row.course_type, status: row.status,
        student_performance: row.student_performance,
        parent_satisfaction: row.parent_satisfaction,
        conversion_intent: row.conversion_intent, notes: row.notes,
        created_at: row.created_at.to_rfc3339(),
    }
}

const TRIAL_CLASS_SELECT: &str = r#"
    SELECT
        tc.id, tc.base_id, tc.lead_id,
        tc.student_name, tc.student_age, tc.student_grade,
        tc.parent_name, tc.parent_phone, tc.parent_wechat,
        tc.scheduled_at, tc.duration, tc.teacher_id,
        u.full_name as teacher_name,
        tc.classroom, tc.course_type, tc.status,
        tc.student_performance, tc.parent_satisfaction,
        tc.conversion_intent, tc.notes, tc.created_at
    FROM trial_classes tc
    LEFT JOIN users u ON tc.teacher_id = u.id
"#;

pub async fn get_trial_classes_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(params): Query<TrialClassQuery>,
) -> AppResult<Json<Vec<TrialClassItem>>> {
    if !claims.roles.iter().any(|r| r.starts_with("role.base.")) {
        return Err(AppError::Forbidden("base role required".to_string()));
    }
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let rows = if let Some(ref status_val) = params.status {
        sqlx::query_as::<_, TrialClassRow>(&format!("{} WHERE tc.base_id = $1 AND tc.status = $2 ORDER BY tc.scheduled_at DESC", TRIAL_CLASS_SELECT))
            .bind(base_id).bind(status_val).fetch_all(&state.db_pool).await?
    } else {
        sqlx::query_as::<_, TrialClassRow>(&format!("{} WHERE tc.base_id = $1 ORDER BY tc.scheduled_at DESC", TRIAL_CLASS_SELECT))
            .bind(base_id).fetch_all(&state.db_pool).await?
    };

    Ok(Json(rows.into_iter().map(row_to_item).collect()))
}

pub async fn create_trial_class_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateTrialClassPayload>,
) -> AppResult<Json<serde_json::Value>> {
    if !claims.roles.iter().any(|r| r.starts_with("role.base.")) {
        return Err(AppError::Forbidden("base role required".to_string()));
    }
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let scheduled_at = chrono::DateTime::parse_from_rfc3339(&payload.scheduled_at)
        .map_err(|_| AppError::BadRequest("invalid scheduled_at format".to_string()))?
        .with_timezone(&chrono::Utc);

    let trial_class_id = uuid::Uuid::new_v4();

    sqlx::query(
        r#"
        INSERT INTO trial_classes (
            id, base_id, lead_id, student_name, student_age, student_grade,
            parent_name, parent_phone, parent_wechat,
            scheduled_at, duration, teacher_id, classroom, course_type,
            status, notes, created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
        "#,
    )
    .bind(trial_class_id).bind(base_id).bind(payload.lead_id)
    .bind(&payload.student_name).bind(payload.student_age).bind(&payload.student_grade)
    .bind(&payload.parent_name).bind(&payload.parent_phone).bind(&payload.parent_wechat)
    .bind(scheduled_at).bind(payload.duration.unwrap_or(60))
    .bind(payload.teacher_id).bind(&payload.classroom).bind(&payload.course_type)
    .bind("pending").bind(&payload.notes)
    .bind(uuid::Uuid::parse_str(&claims.sub).unwrap_or_default())
    .execute(&state.db_pool)
    .await?;

    // Auto-create customer if not exists (best-effort)
    let existing = sqlx::query_scalar::<_, uuid::Uuid>(
        "SELECT id FROM customers WHERE phone_number = $1 AND base_id = $2"
    )
    .bind(&payload.parent_phone).bind(base_id)
    .fetch_optional(&state.db_pool).await.unwrap_or(None);

    if existing.is_none() {
        let _ = sqlx::query(
            r#"
            INSERT INTO customers (id, hq_id, base_id, name, phone_number, wechat_openid,
                customer_type, lead_source, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, 'prospect', 'trial_class', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
            "#,
        )
        .bind(uuid::Uuid::new_v4()).bind(claims.hq_id).bind(base_id)
        .bind(&payload.parent_name).bind(&payload.parent_phone).bind(&payload.parent_wechat)
        .execute(&state.db_pool).await;
    }

    Ok(Json(serde_json::json!({ "id": trial_class_id, "message": "Trial class created successfully" })))
}

pub async fn get_trial_class_handler(
    State(state): State<AppState>,
    _claims: Claims,
    Path(trial_class_id): Path<uuid::Uuid>,
) -> AppResult<Json<TrialClassItem>> {
    let row = sqlx::query_as::<_, TrialClassRow>(&format!("{} WHERE tc.id = $1", TRIAL_CLASS_SELECT))
        .bind(trial_class_id)
        .fetch_optional(&state.db_pool)
        .await?
        .ok_or_else(|| AppError::NotFound("trial class not found".to_string()))?;

    Ok(Json(row_to_item(row)))
}

pub async fn update_trial_class_handler(
    State(state): State<AppState>,
    _claims: Claims,
    Path(trial_class_id): Path<uuid::Uuid>,
    Json(payload): Json<UpdateTrialClassPayload>,
) -> AppResult<StatusCode> {
    let scheduled_at = if let Some(ref dt_str) = payload.scheduled_at {
        Some(
            chrono::DateTime::parse_from_rfc3339(dt_str)
                .map_err(|_| AppError::BadRequest("invalid scheduled_at format".to_string()))?
                .with_timezone(&chrono::Utc),
        )
    } else {
        None
    };

    sqlx::query(
        r#"
        UPDATE trial_classes
        SET scheduled_at = COALESCE($1, scheduled_at),
            duration = COALESCE($2, duration),
            teacher_id = COALESCE($3, teacher_id),
            classroom = COALESCE($4, classroom),
            course_type = COALESCE($5, course_type),
            status = COALESCE($6, status),
            notes = COALESCE($7, notes),
            updated_at = CURRENT_TIMESTAMP
        WHERE id = $8
        "#,
    )
    .bind(scheduled_at).bind(payload.duration).bind(payload.teacher_id)
    .bind(&payload.classroom).bind(&payload.course_type)
    .bind(&payload.status).bind(&payload.notes).bind(trial_class_id)
    .execute(&state.db_pool).await?;

    Ok(StatusCode::OK)
}

pub async fn add_trial_class_feedback_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(trial_class_id): Path<uuid::Uuid>,
    Json(payload): Json<TrialClassFeedback>,
) -> AppResult<StatusCode> {
    sqlx::query(
        r#"
        UPDATE trial_classes
        SET feedback = $1,
            student_performance = $2,
            parent_satisfaction = $3,
            conversion_intent = $4,
            status = 'completed',
            updated_at = CURRENT_TIMESTAMP
        WHERE id = $5
        "#,
    )
    .bind(&payload.feedback).bind(payload.student_performance)
    .bind(payload.parent_satisfaction).bind(&payload.conversion_intent)
    .bind(trial_class_id)
    .execute(&state.db_pool).await?;

    if payload.conversion_intent == "high" || payload.conversion_intent == "medium" {
        #[derive(sqlx::FromRow)]
        struct TrialInfo {
            base_id: uuid::Uuid,
            lead_id: Option<uuid::Uuid>,
            parent_name: String,
            parent_phone: String,
            parent_wechat: Option<String>,
        }

        let tc = sqlx::query_as::<_, TrialInfo>(
            "SELECT base_id, lead_id, parent_name, parent_phone, parent_wechat FROM trial_classes WHERE id = $1"
        )
        .bind(trial_class_id)
        .fetch_optional(&state.db_pool)
        .await?;

        if let Some(tc) = tc {
            let existing_id = sqlx::query_scalar::<_, uuid::Uuid>(
                "SELECT id FROM customers WHERE phone_number = $1 AND base_id = $2"
            )
            .bind(&tc.parent_phone).bind(tc.base_id)
            .fetch_optional(&state.db_pool).await?;

            let customer_id = if let Some(id) = existing_id {
                id
            } else {
                let new_id = uuid::Uuid::new_v4();
                sqlx::query(
                    r#"
                    INSERT INTO customers (id, hq_id, base_id, name, phone_number, wechat_openid, created_at, updated_at)
                    VALUES ($1, $2, $3, $4, $5, $6, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
                    "#,
                )
                .bind(new_id).bind(claims.hq_id).bind(tc.base_id)
                .bind(&tc.parent_name).bind(&tc.parent_phone).bind(&tc.parent_wechat)
                .execute(&state.db_pool).await?;
                new_id
            };

            if let Some(lead_id) = tc.lead_id {
                sqlx::query(
                    r#"
                    UPDATE leads
                    SET status = 'converted',
                        converted_to_customer_id = $1,
                        converted_at = CURRENT_TIMESTAMP,
                        updated_at = CURRENT_TIMESTAMP
                    WHERE id = $2 AND converted_to_customer_id IS NULL
                    "#,
                )
                .bind(customer_id).bind(lead_id)
                .execute(&state.db_pool).await?;
            }
        }
    }

    Ok(StatusCode::OK)
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/api/v1/base/trial-classes", get(get_trial_classes_handler).post(create_trial_class_handler))
        .route("/api/v1/base/trial-classes/:id", get(get_trial_class_handler).put(update_trial_class_handler))
        .route("/api/v1/base/trial-classes/:id/feedback", post(add_trial_class_feedback_handler))
}
