/*
 * src/handlers/hq/mod.rs
 * 职责: 总部视图 — HQ 参与者统计
 */
pub mod dashboard;
pub mod content;

use axum::{extract::State, Json};
use super::{AppResult, AppState};
use crate::models::{Claims, ParticipantDetail, TenantParticipantStats};

pub async fn get_all_hq_participants(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<ParticipantDetail>>> {
    claims.require_hq_admin()?;

    let participants = sqlx::query_as::<_, ParticipantDetail>(
        r#"
        SELECT
            p.id, p.name, p.date_of_birth, p.gender,
            c.name AS customer_name,
            c.phone_number AS customer_phone,
            pp.current_total_points,
            hr.name_key AS rank_name_key,
            b.id as base_id,
            b.name as base_name,
            (
                SELECT MAX(cl.start_time)
                FROM class_enrollments ce
                JOIN classes cl ON ce.class_id = cl.id
                WHERE ce.participant_id = p.id
                  AND ce.status = 'completed'
            ) as last_class_time
        FROM participants p
        JOIN customers c ON p.customer_id = c.id
        LEFT JOIN bases b ON c.base_id = b.id
        LEFT JOIN participant_profiles pp ON p.id = pp.participant_id
        LEFT JOIN honor_ranks hr ON pp.current_honor_rank_id = hr.id
        WHERE p.hq_id = $1
        ORDER BY p.created_at DESC
        "#,
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(participants))
}

pub async fn get_hq_participant_stats(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<TenantParticipantStats>> {
    claims.require_hq_admin()?;

    let stats = sqlx::query_as::<_, TenantParticipantStats>(
        r#"
        SELECT
            (SELECT COUNT(*) FROM participants WHERE hq_id = $1) AS total_count,
            (SELECT COUNT(*) FROM participants
             WHERE hq_id = $1
             AND created_at >= date_trunc('month', CURRENT_DATE)) AS new_this_month,
            (SELECT COUNT(DISTINCT participant_id)
             FROM customer_memberships
             WHERE hq_id = $1 AND is_active = true AND participant_id IS NOT NULL) AS active_members
        "#,
    )
    .bind(claims.hq_id)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(stats))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route("/api/v1/hq/participants/stats", get(get_hq_participant_stats))
        .route("/api/v1/hq/participants", get(get_all_hq_participants))
        .merge(dashboard::routes())
        .merge(content::routes())
}
