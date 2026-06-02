/*
 * src/handlers/membership.rs — 会员卡种管理 (P6: 迁移至 AppError)
 */

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use uuid::Uuid;

use super::{AppError, AppResult, AppState, toggle_status_common};
use crate::models::{
    Claims, CreateCustomerMembershipPayload, CreateMembershipTierPayload,
    CustomerMembership, MembershipTier, UpdateStatusPayload,
};

pub async fn get_membership_tiers_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<MembershipTier>>> {
    let tiers = sqlx::query_as::<_, MembershipTier>(
        "SELECT * FROM membership_tiers WHERE hq_id = $1 AND is_active = true ORDER BY price_in_cents ASC",
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;
    Ok(Json(tiers))
}

pub async fn create_membership_tier_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateMembershipTierPayload>,
) -> AppResult<Json<MembershipTier>> {
    if !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("仅 HQ 管理员可创建会员卡种".into()));
    }
    let price = (payload.price * 100.0).round() as i32;
    let new_tier = sqlx::query_as::<_, MembershipTier>(
        r#"INSERT INTO membership_tiers (hq_id, name_key, description_key, tier_type, price_in_cents, duration_days, usage_count, is_active)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *"#,
    )
    .bind(claims.hq_id)
    .bind(&payload.name_key)
    .bind(payload.description_key)
    .bind(payload.tier_type)
    .bind(price)
    .bind(payload.duration_days)
    .bind(payload.usage_count)
    .bind(payload.is_active.unwrap_or(true))
    .fetch_one(&state.db_pool)
    .await?;
    Ok(Json(new_tier))
}

pub async fn assign_membership_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateCustomerMembershipPayload>,
) -> AppResult<Json<CustomerMembership>> {
    let hq_id = claims.hq_id;
    let _base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;

    let mut tx = state.db_pool.begin().await?;

    let tier = sqlx::query_as::<_, MembershipTier>(
        "SELECT * FROM membership_tiers WHERE id = $1 AND hq_id = $2 AND is_active = true",
    )
    .bind(payload.tier_id)
    .bind(hq_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("会员卡种不存在或已停用".into()))?;

    let customer_exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM customers WHERE id = $1 AND hq_id = $2)",
    )
    .bind(payload.customer_id)
    .bind(hq_id)
    .fetch_one(&mut *tx)
    .await?;

    if !customer_exists {
        return Err(AppError::NotFound("客户不存在".into()));
    }

    let start_date = Utc::now();
    let expiry_date = tier.duration_days
        .map(|d| start_date + chrono::Duration::days(d as i64));

    let new_membership = sqlx::query_as::<_, CustomerMembership>(
        r#"INSERT INTO customer_memberships (hq_id, customer_id, participant_id, tier_id, start_date, expiry_date, remaining_uses, is_active)
           VALUES ($1, $2, $3, $4, $5, $6, $7, true) RETURNING *"#,
    )
    .bind(hq_id)
    .bind(payload.customer_id)
    .bind(payload.participant_id)
    .bind(payload.tier_id)
    .bind(start_date)
    .bind(expiry_date)
    .bind(tier.usage_count)
    .fetch_one(&mut *tx)
    .await?;

    let user_id = Uuid::parse_str(&claims.sub).unwrap_or_default();
    sqlx::query(
        r#"INSERT INTO financial_transactions (hq_id, base_id, amount_in_cents, transaction_type, category, related_entity_id, description, created_by, debit_subject, credit_subject)
           VALUES ($1, $2, $3, 'income', 'membership_sale', $4, $5, $6, 'cash', 'contract_liability')"#,
    )
    .bind(hq_id)
    .bind(claims.base_id)
    .bind(tier.price_in_cents)
    .bind(new_membership.id)
    .bind(format!("销售会员卡: {}", tier.name_key))
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(new_membership))
}

pub async fn get_base_memberships_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<CustomerMembership>>> {
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("需要 base_id".into()))?;
    let list = sqlx::query_as::<_, CustomerMembership>(
        "SELECT cm.* FROM customer_memberships cm JOIN customers c ON cm.customer_id = c.id WHERE cm.hq_id = $1 AND c.base_id = $2 AND cm.is_active = true ORDER BY cm.created_at DESC",
    )
    .bind(claims.hq_id)
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await?;
    Ok(Json(list))
}

pub async fn get_customer_memberships_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(customer_id): Path<Uuid>,
) -> AppResult<Json<Vec<CustomerMembership>>> {
    let list = sqlx::query_as::<_, CustomerMembership>(
        "SELECT * FROM customer_memberships WHERE customer_id = $1 AND hq_id = $2 AND is_active = true",
    )
    .bind(customer_id)
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;
    Ok(Json(list))
}

pub async fn toggle_tier_status_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateStatusPayload>,
) -> AppResult<StatusCode> {
    if !claims.roles.contains(&"role.hq.admin".to_string()) {
        return Err(AppError::Forbidden("仅 HQ 管理员可变更状态".into()));
    }
    toggle_status_common(&state.db_pool, "membership_tiers", id, claims.hq_id, payload.is_active).await
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post, patch};
    axum::Router::new()
        .route("/api/v1/membership-tiers", post(create_membership_tier_handler).get(get_membership_tiers_handler))
        .route("/api/v1/customer-memberships", post(assign_membership_handler))
        .route("/api/v1/customers/:id/memberships", get(get_customer_memberships_handler))
        .route("/api/v1/base/customer-memberships", get(get_base_memberships_handler))
        .route("/api/v1/membership-tiers/:id/status", patch(toggle_tier_status_handler))
}
