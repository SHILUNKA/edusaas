/*
 * src/handlers/enrollment.rs — 学员报名管理 (P6: 迁移至 AppError)
 */

use axum::{
    extract::{State, Path},
    http::StatusCode,
    Json,
};
use sqlx::Row;
use uuid::Uuid;

use super::{AppError, AppResult, AppState};
use crate::models::{
    Claims, ClassEnrollment, CreateEnrollmentPayload, UpdateEnrollmentPayload,
    MembershipTierType, EnrollmentDetail,
};

pub async fn create_enrollment_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateEnrollmentPayload>,
) -> AppResult<Json<ClassEnrollment>> {
    let hq_id = claims.hq_id;
    let _base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;
    let mut tx = state.db_pool.begin().await?;

    let exists = sqlx::query(
        "SELECT id FROM class_enrollments WHERE class_id=$1 AND participant_id=$2",
    )
    .bind(payload.class_id)
    .bind(payload.participant_id)
    .fetch_optional(&mut *tx)
    .await
    .unwrap_or(None);
    if exists.is_some() {
        return Err(AppError::Conflict("学员已报名该课".into()));
    }

    let customer_id: Uuid = sqlx::query_scalar(
        "SELECT customer_id FROM participants WHERE id=$1",
    )
    .bind(payload.participant_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| AppError::NotFound("学员不存在".into()))?;

    let new_enrollment = sqlx::query_as::<_, ClassEnrollment>(
        "INSERT INTO class_enrollments (hq_id, class_id, participant_id, customer_id, customer_membership_id, status) VALUES ($1, $2, $3, $4, $5, 'enrolled') RETURNING *",
    )
    .bind(hq_id)
    .bind(payload.class_id)
    .bind(payload.participant_id)
    .bind(customer_id)
    .bind(payload.customer_membership_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(new_enrollment))
}

pub async fn get_enrollments_for_class_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(class_id): Path<Uuid>,
) -> AppResult<Json<Vec<EnrollmentDetail>>> {
    let _base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

    let enrollments = sqlx::query_as::<_, EnrollmentDetail>(
        r#"
        SELECT
            e.id, e.hq_id, e.participant_id, e.status, e.created_at,
            p.name AS participant_name, p.avatar_url AS participant_avatar, p.gender AS participant_gender
        FROM class_enrollments e
        JOIN participants p ON e.participant_id = p.id
        WHERE e.class_id = $1 AND e.hq_id = $2
        ORDER BY p.name ASC
        "#,
    )
    .bind(class_id)
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(enrollments))
}

pub async fn complete_enrollment_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(enrollment_id): Path<Uuid>,
    Json(payload): Json<UpdateEnrollmentPayload>,
) -> AppResult<Json<ClassEnrollment>> {
    let hq_id = claims.hq_id;
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;
    let user_id_uuid = Uuid::parse_str(&claims.sub).unwrap_or_default();

    let mut tx = state.db_pool.begin().await?;

    let row = sqlx::query(
        r#"
        SELECT e.participant_id, e.status, e.customer_membership_id, cl.course_id
        FROM class_enrollments e
        JOIN classes cl ON e.class_id = cl.id
        WHERE e.id = $1 AND cl.base_id = $2 AND e.hq_id = $3
        FOR UPDATE OF e
        "#,
    )
    .bind(enrollment_id)
    .bind(base_id)
    .bind(hq_id)
    .fetch_optional(&mut *tx)
    .await
    .unwrap_or(None)
    .ok_or_else(|| AppError::NotFound("报名记录不存在".into()))?;

    let current_status: String = row.get("status");
    if matches!(current_status.as_str(), "completed" | "absent" | "leave") {
        return Err(AppError::Conflict("报名状态已终态，不可重复操作".into()));
    }

    let new_status = payload.status.as_str();
    let updated_enrollment = sqlx::query_as::<_, ClassEnrollment>(
        "UPDATE class_enrollments SET status = $1, teacher_feedback = $2 WHERE id = $3 RETURNING *",
    )
    .bind(new_status)
    .bind(&payload.teacher_feedback)
    .bind(enrollment_id)
    .fetch_one(&mut *tx)
    .await?;

    let cm_id: Option<Uuid> = row.get("customer_membership_id");
    let course_id: Uuid = row.get("course_id");
    let pid: Uuid = row.get("participant_id");

    if matches!(new_status, "completed" | "absent") {
        if let Some(cmid) = cm_id {
            let membership_info = sqlx::query(
                r#"
                SELECT mt.tier_type, mt.price_in_cents, mt.usage_count, mt.name_key
                FROM membership_tiers mt
                JOIN customer_memberships cm ON mt.id = cm.tier_id
                WHERE cm.id = $1
                "#,
            )
            .bind(cmid)
            .fetch_optional(&mut *tx)
            .await
            .unwrap_or(None);

            if let Some(info) = membership_info {
                let tier_type: MembershipTierType = info.get("tier_type");
                let price_total: i32 = info.get("price_in_cents");
                let usage_total: Option<i32> = info.get("usage_count");
                let tier_name: String = info.get("name_key");

                if tier_type == MembershipTierType::UsageBased {
                    sqlx::query(
                        "UPDATE customer_memberships SET remaining_uses = remaining_uses - 1 WHERE id = $1",
                    )
                    .bind(cmid)
                    .execute(&mut *tx)
                    .await
                    .ok();
                }

                let revenue_amount = if tier_type == MembershipTierType::UsageBased {
                    usage_total.filter(|&c| c > 0).map(|c| price_total / c).unwrap_or(0)
                } else {
                    0
                };

                let desc = format!(
                    "消课: {} (卡种: {})",
                    if new_status == "completed" { "正常上课" } else { "旷课扣费" },
                    tier_name
                );

                sqlx::query(
                    r#"
                    INSERT INTO financial_transactions
                    (hq_id, base_id, amount_in_cents, transaction_type, category, related_entity_id, description, created_by, debit_subject, credit_subject)
                    VALUES ($1, $2, $3, 'usage', 'course_revenue', $4, $5, $6, 'contract_liability', 'revenue')
                    "#,
                )
                .bind(hq_id)
                .bind(base_id)
                .bind(revenue_amount)
                .bind(enrollment_id)
                .bind(desc)
                .bind(user_id_uuid)
                .execute(&mut *tx)
                .await
                .ok();
            }
        }

        let materials: Vec<(Uuid, i32)> = sqlx::query_as(
            "SELECT material_id, quantity_required FROM course_required_materials WHERE course_id = $1",
        )
        .bind(course_id)
        .fetch_all(&mut *tx)
        .await
        .unwrap_or_default();

        for (mid, qty) in materials {
            sqlx::query(
                "INSERT INTO material_stock_changes (material_id, base_id, change_amount, reason_key) VALUES ($1, $2, $3, 'consumption')",
            )
            .bind(mid)
            .bind(base_id)
            .bind(-(qty as i32))
            .execute(&mut *tx)
            .await
            .ok();
        }
    }

    if new_status == "completed" {
        let points: i32 = sqlx::query_scalar("SELECT points_awarded FROM courses WHERE id = $1")
            .bind(course_id)
            .fetch_one(&mut *tx)
            .await
            .unwrap_or(0);
        if points > 0 {
            sqlx::query(
                "INSERT INTO point_transactions (participant_id, hq_id, points_change, reason_key) VALUES ($1, $2, $3, 'course')",
            )
            .bind(pid)
            .bind(hq_id)
            .bind(points)
            .execute(&mut *tx)
            .await
            .ok();
            sqlx::query(
                "UPDATE participant_profiles SET current_total_points = current_total_points + $1 WHERE participant_id = $2",
            )
            .bind(points)
            .bind(pid)
            .execute(&mut *tx)
            .await
            .ok();
        }
    }

    tx.commit().await?;
    Ok(Json(updated_enrollment))
}

pub async fn delete_enrollment_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(enrollment_id): Path<Uuid>,
) -> AppResult<StatusCode> {
    sqlx::query("DELETE FROM class_enrollments WHERE id = $1 AND hq_id = $2")
        .bind(enrollment_id)
        .bind(claims.hq_id)
        .execute(&state.db_pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post, patch, delete};
    axum::Router::new()
        .route("/api/v1/enrollments", post(create_enrollment_handler))
        .route("/api/v1/classes/:id/enrollments", get(get_enrollments_for_class_handler))
        .route("/api/v1/enrollments/:id/complete", patch(complete_enrollment_handler))
        .route("/api/v1/enrollments/:id", delete(delete_enrollment_handler))
}
