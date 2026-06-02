/*
 * src/handlers/participant.rs — 学员管理 (P6: 迁移至 AppError)
 */

use axum::{
    extract::{State, Path},
    Json,
};
use uuid::Uuid;

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, Participant, CreateParticipantPayload, ParticipantDetail};

pub async fn create_participant_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateParticipantPayload>,
) -> AppResult<Json<Participant>> {
    let hq_id = claims.hq_id;
    let mut tx = state.db_pool.begin().await?;

    let parent_exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM customers WHERE id = $1 AND hq_id = $2)",
    )
    .bind(payload.customer_id)
    .bind(hq_id)
    .fetch_one(&mut *tx)
    .await?;

    if !parent_exists {
        return Err(AppError::NotFound("家长账户不存在".into()));
    }

    let new_participant = sqlx::query_as::<_, Participant>(
        r#"
        INSERT INTO participants (hq_id, customer_id, name, date_of_birth, gender, school_name, notes)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING *
        "#,
    )
    .bind(hq_id)
    .bind(payload.customer_id)
    .bind(&payload.name)
    .bind(payload.date_of_birth)
    .bind(&payload.gender)
    .bind(&payload.school_name)
    .bind(&payload.notes)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO participant_profiles (participant_id, hq_id, current_total_points, current_honor_rank_id) VALUES ($1, $2, 0, NULL)",
    )
    .bind(new_participant.id)
    .bind(hq_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(new_participant))
}

pub async fn get_participants_for_customer_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(customer_id): Path<Uuid>,
) -> AppResult<Json<Vec<Participant>>> {
    let participants = sqlx::query_as::<_, Participant>(
        "SELECT * FROM participants WHERE customer_id = $1 AND hq_id = $2 ORDER BY name ASC",
    )
    .bind(customer_id)
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(participants))
}

pub async fn get_participants_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<Participant>>> {
    let hq_id = claims.hq_id;

    let participants = if let Some(base_id) = claims.base_id {
        sqlx::query_as::<_, Participant>(
            "SELECT p.* FROM participants p JOIN customers c ON p.customer_id = c.id WHERE p.hq_id = $1 AND c.base_id = $2 ORDER BY p.name ASC",
        )
        .bind(hq_id)
        .bind(base_id)
        .fetch_all(&state.db_pool)
        .await?
    } else {
        sqlx::query_as::<_, Participant>(
            "SELECT * FROM participants WHERE hq_id = $1 ORDER BY name ASC",
        )
        .bind(hq_id)
        .fetch_all(&state.db_pool)
        .await?
    };

    Ok(Json(participants))
}

pub async fn get_base_participants_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<ParticipantDetail>>> {
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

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
                WHERE ce.participant_id = p.id AND ce.status = 'completed'
            ) as last_class_time,
            (
                SELECT COALESCE(SUM(remaining_uses), 0)
                FROM customer_memberships cm
                WHERE cm.participant_id = p.id
                  AND cm.is_active = true
                  AND (cm.expiry_date IS NULL OR cm.expiry_date > NOW())
            ) as remaining_counts
        FROM participants p
        JOIN customers c ON p.customer_id = c.id
        LEFT JOIN bases b ON c.base_id = b.id
        LEFT JOIN participant_profiles pp ON p.id = pp.participant_id
        LEFT JOIN honor_ranks hr ON pp.current_honor_rank_id = hr.id
        WHERE c.base_id = $1
        ORDER BY p.created_at DESC
        "#,
    )
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(participants))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/api/v1/participants", post(create_participant_handler).get(get_participants_handler))
        .route("/api/v1/customers/:id/participants", get(get_participants_for_customer_handler))
        .route("/api/v1/base/participants", get(get_base_participants_handler))
}
