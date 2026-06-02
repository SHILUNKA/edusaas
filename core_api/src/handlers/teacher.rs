/*
 * src/handlers/teacher.rs
 * 职责: 教师管理 (P7: 迁移至 AppError)
 */

use axum::{extract::State, Json};
use uuid::Uuid;

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, Teacher};

pub async fn get_base_teachers_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<Teacher>>> {
    let hq_id = claims.hq_id;
    let base_id = claims.base_id.ok_or_else(|| {
        tracing::warn!("User {} without base_id tried to access base-specific teachers", claims.sub);
        AppError::Forbidden("base_id required".to_string())
    })?;

    let teachers = sqlx::query_as::<_, Teacher>(
        r#"
        SELECT t.*, u.full_name
        FROM teachers t
        JOIN users u ON t.user_id = u.id
        WHERE t.hq_id = $1 AND t.base_id = $2 AND t.is_active = true
        "#,
    )
    .bind(hq_id)
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(teachers))
}

pub async fn get_teacher_dashboard_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<crate::models::TeacherDashboardResponse>> {
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)?;
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let teacher_id: Option<Uuid> = sqlx::query_scalar::<_, Uuid>(
        "SELECT user_id FROM teachers WHERE user_id = $1 AND base_id = $2"
    )
    .bind(user_id)
    .bind(base_id)
    .fetch_optional(&state.db_pool)
    .await?;

    let mut today_class_count = 0i64;
    let mut month_lesson_count = 0i64;
    let mut upcoming_classes = Vec::new();

    if let Some(tid) = teacher_id {
        today_class_count = sqlx::query_scalar::<_, i64>(
            r#"
            SELECT COUNT(*) FROM classes c
            JOIN class_teachers ct ON c.id = ct.class_id
            WHERE ct.teacher_id = $1 AND c.start_time >= CURRENT_DATE AND c.start_time < CURRENT_DATE + INTERVAL '1 day'
            "#
        )
        .bind(tid)
        .fetch_one(&state.db_pool)
        .await
        .unwrap_or(0);

        month_lesson_count = sqlx::query_scalar::<_, i64>(
            r#"
            SELECT COUNT(*) FROM classes c
            JOIN class_teachers ct ON c.id = ct.class_id
            WHERE ct.teacher_id = $1 AND c.start_time >= date_trunc('month', CURRENT_DATE)
            AND c.start_time < date_trunc('month', CURRENT_DATE) + INTERVAL '1 month'
            "#
        )
        .bind(tid)
        .fetch_one(&state.db_pool)
        .await
        .unwrap_or(0);

        upcoming_classes = sqlx::query_as::<_, crate::models::UpcomingClass>(
            r#"
            SELECT
                c.id,
                co.name as course_name,
                c.start_time,
                c.end_time,
                r.name as room_name,
                c.max_capacity,
                (SELECT COUNT(*) FROM class_enrollments ce WHERE ce.class_id = c.id) as enrolled_count
            FROM classes c
            JOIN class_teachers ct ON c.id = ct.class_id
            JOIN courses co ON c.course_id = co.id
            JOIN rooms r ON c.room_id = r.id
            WHERE ct.teacher_id = $1 AND c.end_time > NOW()
            ORDER BY c.start_time ASC
            LIMIT 5
            "#
        )
        .bind(tid)
        .fetch_all(&state.db_pool)
        .await?;
    }

    let pending_leads_count: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM leads WHERE assigned_to = $1 AND status IN ('new', 'following')"
    )
    .bind(user_id)
    .fetch_one(&state.db_pool)
    .await
    .unwrap_or(0);

    Ok(Json(crate::models::TeacherDashboardResponse {
        stats: crate::models::TeacherDashboardStats {
            today_class_count,
            pending_leads_count,
            month_lesson_count,
        },
        upcoming_classes,
    }))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route("/api/v1/base/teachers", get(get_base_teachers_handler))
        .route("/api/v1/teacher/dashboard", get(get_teacher_dashboard_handler))
}
