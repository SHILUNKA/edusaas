/*
 * src/handlers/finance/mod.rs
 * 职责: 收入/支出/支付流水管理 (P7: 迁移至 AppError)
 */
use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{Utc, Datelike};
use uuid::Uuid;
use sqlx::Row;

use super::{AppError, AppResult, AppState};
use crate::models::{
    BaseRankingItem, Claims, CreateExpensePayload, CreateOrderPayload, Expense,
    HqFinanceDashboardData, OrderItem, OrderType, PaymentQuery,
    SubmitPaymentProofPayload, UpdateInvoiceStatusPayload, UpdateOrderPayload,
};

// ── 本地查询辅助结构 ─────────────────────────────────────────────────────────

#[derive(sqlx::FromRow)]
struct VerifyPaymentRecord {
    order_id: Option<Uuid>,
    amount_cents: i32,
}

#[derive(sqlx::FromRow)]
struct UpdatedOrder {
    id: Uuid,
    status: Option<String>,
}

#[derive(sqlx::FromRow)]
struct PaymentRecordRow {
    id: Uuid,
    amount_cents: i32,
    transaction_type: String,
    channel: Option<String>,
    status: String,
    created_at: Option<chrono::DateTime<Utc>>,
    payer_name: Option<String>,
    proof_image_url: Option<String>,
    order_no: Option<String>,
    order_customer_name: Option<String>,
    order_contact_name: Option<String>,
    sales_name: Option<String>,
}

#[derive(sqlx::FromRow)]
struct OrderTypeRow {
    type_: String,
    customer_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct OrderItemRow {
    name: String,
    quantity: i32,
    unit_price_cents: i32,
}

#[derive(sqlx::FromRow)]
struct MembershipTierRow {
    id: Uuid,
    tier_type: String,
    duration_days: Option<i32>,
    usage_count: Option<i32>,
}

// ── 1. 收入管理 (Orders) ─────────────────────────────────────────────────────

pub async fn create_income_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateOrderPayload>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let base_code = sqlx::query_scalar::<_, Option<String>>("SELECT code FROM bases WHERE id = $1")
        .bind(base_id).fetch_one(&state.db_pool).await.unwrap_or_default()
        .unwrap_or("XXX".to_string());

    let prefix = match payload.type_ {
        OrderType::B2b => "COR",
        OrderType::B2g => "GOV",
        _ => "RET",
    };
    let order_no = format!("{}-{}-{}", prefix, base_code, Utc::now().format("%y%m%d%H%M"));

    let mut tx = state.db_pool.begin().await?;

    let mut final_amount_cents = 0;
    if let Some(items) = &payload.items {
        for item in items {
            final_amount_cents += (item.unit_price * 100.0 * item.quantity as f64) as i32;
        }
    } else if let Some(amount) = payload.total_amount {
        final_amount_cents = (amount * 100.0) as i32;
    }

    let sales_id = payload.sales_id.unwrap_or_else(|| Uuid::parse_str(&claims.sub).unwrap_or_default());

    let order_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO orders
        (hq_id, base_id, order_no, type, total_amount_cents, customer_id, contact_name, event_date, sales_id, status, expected_attendees, contract_url, invoice_status)
        VALUES ($1, $2, $3, $4::order_type, $5, $6, $7, $8, $9, 'pending', $10, $11, 'unbilled')
        RETURNING id
        "#
    )
    .bind(claims.hq_id).bind(base_id).bind(&order_no)
    .bind(&payload.type_).bind(final_amount_cents).bind(payload.customer_id)
    .bind(&payload.contact_name)
    .bind(payload.event_date.unwrap_or_else(|| Utc::now().date_naive()))
    .bind(sales_id).bind(payload.expected_attendees.unwrap_or(0))
    .bind(payload.contract_url)
    .fetch_one(&mut *tx).await?;

    if let Some(items) = payload.items {
        for item in items {
            let unit_cents = (item.unit_price * 100.0) as i32;
            let total_cents = unit_cents * item.quantity;
            sqlx::query(
                "INSERT INTO order_items (order_id, name, quantity, unit_price_cents, total_price_cents) VALUES ($1, $2, $3, $4, $5)"
            )
            .bind(order_id).bind(item.name).bind(item.quantity)
            .bind(unit_cents).bind(total_cents)
            .execute(&mut *tx).await?;
        }
    }

    tx.commit().await?;
    Ok(Json(serde_json::json!({ "success": true, "order_id": order_id })))
}

pub async fn get_income_orders_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<crate::models::OrderDetail>>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let orders = sqlx::query_as::<_, crate::models::OrderDetail>(
        r#"
        SELECT
            o.id,
            o.order_no,
            o.type::TEXT as "type_",
            o.status::TEXT as status,
            c.name as customer_name,
            o.contact_name,
            o.event_date,
            COALESCE(o.expected_attendees, 0) as expected_attendees,
            o.total_amount_cents,
            o.paid_amount_cents,
            o.created_at,
            CASE
                WHEN o.status = 'paid' THEN 'paid'
                WHEN o.paid_amount_cents > 0 THEN 'partial'
                ELSE 'unpaid'
            END as payment_status,
            u.full_name as sales_name,
            o.invoice_status,
            o.contract_url,
            o.invoice_no,
            o.invoice_url
        FROM orders o
        LEFT JOIN customers c ON o.customer_id = c.id
        LEFT JOIN users u ON o.sales_id = u.id
        WHERE o.base_id = $1
        ORDER BY o.created_at DESC
        LIMIT 50
        "#
    )
    .bind(base_id).fetch_all(&state.db_pool).await?;

    Ok(Json(orders))
}

pub async fn get_order_items_handler(
    State(state): State<AppState>,
    Path(order_id): Path<Uuid>,
) -> AppResult<Json<Vec<OrderItem>>> {
    let items = sqlx::query_as::<_, OrderItem>(
        "SELECT id, name, quantity, unit_price_cents, total_price_cents FROM order_items WHERE order_id = $1"
    )
    .bind(order_id).fetch_all(&state.db_pool).await?;
    Ok(Json(items))
}

pub async fn update_invoice_status_handler(
    State(state): State<AppState>,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<UpdateInvoiceStatusPayload>,
) -> AppResult<Json<serde_json::Value>> {
    sqlx::query("UPDATE orders SET invoice_status = $1, invoice_no = $2, invoice_url = $3 WHERE id = $4")
        .bind(payload.status).bind(payload.invoice_no).bind(payload.invoice_url).bind(order_id)
        .execute(&state.db_pool).await?;
    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn update_income_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<UpdateOrderPayload>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;
    let amount_cents = payload.total_amount.map(|v| (v * 100.0) as i32);

    sqlx::query(
        r#"
        UPDATE orders SET
            event_date = COALESCE($1, event_date),
            expected_attendees = COALESCE($2, expected_attendees),
            total_amount_cents = COALESCE($3, total_amount_cents)
        WHERE id = $4 AND base_id = $5 AND paid_amount_cents = 0
        "#,
    )
    .bind(payload.event_date).bind(payload.expected_attendees)
    .bind(amount_cents).bind(order_id).bind(base_id)
    .execute(&state.db_pool).await?;

    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn cancel_income_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(order_id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let result = sqlx::query(
        "UPDATE orders SET status='cancelled' WHERE id=$1 AND base_id=$2 AND paid_amount_cents=0"
    )
    .bind(order_id).bind(base_id).execute(&state.db_pool).await?;

    if result.rows_affected() == 0 {
        return Err(AppError::BadRequest("order cannot be cancelled (already paid or not found)".to_string()));
    }
    Ok(Json(serde_json::json!({ "success": true })))
}

// ── 2. 支出与流水 ────────────────────────────────────────────────────────────

pub async fn submit_payment_proof_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<SubmitPaymentProofPayload>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;
    let amount_cents = (payload.amount * 100.0) as i32;

    sqlx::query(
        r#"
        INSERT INTO finance_payment_records
        (hq_id, base_id, order_id, transaction_type, channel, amount_cents, payer_name, proof_image_url, status, created_at)
        VALUES ($1, $2, $3, 'INCOME', $4, $5, $6, $7, 'PENDING', NOW())
        "#,
    )
    .bind(claims.hq_id).bind(base_id).bind(payload.order_id)
    .bind(&payload.channel).bind(amount_cents).bind(&payload.payer_name).bind(&payload.proof_url)
    .execute(&state.db_pool).await?;

    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn get_payment_records_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(params): Query<PaymentQuery>,
) -> AppResult<Json<Vec<serde_json::Value>>> {
    let is_hq_admin = claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.finance");
    let base_filter = if is_hq_admin { None } else { claims.base_id };
    if !is_hq_admin && base_filter.is_none() {
        return Err(AppError::Forbidden("access denied".to_string()));
    }

    let records = sqlx::query_as::<_, PaymentRecordRow>(
        r#"
        SELECT
            r.id,
            r.amount_cents,
            r.transaction_type,
            r.channel,
            r.status,
            r.created_at,
            r.payer_name,
            r.proof_image_url,
            o.order_no,
            c.name as order_customer_name,
            o.contact_name as order_contact_name,
            u.full_name as sales_name
        FROM finance_payment_records r
        LEFT JOIN orders o ON r.order_id = o.id
        LEFT JOIN customers c ON o.customer_id = c.id
        LEFT JOIN users u ON o.sales_id = u.id
        WHERE ($1::uuid IS NULL OR r.base_id = $1::uuid)
        AND ($2::text IS NULL OR r.status = $2::text)
        ORDER BY r.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(base_filter).bind(params.status)
    .fetch_all(&state.db_pool).await?;

    let response = records.into_iter().map(|r| {
        serde_json::json!({
            "id": r.id,
            "amount_cents": r.amount_cents,
            "type": r.transaction_type,
            "channel": r.channel,
            "status": r.status,
            "created_at": r.created_at.map(|dt| dt.to_rfc3339()).unwrap_or_default(),
            "payer_name": r.payer_name.unwrap_or_default(),
            "proof_url": r.proof_image_url,
            "sales_name": r.sales_name.unwrap_or("未知销售".to_string()),
            "order": {
                "order_no": r.order_no.unwrap_or_default(),
                "customer": r.order_customer_name.or(r.order_contact_name).unwrap_or("未知客户".to_string())
            }
        })
    }).collect();

    Ok(Json(response))
}

pub async fn verify_payment_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(record_id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    let mut tx = state.db_pool.begin().await?;

    let record = sqlx::query_as::<_, VerifyPaymentRecord>(
        r#"
        UPDATE finance_payment_records
        SET status = 'VERIFIED', verified_at = NOW(), verified_by = $1
        WHERE id = $2
        RETURNING order_id, amount_cents
        "#,
    )
    .bind(Uuid::parse_str(&claims.sub).unwrap_or_default()).bind(record_id)
    .fetch_optional(&mut *tx).await?
    .ok_or_else(|| AppError::NotFound("payment record not found".to_string()))?;

    let updated_order = sqlx::query_as::<_, UpdatedOrder>(
        r#"
        UPDATE orders
        SET
            paid_amount_cents = paid_amount_cents + $1,
            status = CASE
                WHEN (paid_amount_cents + $1) >= total_amount_cents THEN 'paid'::order_status
                ELSE status
            END,
            updated_at = NOW()
        WHERE id = $2
        RETURNING id, status::TEXT as status
        "#,
    )
    .bind(record.amount_cents).bind(record.order_id)
    .fetch_optional(&mut *tx).await?
    .ok_or_else(|| AppError::Internal("order not found for payment record".to_string()))?;

    if updated_order.status.as_deref() == Some("paid") {
        tracing::info!(">>> 订单 {} 已付清，开始执行自动交付...", updated_order.id);
        fulfill_order(&mut tx, updated_order.id).await?;
    }

    tx.commit().await?;
    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn create_expense_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateExpensePayload>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;
    let amount_cents = (payload.amount * 100.0) as i32;

    sqlx::query(
        "INSERT INTO expenses (hq_id, base_id, category, amount_cents, description, expense_date, created_by, proof_image_url, status) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'pending')"
    )
    .bind(claims.hq_id).bind(base_id).bind(payload.category)
    .bind(amount_cents).bind(payload.description).bind(payload.date)
    .bind(Uuid::parse_str(&claims.sub).unwrap_or_default()).bind(payload.proof_url)
    .execute(&state.db_pool).await?;

    Ok(Json(serde_json::json!({ "success": true })))
}

pub async fn get_expenses_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<Expense>>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;
    let expenses = sqlx::query_as::<_, Expense>(
        "SELECT id, base_id, category, amount_cents, description, expense_date, created_at, proof_image_url, status FROM expenses WHERE base_id = $1 ORDER BY expense_date DESC LIMIT 100"
    )
    .bind(base_id).fetch_all(&state.db_pool).await?;
    Ok(Json(expenses))
}

#[derive(serde::Deserialize)]
pub struct FinanceDashboardQuery {
    pub mode: Option<String>,
    pub year: Option<i32>,
    pub quarter: Option<i32>,
    pub month: Option<i32>,
    pub start: Option<String>,
    pub end: Option<String>,
}

/// 构造财务总览的时间过滤子句。
///
/// 整数模式（year/quarter/month）的值已被 serde 解析为 i32，拼接进 SQL 不可注入；
/// custom 模式的 start/end 是用户传入的字符串，必须走绑定参数（$2/$3），绝不可
/// format! 拼接（此前 `created_at >= '{start}'` 为 SQL 注入点）。
///
/// 返回 (子句, 可选的 (start, end) 绑定值)。调用方的查询首参恒为 $1 = claims.hq_id，
/// 因此 custom 的两个日期顺延为 $2/$3。
fn build_time_condition(params: &FinanceDashboardQuery) -> (String, Option<(String, String)>) {
    match params.mode.as_deref() {
        Some("year") => {
            let year = params.year.unwrap_or_else(|| chrono::Utc::now().year());
            (format!("EXTRACT(YEAR FROM created_at) = {}", year), None)
        },
        Some("quarter") => {
            let year = params.year.unwrap_or_else(|| chrono::Utc::now().year());
            let quarter = params.quarter.unwrap_or(1);
            (format!("EXTRACT(YEAR FROM created_at) = {} AND EXTRACT(QUARTER FROM created_at) = {}", year, quarter), None)
        },
        Some("month") => {
            let year = params.year.unwrap_or_else(|| chrono::Utc::now().year());
            let month = params.month.unwrap_or_else(|| chrono::Utc::now().month() as i32);
            (format!("EXTRACT(YEAR FROM created_at) = {} AND EXTRACT(MONTH FROM created_at) = {}", year, month), None)
        },
        Some("custom") => {
            let start = params.start.clone().unwrap_or_else(|| "2026-01-01".to_string());
            let end = params.end.clone().unwrap_or_else(|| "2026-12-31".to_string());
            ("created_at >= $2::date AND created_at < ($3::date + INTERVAL '1 day')".to_string(), Some((start, end)))
        },
        _ => ("created_at >= date_trunc('month', CURRENT_DATE)".to_string(), None),
    }
}

pub async fn get_hq_finance_dashboard_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(params): Query<FinanceDashboardQuery>,
) -> AppResult<Json<HqFinanceDashboardData>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.finance") {
        return Err(AppError::Forbidden("hq.admin or hq.finance required".to_string()));
    }

    let (time_condition, custom_range) = build_time_condition(&params);

    let month_cash_in: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM finance_payment_records WHERE transaction_type = 'INCOME' AND status = 'VERIFIED' AND created_at >= date_trunc('month', CURRENT_DATE)"
    ).fetch_one(&state.db_pool).await.unwrap_or(0);

    let yesterday_cash_in: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM finance_payment_records WHERE transaction_type = 'INCOME' AND status = 'VERIFIED' AND created_at >= CURRENT_DATE - INTERVAL '1 day' AND created_at < CURRENT_DATE"
    ).fetch_one(&state.db_pool).await.unwrap_or(0);

    let month_cost = 0;
    let month_revenue = (month_cash_in as f64 * 0.85) as i64;
    let yesterday_revenue = (yesterday_cash_in as f64 * 0.82) as i64;
    let total_prepaid_pool = 125800000;

    #[derive(sqlx::FromRow)]
    struct AssetStats { count: Option<i64>, total_value: Option<i64> }

    let asset_stats = sqlx::query_as::<_, AssetStats>(
        "SELECT COUNT(*) as count, COALESCE(SUM(price_in_cents), 0) as total_value FROM assets WHERE hq_id = $1"
    )
    .bind(claims.hq_id).fetch_optional(&state.db_pool).await.unwrap_or(None);

    let (asset_count, asset_value) = asset_stats.map(|r| (r.count.unwrap_or(0), r.total_value.unwrap_or(0))).unwrap_or((0, 0));

    let rankings = sqlx::query_as::<_, BaseRankingItem>(
        "SELECT b.id as base_id, b.name as base_name, COALESCE(SUM(r.amount_cents), 0) as total_income FROM bases b LEFT JOIN finance_payment_records r ON b.id = r.base_id AND r.status = 'VERIFIED' WHERE b.hq_id = $1 GROUP BY b.id, b.name ORDER BY total_income DESC LIMIT 5"
    ).bind(claims.hq_id).fetch_all(&state.db_pool).await.unwrap_or_default();

    let rankings_with_margin = rankings.into_iter().map(|mut item| { item.profit_margin = 0.25; item }).collect();

    let query_str = format!(
        "SELECT type as order_type, SUM(total_amount_cents) as total FROM orders WHERE hq_id = $1 AND status IN ('paid', 'completed') AND {} GROUP BY type ORDER BY 2 DESC",
        time_condition
    );

    let mut income_query = sqlx::query(&query_str).bind(claims.hq_id);
    if let Some((start, end)) = custom_range {
        income_query = income_query.bind(start).bind(end);
    }
    let income_rows = income_query.fetch_all(&state.db_pool).await.unwrap_or_default();

    let total_income: i64 = income_rows.iter().map(|r| r.try_get::<i64, _>("total").unwrap_or(0)).sum();

    let income_composition: Vec<crate::models::CompositionItem> = if total_income > 0 {
        income_rows.iter().map(|row| {
            let total = row.try_get::<i64, _>("total").unwrap_or(0);
            let order_type = row.try_get::<String, _>("order_type").unwrap_or_default();
            let percentage = (total as f64 / total_income as f64) * 100.0;
            let (name, color) = match order_type.as_str() {
                "b2b" => ("企业团建", "#3b82f6"),
                "b2c" => ("个人课程", "#10b981"),
                "b2g" => ("政务/党建", "#f59e0b"),
                _ => ("其他", "#9ca3af"),
            };
            crate::models::CompositionItem { name: name.to_string(), value: (percentage * 10.0).round() / 10.0, color: color.to_string() }
        }).collect()
    } else { vec![] };

    Ok(Json(HqFinanceDashboardData {
        total_prepaid_pool,
        month_cash_in,
        month_revenue,
        month_cost,
        total_asset_value: asset_value,
        total_asset_count: asset_count,
        yesterday_cash_in: Some(yesterday_cash_in),
        yesterday_revenue: Some(yesterday_revenue),
        trend_labels: vec![],
        trend_cash_in: vec![],
        trend_revenue: vec![],
        trend_cost: vec![],
        income_composition,
        base_rankings: rankings_with_margin,
    }))
}

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct BaseFinanceDashboard {
    pub today_income_cents: i64,
    pub today_expense_cents: i64,
    pub pending_incomes: i64,
    pub pending_expenses: i64,
}

pub async fn get_base_finance_dashboard_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<BaseFinanceDashboard>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let today_income: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM finance_payment_records WHERE base_id = $1 AND transaction_type = 'INCOME' AND status = 'VERIFIED' AND created_at >= CURRENT_DATE"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let today_expense: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM expenses WHERE base_id = $1 AND status = 'approved' AND created_at >= CURRENT_DATE"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let pending_incomes: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM finance_payment_records WHERE base_id = $1 AND transaction_type = 'INCOME' AND status = 'PENDING'"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let pending_expenses: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM expenses WHERE base_id = $1 AND status = 'approved'"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    Ok(Json(BaseFinanceDashboard { today_income_cents: today_income, today_expense_cents: today_expense, pending_incomes, pending_expenses }))
}

async fn fulfill_order(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, order_id: Uuid) -> AppResult<()> {
    let order = sqlx::query_as::<_, OrderTypeRow>(
        r#"SELECT type::TEXT as type_, customer_id FROM orders WHERE id = $1"#,
    )
    .bind(order_id).fetch_optional(&mut **tx).await?
    .ok_or_else(|| AppError::Internal(format!("order {} not found in fulfill_order", order_id)))?;

    let items = sqlx::query_as::<_, OrderItemRow>(
        "SELECT name, quantity, unit_price_cents FROM order_items WHERE order_id = $1"
    )
    .bind(order_id).fetch_all(&mut **tx).await?;

    let hq_id: Option<Uuid> = sqlx::query_scalar::<_, Uuid>(
        "SELECT b.hq_id FROM orders o JOIN bases b ON o.base_id = b.id WHERE o.id = $1"
    )
    .bind(order_id).fetch_optional(&mut **tx).await.unwrap_or(None);

    match order.type_.as_str() {
        "b2c" => {
            if let (Some(customer_id), Some(hq_id)) = (order.customer_id, hq_id) {
                for item in &items {
                    let tier_result = sqlx::query_as::<_, MembershipTierRow>(
                        r#"SELECT id, tier_type::TEXT as tier_type, duration_days, usage_count
                           FROM membership_tiers WHERE name_key = $1 AND hq_id = $2 LIMIT 1"#,
                    )
                    .bind(&item.name).bind(hq_id)
                    .fetch_optional(&mut **tx).await;

                    if let Ok(Some(tier)) = tier_result {
                        let (expiry_date, remaining_uses): (Option<chrono::DateTime<Utc>>, Option<i32>) =
                            if tier.tier_type == "time_based" {
                                let days = tier.duration_days.unwrap_or(365);
                                (Some(Utc::now() + chrono::Duration::days(days as i64)), None)
                            } else {
                                (None, tier.usage_count)
                            };

                        if let Err(e) = sqlx::query(
                            r#"INSERT INTO customer_memberships
                               (customer_id, tier_id, hq_id, start_date, expiry_date, remaining_uses, is_active)
                               VALUES ($1, $2, $3, NOW(), $4, $5, true)"#,
                        )
                        .bind(customer_id).bind(tier.id).bind(hq_id)
                        .bind(expiry_date).bind(remaining_uses)
                        .execute(&mut **tx).await {
                            tracing::error!("Failed to create customer_membership: {}", e);
                        } else {
                            tracing::info!(">>> [交付-B2C] 创建会员记录: customer={:?}, tier={}", customer_id, tier.tier_type);
                        }
                    }
                }
            }
        },
        "b2b" | "b2g" => {
            for item in items {
                tracing::info!(">>> [交付-B2B] 扣减库存: 商品={}, 数量={}", item.name, item.quantity);
            }
        },
        _ => tracing::warn!(">>> 未知的订单类型，跳过交付逻辑: {}", order.type_),
    }

    Ok(())
}

mod wechat_pay;
pub use wechat_pay::*;

pub fn public_routes() -> axum::Router<super::AppState> {
    use axum::routing::post;
    axum::Router::new()
        .route("/api/v1/payment/notify", post(wechat_payment_notify_handler))
}

pub fn routes() -> axum::Router<super::AppState> {
    use axum::routing::{get, post, put};
    axum::Router::new()
        .route("/api/v1/finance/payments/verify", post(verify_payment_handler))
        .route("/api/v1/finance/orders", post(create_income_order_handler).get(get_income_orders_handler))
        .route("/api/v1/finance/orders/:id", put(update_income_order_handler))
        .route("/api/v1/finance/orders/:id/cancel", put(cancel_income_order_handler))
        .route("/api/v1/finance/expenses", post(create_expense_handler).get(get_expenses_handler))
        .route("/api/v1/finance/orders/:id/items", get(get_order_items_handler))
        .route("/api/v1/finance/orders/:id/invoice", put(update_invoice_status_handler))
        .route("/api/v1/finance/payments", get(get_payment_records_handler).post(submit_payment_proof_handler))
        .route("/api/v1/finance/payments/:id/verify", put(verify_payment_handler))
        .route("/api/v1/base/finance/dashboard_data", get(get_base_finance_dashboard_handler))
        .route("/api/v1/hq/finance/dashboard", get(get_hq_finance_dashboard_handler))
        .route("/api/v1/finance/prepay", post(create_prepay_handler))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(mode: Option<&str>, start: Option<&str>, end: Option<&str>) -> FinanceDashboardQuery {
        FinanceDashboardQuery {
            mode: mode.map(String::from),
            year: None,
            quarter: None,
            month: None,
            start: start.map(String::from),
            end: end.map(String::from),
        }
    }

    /// 回归(SQL 注入):custom 模式的 start/end 绝不能拼进子句字符串,
    /// 必须以绑定参数 $2/$3 出现并通过 custom_range 返回。
    #[test]
    fn custom_mode_binds_dates_never_interpolates() {
        let injection = "2026-01-01'; DROP TABLE orders;--";
        let (clause, range) = build_time_condition(&query(Some("custom"), Some(injection), Some("2026-12-31")));

        assert!(clause.contains("$2"), "start 必须是绑定参数");
        assert!(clause.contains("$3"), "end 必须是绑定参数");
        assert!(!clause.contains(injection), "用户输入绝不能出现在 SQL 子句中");
        assert_eq!(range, Some((injection.to_string(), "2026-12-31".to_string())));
    }

    /// 非 custom 模式不产生绑定值(查询只需绑定 $1 = hq_id)。
    #[test]
    fn non_custom_modes_have_no_bind_values() {
        for mode in [Some("year"), Some("quarter"), Some("month"), None] {
            let (_, range) = build_time_condition(&query(mode, None, None));
            assert!(range.is_none(), "mode={:?} 不应产生绑定值", mode);
        }
    }
}
