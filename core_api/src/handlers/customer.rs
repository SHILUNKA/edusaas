/*
 * src/handlers/customer.rs
 * 职责: 客户/家长管理 (P7: 迁移至 AppError)
 */

use axum::{
    extract::{State, Query},
    Json,
};
use serde::{Serialize, Deserialize};
use uuid::Uuid;
use chrono::NaiveDate;

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, Customer, CreateCustomerPayload};

#[derive(Debug, Serialize)]
pub struct ParticipantWithHonor {
    pub id: Uuid,
    pub name: String,
    pub date_of_birth: Option<NaiveDate>,
    pub gender: Option<String>,
    pub avatar_url: Option<String>,
    pub school_name: Option<String>,
    pub current_honor_rank: Option<HonorRankInfo>,
}

#[derive(Debug, Serialize)]
pub struct HonorRankInfo {
    pub rank_name: String,
    pub rank_level: i32,
    pub badge_icon_url: Option<String>,
    pub total_points: i32,
    pub next_rank_points: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct CustomerProfileResponse {
    pub customer: CustomerInfo,
}

#[derive(Debug, Serialize)]
pub struct CustomerInfo {
    pub id: Uuid,
    pub name: Option<String>,
    pub phone_number: String,
    pub avatar_url: Option<String>,
    pub participants: Vec<ParticipantWithHonor>,
}

#[derive(Debug, Serialize)]
pub struct CustomerReportResponse {
    pub participant_name: String,
    pub total_classes: i64,
    pub attended_classes: i64,
    pub attendance_rate: f64,
    pub total_points: i32,
    pub rank_name: Option<String>,
    pub latest_feedback: Option<String>,
    pub points_trend: Vec<PointTrendItem>,
}

#[derive(Debug, Serialize)]
pub struct PointTrendItem {
    pub date: String,
    pub points: i32,
}

pub async fn get_customer_profile_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<CustomerProfileResponse>> {
    let customer_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("invalid customer id".to_string()))?;

    let customer = sqlx::query_as::<_, Customer>("SELECT * FROM customers WHERE id = $1")
        .bind(customer_id)
        .fetch_optional(&state.db_pool)
        .await?
        .ok_or_else(|| AppError::NotFound("customer not found".to_string()))?;

    let participants = sqlx::query_as::<_, ParticipantWithHonorRaw>(
        r#"
        SELECT
            p.id,
            p.name,
            p.date_of_birth,
            p.gender,
            p.avatar_url,
            p.school_name,
            pp.current_total_points,
            hr.name_key as rank_name_key,
            hr.rank_level,
            hr.badge_icon_url,
            hr.points_required as current_rank_points,
            next_hr.points_required as next_rank_points
        FROM participants p
        LEFT JOIN participant_profiles pp ON p.id = pp.participant_id
        LEFT JOIN honor_ranks hr ON pp.current_honor_rank_id = hr.id
        LEFT JOIN honor_ranks next_hr ON next_hr.rank_level = hr.rank_level + 1
            AND next_hr.hq_id = hr.hq_id
        WHERE p.customer_id = $1 AND p.hq_id = $2
        ORDER BY p.name
        "#,
    )
    .bind(customer.id)
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    let participants_with_honor: Vec<ParticipantWithHonor> = participants.into_iter().map(|p| {
        ParticipantWithHonor {
            id: p.id,
            name: p.name,
            date_of_birth: p.date_of_birth,
            gender: p.gender,
            avatar_url: p.avatar_url,
            school_name: p.school_name,
            current_honor_rank: p.rank_name_key.map(|rank_name| HonorRankInfo {
                rank_name,
                rank_level: p.rank_level.unwrap_or(0),
                badge_icon_url: p.badge_icon_url,
                total_points: p.current_total_points.unwrap_or(0),
                next_rank_points: p.next_rank_points,
            }),
        }
    }).collect();

    Ok(Json(CustomerProfileResponse {
        customer: CustomerInfo {
            id: customer.id,
            name: customer.name,
            phone_number: customer.phone_number,
            avatar_url: customer.avatar_url,
            participants: participants_with_honor,
        },
    }))
}

#[derive(Debug, sqlx::FromRow)]
struct ParticipantWithHonorRaw {
    id: Uuid,
    name: String,
    date_of_birth: Option<NaiveDate>,
    gender: Option<String>,
    avatar_url: Option<String>,
    school_name: Option<String>,
    current_total_points: Option<i32>,
    rank_name_key: Option<String>,
    rank_level: Option<i32>,
    badge_icon_url: Option<String>,
    current_rank_points: Option<i32>,
    next_rank_points: Option<i32>,
}

pub async fn create_customer_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateCustomerPayload>,
) -> AppResult<Json<Customer>> {
    let hq_id = claims.hq_id;
    let base_id = claims.base_id.ok_or_else(|| {
        tracing::warn!("User {} without base_id tried to create customer", claims.sub);
        AppError::Forbidden("base_id required".to_string())
    })?;

    let new_customer = sqlx::query_as::<_, Customer>(
        r#"
        INSERT INTO customers (hq_id, base_id, name, phone_number)
        VALUES ($1, $2, $3, $4)
        RETURNING *
        "#,
    )
    .bind(hq_id)
    .bind(base_id)
    .bind(payload.name)
    .bind(&payload.phone_number)
    .fetch_one(&state.db_pool)
    .await
    .map_err(|e| {
        if let Some(db_err) = e.as_database_error() {
            if db_err.is_unique_violation() {
                return AppError::Conflict(format!("phone number {} already exists", payload.phone_number));
            }
        }
        AppError::Db(e)
    })?;

    Ok(Json(new_customer))
}

pub async fn get_customers_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<Customer>>> {
    let customers = if let Some(base_id) = claims.base_id {
        tracing::debug!("Fetching customers for base_id: {}", base_id);
        sqlx::query_as::<_, Customer>(
            "SELECT * FROM customers WHERE hq_id = $1 AND base_id = $2 ORDER BY created_at DESC",
        )
        .bind(claims.hq_id)
        .bind(base_id)
        .fetch_all(&state.db_pool)
        .await?
    } else {
        tracing::debug!("Fetching all customers for hq_id: {}", claims.hq_id);
        sqlx::query_as::<_, Customer>(
            "SELECT * FROM customers WHERE hq_id = $1 ORDER BY base_id, created_at DESC",
        )
        .bind(claims.hq_id)
        .fetch_all(&state.db_pool)
        .await?
    };

    Ok(Json(customers))
}

pub async fn get_customer_orders_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<crate::models::OrderDetail>>> {
    let customer_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("invalid customer id".to_string()))?;

    let orders = sqlx::query_as::<_, crate::models::OrderDetail>(
        "SELECT * FROM income_orders WHERE customer_id = $1 ORDER BY created_at DESC",
    )
    .bind(customer_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(orders))
}

#[derive(Debug, Deserialize)]
pub struct CreateCustomerOrderPayload {
    /// 商品标识:会员卡 name_key。后端据此反查权威价格,绝不信任前端金额。
    pub name: String,
    pub description: Option<String>,
}

/// C 端自助下单(立即购买会员卡)。
/// 与 B 端 create_income_order 分离:C 端 JWT 的 base_id 恒为 None,
/// 故 base_id/hq_id 一律从 customers 表反查;金额按 name_key 反查 membership_tiers
/// 的权威价格,杜绝改包低价购卡。返回 {id, order_id} 两个字段以兼容前端契约。
pub async fn create_customer_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateCustomerOrderPayload>,
) -> AppResult<Json<serde_json::Value>> {
    let customer_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("invalid customer id".to_string()))?;

    // 1. 从 customers 表取权威 hq_id/base_id(C 端 JWT base_id 恒 None)。
    let (hq_id, base_id) = sqlx::query_as::<_, (Option<Uuid>, Option<Uuid>)>(
        "SELECT hq_id, base_id FROM customers WHERE id = $1",
    )
    .bind(customer_id)
    .fetch_optional(&state.db_pool)
    .await?
    .ok_or_else(|| AppError::NotFound("customer not found".to_string()))?;
    let hq_id = hq_id.ok_or_else(|| AppError::BadRequest("customer has no hq".to_string()))?;
    let base_id = base_id.ok_or_else(|| AppError::BadRequest("customer has no base".to_string()))?;

    // 2. 按 name_key 反查权威价格(不信任前端传入的金额)。
    let (tier_price_cents,) = sqlx::query_as::<_, (i32,)>(
        "SELECT price_in_cents FROM membership_tiers \
         WHERE name_key = $1 AND hq_id = $2 AND is_active = true LIMIT 1",
    )
    .bind(&payload.name)
    .bind(hq_id)
    .fetch_optional(&state.db_pool)
    .await?
    .ok_or_else(|| AppError::NotFound("商品不存在或已下架".to_string()))?;

    // 3. 生成全局唯一且 WeChat out_trade_no 兼容(≤32 位、字母数字)的订单号。
    let order_no = format!(
        "C{}{}",
        chrono::Utc::now().format("%y%m%d%H%M%S"),
        &Uuid::new_v4().simple().to_string()[..6]
    );

    let mut tx = state.db_pool.begin().await?;

    let order_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO orders
        (hq_id, base_id, order_no, type, total_amount_cents, customer_id, status, expected_attendees, invoice_status)
        VALUES ($1, $2, $3, 'b2c'::order_type, $4, $5, 'pending', 0, 'unbilled')
        RETURNING id
        "#,
    )
    .bind(hq_id)
    .bind(base_id)
    .bind(&order_no)
    .bind(tier_price_cents)
    .bind(customer_id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO order_items (order_id, name, quantity, unit_price_cents, total_price_cents) \
         VALUES ($1, $2, 1, $3, $3)",
    )
    .bind(order_id)
    .bind(&payload.name)
    .bind(tier_price_cents)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let _ = payload.description; // 描述当前仅用于前端展示,订单不落库该字段
    Ok(Json(serde_json::json!({ "id": order_id, "order_id": order_id })))
}

pub async fn get_customer_membership_tiers_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<crate::models::MembershipTier>>> {
    let tiers = sqlx::query_as::<_, crate::models::MembershipTier>(
        "SELECT * FROM membership_tiers WHERE hq_id = $1 AND is_active = true ORDER BY price_in_cents ASC",
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(tiers))
}

pub async fn get_customer_notices_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<serde_json::Value>>> {
    let base_id = claims.base_id
        .ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let notices = sqlx::query_as::<_, NoticeRow>(
        r#"
        SELECT id, title, content, priority, created_at
        FROM notices
        WHERE base_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await?;

    let result = notices.into_iter().map(|n| serde_json::json!({
        "id": n.id,
        "title": n.title,
        "content": n.content,
        "priority": n.priority,
        "created_at": n.created_at
    })).collect();

    Ok(Json(result))
}

#[derive(sqlx::FromRow)]
struct NoticeRow {
    id: Uuid,
    title: String,
    content: String,
    priority: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
}

pub async fn get_customer_participant_report_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> AppResult<Json<CustomerReportResponse>> {
    let participant_id_str = params.get("participant_id")
        .ok_or_else(|| AppError::BadRequest("participant_id required".to_string()))?;
    let participant_id = Uuid::parse_str(participant_id_str)
        .map_err(|_| AppError::BadRequest("invalid participant_id".to_string()))?;

    super::verify_participant_ownership(&state.db_pool, &claims, participant_id).await?;

    let info = sqlx::query_as::<_, ParticipantReportInfo>(
        r#"
        SELECT p.name, pp.current_total_points, hr.name_key as rank_name
        FROM participants p
        LEFT JOIN participant_profiles pp ON p.id = pp.participant_id
        LEFT JOIN honor_ranks hr ON pp.current_honor_rank_id = hr.id
        WHERE p.id = $1
        "#
    )
    .bind(participant_id)
    .fetch_optional(&state.db_pool)
    .await?
    .ok_or_else(|| AppError::NotFound("participant not found".to_string()))?;

    let stats = sqlx::query_as::<_, AttendanceStats>(
        r#"
        SELECT
            COUNT(*) as total,
            SUM(CASE WHEN status = 'signed_in' THEN 1 ELSE 0 END) as attended
        FROM class_enrollments
        WHERE participant_id = $1
        "#
    )
    .bind(participant_id)
    .fetch_one(&state.db_pool)
    .await?;

    let total = stats.total.unwrap_or(0);
    let attended = stats.attended.unwrap_or(0);
    let rate = if total > 0 { (attended as f64 / total as f64) * 100.0 } else { 0.0 };

    let latest_feedback: Option<String> = sqlx::query_scalar::<_, String>(
        "SELECT teacher_feedback FROM class_enrollments WHERE participant_id = $1 AND teacher_feedback IS NOT NULL ORDER BY created_at DESC LIMIT 1"
    )
    .bind(participant_id)
    .fetch_optional(&state.db_pool)
    .await
    .unwrap_or(None);

    let trend = sqlx::query_as::<_, TrendRow>(
        r#"
        SELECT date_trunc('day', created_at) as day, SUM(points_change) as pts
        FROM point_transactions
        WHERE participant_id = $1 AND created_at >= NOW() - INTERVAL '7 days'
        GROUP BY day ORDER BY day
        "#
    )
    .bind(participant_id)
    .fetch_all(&state.db_pool)
    .await?;

    let points_trend = trend.into_iter().map(|t| PointTrendItem {
        date: t.day.map(|d| d.to_string()).unwrap_or_default(),
        points: t.pts.unwrap_or(0) as i32,
    }).collect();

    Ok(Json(CustomerReportResponse {
        participant_name: info.name,
        total_classes: total,
        attended_classes: attended,
        attendance_rate: rate,
        total_points: info.current_total_points.unwrap_or(0),
        rank_name: info.rank_name,
        latest_feedback,
        points_trend,
    }))
}

#[derive(sqlx::FromRow)]
struct ParticipantReportInfo {
    name: String,
    current_total_points: Option<i32>,
    rank_name: Option<String>,
}

#[derive(sqlx::FromRow)]
struct AttendanceStats {
    total: Option<i64>,
    attended: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct TrendRow {
    day: Option<chrono::DateTime<chrono::Utc>>,
    pts: Option<i64>,
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/api/v1/customers", post(create_customer_handler).get(get_customers_handler))
        .route("/api/v1/customer/profile", get(get_customer_profile_handler))
        .route("/api/v1/customer/orders", get(get_customer_orders_handler).post(create_customer_order_handler))
        .route("/api/v1/customer/membership-tiers", get(get_customer_membership_tiers_handler))
        .route("/api/v1/customer/notices", get(get_customer_notices_handler))
        .route("/api/v1/customer/report", get(get_customer_participant_report_handler))
}
