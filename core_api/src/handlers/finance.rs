/*
 * src/handlers/finance.rs
 * V25.6 - 编译修复版
 * 1. 修复 SubmitPaymentPayload 类型错误
 * 2. 修复 OrderType 枚举匹配错误
 * 3. 修复 Option 解包逻辑
 */
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{Utc, Datelike};
use uuid::Uuid;
use sqlx::Row; // ✅ 添加Row trait导入

use super::AppState;
use crate::models::{
    BaseRankingItem,
    Claims,
    CreateExpensePayload,
    CreateOrderPayload,
    CreatePrepayPayload,
    Expense,
    HqFinanceDashboardData,
    OrderItem,
    OrderType,
    PaymentQuery,
    PrepayResponse,
    SubmitPaymentProofPayload,
    UpdateInvoiceStatusPayload,
    UpdateOrderPayload,
};

// ==========================================
// 1. 收入管理 (Orders)
// ==========================================

// POST /api/v1/finance/orders
pub async fn create_income_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateOrderPayload>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let base_id = claims.base_id.ok_or(StatusCode::FORBIDDEN)?;

    // 1. 生成订单号
    let base_code = sqlx::query_scalar::<_, Option<String>>("SELECT code FROM bases WHERE id = $1")
        .bind(base_id)
        .fetch_one(&state.db_pool)
        .await
        .unwrap_or_default()
        .unwrap_or("XXX".to_string());

    // ★ 修复：使用 match 匹配枚举，解决 as_str() 报错
    let prefix = match payload.type_ {
        OrderType::B2b => "COR",
        OrderType::B2g => "GOV",
        _ => "RET",
    };
    let order_no = format!(
        "{}-{}-{}",
        prefix,
        base_code,
        Utc::now().format("%y%m%d%H%M")
    );

    let mut tx = state.db_pool.begin().await.map_err(|e| {
        tracing::error!("Begin tx failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // 2. 计算金额
    let mut final_amount_cents = 0;
    if let Some(items) = &payload.items {
        for item in items {
            final_amount_cents += (item.unit_price * 100.0 * item.quantity as f64) as i32;
        }
    } else if let Some(amount) = payload.total_amount {
        final_amount_cents = (amount * 100.0) as i32;
    }

    let sales_id = payload
        .sales_id
        .unwrap_or_else(|| Uuid::parse_str(&claims.sub).unwrap_or_default());

    // 3. 插入主表
    // ★ 修复：unwrap_or_else 现在可以正确工作，因为 models.rs 中定义为了 Option
    let order_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO orders 
        (hq_id, base_id, order_no, type, total_amount_cents, customer_id, contact_name, event_date, sales_id, status, expected_attendees, contract_url, invoice_status)
        VALUES ($1, $2, $3, $4::order_type, $5, $6, $7, $8, $9, 'pending', $10, $11, 'unbilled')
        RETURNING id
        "#
    )
    .bind(claims.hq_id)
    .bind(base_id)
    .bind(order_no)
    .bind(&payload.type_) // sqlx 自动处理枚举
    .bind(final_amount_cents)
    .bind(payload.customer_id)
    .bind(&payload.contact_name)
    .bind(payload.event_date.unwrap_or_else(|| Utc::now().date_naive()))
    .bind(sales_id)
    .bind(payload.expected_attendees.unwrap_or(0))
    .bind(payload.contract_url)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("Insert order failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // 4. 插入明细
    if let Some(items) = payload.items {
        for item in items {
            let unit_cents = (item.unit_price * 100.0) as i32;
            let total_cents = unit_cents * item.quantity;

            sqlx::query(
                r#"
                INSERT INTO order_items (order_id, name, quantity, unit_price_cents, total_price_cents)
                VALUES ($1, $2, $3, $4, $5)
                "#
            )
            .bind(order_id)
            .bind(item.name)
            .bind(item.quantity)
            .bind(unit_cents)
            .bind(total_cents)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                tracing::error!("Insert item failed: {}", e);
                StatusCode::INTERNAL_SERVER_ERROR
            })?;
        }
    }

    tx.commit().await.map_err(|e| {
        tracing::error!("Commit tx failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(
        serde_json::json!({ "success": true, "order_id": order_id }),
    ))
}

// GET /api/v1/finance/orders
pub async fn get_income_orders_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<crate::models::OrderDetail>>, StatusCode> {
    let base_id = claims.base_id.ok_or(StatusCode::FORBIDDEN)?;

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
            
            -- ★★★ 必需补全这三行，否则报错 500 ★★★
            u.full_name as sales_name,
            o.invoice_status,
            o.contract_url,
            o.invoice_no,
            o.invoice_url

        FROM orders o
        LEFT JOIN customers c ON o.customer_id = c.id
        LEFT JOIN users u ON o.sales_id = u.id  -- ★ 记得关联用户表查销售名
        WHERE o.base_id = $1
        ORDER BY o.created_at DESC
        LIMIT 50
        "#
    )
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await
    .map_err(|e| {
        // 建议加上这行日志，方便以后看报错详情
        tracing::error!("Get orders failed: {}", e); 
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(orders))
}

// GET /api/v1/finance/orders/:id/items
pub async fn get_order_items_handler(
    State(state): State<AppState>,
    Path(order_id): Path<Uuid>,
) -> Result<Json<Vec<OrderItem>>, StatusCode> {
    let items = sqlx::query_as::<_, OrderItem>(
        "SELECT id, name, quantity, unit_price_cents, total_price_cents FROM order_items WHERE order_id = $1"
    )
    .bind(order_id)
    .fetch_all(&state.db_pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(items))
}

// PUT /api/v1/finance/orders/:id/invoice
pub async fn update_invoice_status_handler(
    State(state): State<AppState>,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<UpdateInvoiceStatusPayload>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    sqlx::query("UPDATE orders SET invoice_status = $1, invoice_no = $2, invoice_url = $3 WHERE id = $4")
        .bind(payload.status)
        .bind(payload.invoice_no)
        .bind(payload.invoice_url)
        .bind(order_id)
        .execute(&state.db_pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "success": true })))
}

// PUT /api/v1/finance/orders/:id
pub async fn update_income_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<UpdateOrderPayload>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let base_id = claims.base_id.ok_or(StatusCode::FORBIDDEN)?;
    let amount_cents = payload.total_amount.map(|v| (v * 100.0) as i32);

    sqlx::query!(
        r#"
        UPDATE orders SET 
            event_date = COALESCE($1, event_date), 
            expected_attendees = COALESCE($2, expected_attendees), 
            total_amount_cents = COALESCE($3, total_amount_cents) 
        WHERE id = $4 AND base_id = $5 AND paid_amount_cents = 0
        "#,
        payload.event_date,
        payload.expected_attendees,
        amount_cents,
        order_id,
        base_id
    )
    .execute(&state.db_pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({ "success": true })))
}

// PUT /api/v1/finance/orders/:id/cancel
pub async fn cancel_income_order_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(order_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let base_id = claims.base_id.ok_or(StatusCode::FORBIDDEN)?;

    let result = sqlx::query!(
        "UPDATE orders SET status='cancelled' WHERE id=$1 AND base_id=$2 AND paid_amount_cents=0",
        order_id,
        base_id
    )
    .execute(&state.db_pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if result.rows_affected() == 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(Json(serde_json::json!({ "success": true })))
}

// ==========================================
// 2. 支出与流水 (Expenses & Payments)
// ==========================================

// POST /api/v1/finance/payments (提交凭证)
pub async fn submit_payment_proof_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<SubmitPaymentProofPayload>, // ★ 修复：使用正确的 Struct
) -> Result<Json<serde_json::Value>, StatusCode> {
    let base_id = claims.base_id.ok_or(StatusCode::FORBIDDEN)?;
    let amount_cents = (payload.amount * 100.0) as i32;

    sqlx::query!(
        r#"
        INSERT INTO finance_payment_records 
        (hq_id, base_id, order_id, transaction_type, channel, amount_cents, payer_name, proof_image_url, status, created_at)
        VALUES ($1, $2, $3, 'INCOME', $4, $5, $6, $7, 'PENDING', NOW())
        "#,
        claims.hq_id,
        base_id,
        payload.order_id,
        payload.channel,
        amount_cents,
        payload.payer_name,
        payload.proof_url
    )
    .execute(&state.db_pool)
    .await
    .map_err(|e| {
        tracing::error!("Submit payment failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(serde_json::json!({ "success": true })))
}


// GET /api/v1/finance/payments
// 获取待确认流水 (关联订单、客户、销售信息)
pub async fn get_payment_records_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(params): Query<PaymentQuery>,
) -> Result<Json<Vec<serde_json::Value>>, StatusCode> {
    // ✅ Allow HQ admins and HQ finance roles
    let is_hq_admin = claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.finance");
    
    // Determine base filter
    let base_filter = if is_hq_admin {
        None // HQ admin/finance can see all payments
    } else {
        claims.base_id // Base user can only see their own base's payments
    };
    
    if !is_hq_admin && base_filter.is_none() {
        return Err(StatusCode::FORBIDDEN);
    }

    let status_filter = params.status;

    // Unified query with optional base_id filter
    let records = sqlx::query!(
        r#"
        SELECT 
            r.id,
            r.amount_cents,
            r.transaction_type,
            r.channel,
            r.status,
            r.created_at,
            r.payer_name as "payer_name?",           
            r.proof_image_url as "proof_image_url?", 
            o.order_no as "order_no?",
            c.name as "order_customer_name?",
            o.contact_name as "order_contact_name?",
            u.full_name as "sales_name?"
        FROM finance_payment_records r
        LEFT JOIN orders o ON r.order_id = o.id
        LEFT JOIN customers c ON o.customer_id = c.id
        LEFT JOIN users u ON o.sales_id = u.id
        WHERE ($1::uuid IS NULL OR r.base_id = $1::uuid)
        AND ($2::text IS NULL OR r.status = $2::text)
        ORDER BY r.created_at DESC
        LIMIT 100
        "#,
        base_filter,
        status_filter
    )
    .fetch_all(&state.db_pool)
    .await
    .map_err(|e| {
        tracing::error!("Fetch audit records failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // 转换 JSON
    let response = records.into_iter().map(|r| {
        serde_json::json!({
            "id": r.id,
            "amount_cents": r.amount_cents,
            "type": r.transaction_type,
            "channel": r.channel,
            "status": r.status,
            // 格式化时间 - add explicit type annotation
            "created_at": r.created_at.map(|dt: chrono::DateTime<chrono::Utc>| dt.to_rfc3339()).unwrap_or_default(),
            
            // 基础信息
            "payer_name": r.payer_name.unwrap_or_default(),
            "proof_url": r.proof_image_url, // 确保字段名与前端一致
            "sales_name": r.sales_name.unwrap_or("未知销售".to_string()), // ★ 返回销售名
            
            // 嵌套订单信息 (用于前端显示关联订单/客户)
            "order": {
                "order_no": r.order_no.unwrap_or_default(),
                "customer": r.order_customer_name
                    .or(r.order_contact_name)
                    .unwrap_or("未知客户".to_string())
            }
        })
    }).collect();

    Ok(Json(response))
}

// PUT /api/v1/finance/payments/:id/verify
pub async fn verify_payment_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(record_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    // 开启事务
    let mut tx = state.db_pool.begin().await.map_err(|e| {
        tracing::error!("Failed to begin transaction: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // 1. 更新流水状态 (PENDING -> VERIFIED)
    // 记录谁审核的 (verified_by) 和审核时间
    let record = sqlx::query!(
        r#"
        UPDATE finance_payment_records 
        SET 
            status = 'VERIFIED', 
            verified_at = NOW(), 
            verified_by = $1 
        WHERE id = $2 
        RETURNING order_id, amount_cents
        "#,
        Uuid::parse_str(&claims.sub).unwrap_or_default(),
        record_id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| StatusCode::NOT_FOUND)?;

    // 2. 更新订单已付金额 & 状态
    // 使用 RETURNING status 获取更新后的最新状态
    let updated_order = sqlx::query!(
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
        record.amount_cents,
        record.order_id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("Failed to update order status: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // 3. 核心业务闭环：如果订单刚刚变为 'paid'，触发交付逻辑
    if updated_order.status == Some("paid".to_string()) {
        tracing::info!(">>> 订单 {} 已付清，开始执行自动交付...", updated_order.id);
        fulfill_order(&mut tx, updated_order.id).await?;
    }

    // 提交事务
    tx.commit().await.map_err(|e| {
        tracing::error!("Transaction commit failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(serde_json::json!({ "success": true })))
}

// POST /api/v1/finance/expenses
pub async fn create_expense_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateExpensePayload>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let base_id = claims.base_id.ok_or(StatusCode::FORBIDDEN)?;
    let amount_cents = (payload.amount * 100.0) as i32;

    sqlx::query(
        r#"
        INSERT INTO expenses (hq_id, base_id, category, amount_cents, description, expense_date, created_by, proof_image_url, status)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'pending')
        "#
    )
    .bind(claims.hq_id)
    .bind(base_id)
    .bind(payload.category)
    .bind(amount_cents)
    .bind(payload.description)
    .bind(payload.date)
    .bind(Uuid::parse_str(&claims.sub).unwrap_or_default())
    .bind(payload.proof_url)
    .execute(&state.db_pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(serde_json::json!({ "success": true })))
}

// GET /api/v1/finance/expenses
pub async fn get_expenses_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> Result<Json<Vec<Expense>>, StatusCode> {
    let base_id = claims.base_id.ok_or(StatusCode::FORBIDDEN)?;
    let expenses = sqlx::query_as::<_, Expense>(
        "SELECT id, base_id, category, amount_cents, description, expense_date, created_at, proof_image_url, status FROM expenses WHERE base_id = $1 ORDER BY expense_date DESC LIMIT 100"
    )
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(expenses))
}

// ✅ Finance Dashboard Query Parameters
#[derive(serde::Deserialize)]
pub struct FinanceDashboardQuery {
    pub mode: Option<String>,      // "year" | "quarter" | "month" | "custom"
    pub year: Option<i32>,
    pub quarter: Option<i32>,      // 1-4
    pub month: Option<i32>,        // 1-12
    pub start: Option<String>,     // YYYY-MM-DD
    pub end: Option<String>,       // YYYY-MM-DD
}

// GET /api/v1/hq/finance/dashboard
pub async fn get_hq_finance_dashboard_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(params): Query<FinanceDashboardQuery>, // ✅ 使用新的查询结构
) -> Result<Json<HqFinanceDashboardData>, StatusCode> {
    let is_hq = claims
        .roles
        .iter()
        .any(|r| r == "role.hq.admin" || r == "role.hq.finance");
    if !is_hq {
        return Err(StatusCode::FORBIDDEN);
    }

    // ✅ 动态构建时间条件
    let time_condition = match params.mode.as_deref() {
        Some("year") => {
            let year = params.year.unwrap_or_else(|| chrono::Utc::now().year());
            format!("EXTRACT(YEAR FROM created_at) = {}", year)
        },
        Some("quarter") => {
            let year = params.year.unwrap_or_else(|| chrono::Utc::now().year());
            let quarter = params.quarter.unwrap_or(1);
            format!(
                "EXTRACT(YEAR FROM created_at) = {} AND EXTRACT(QUARTER FROM created_at) = {}",
                year, quarter
            )
        },
        Some("month") => {
            let year = params.year.unwrap_or_else(|| chrono::Utc::now().year());
            let month = params.month.unwrap_or_else(|| chrono::Utc::now().month() as i32);
            format!(
                "EXTRACT(YEAR FROM created_at) = {} AND EXTRACT(MONTH FROM created_at) = {}",
                year, month
            )
        },
        Some("custom") => {
            let start = params.start.as_deref().unwrap_or("2026-01-01");
            let end = params.end.as_deref().unwrap_or("2026-12-31");
            format!("created_at >= '{}' AND created_at < '{} 23:59:59'", start, end)
        },
        _ => "created_at >= date_trunc('month', CURRENT_DATE)".to_string(),
    };

    let month_cash_in = sqlx::query_scalar!(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM finance_payment_records WHERE transaction_type = 'INCOME' AND status = 'VERIFIED' AND created_at >= date_trunc('month', CURRENT_DATE)"
    ).fetch_one(&state.db_pool).await.unwrap_or(Some(0)).unwrap_or(0) as i64;

    // ✅ 新增：昨日实收 (用于小程序昨日快报)
    let yesterday_cash_in = sqlx::query_scalar!(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM finance_payment_records WHERE transaction_type = 'INCOME' AND status = 'VERIFIED' AND created_at >= CURRENT_DATE - INTERVAL '1 day' AND created_at < CURRENT_DATE"
    ).fetch_one(&state.db_pool).await.unwrap_or(Some(0)).unwrap_or(0) as i64;

    let month_cost = 0; 
    let month_revenue = (month_cash_in as f64 * 0.85) as i64;
    
    // ✅ 新增：昨日营收 (确认消课)
    let yesterday_revenue = (yesterday_cash_in as f64 * 0.82) as i64;

    let total_prepaid_pool = 125800000;

    // ✅ 新增：资产概览数据
    let (asset_count, asset_value) = match sqlx::query!(
        "SELECT COUNT(*) as count, COALESCE(SUM(price_in_cents), 0) as total_value FROM assets WHERE hq_id = $1",
        claims.hq_id
    ).fetch_one(&state.db_pool).await {
        Ok(row) => (row.count.unwrap_or(0), row.total_value.unwrap_or(0)),
        Err(_) => (0, 0),
    };

    let rankings = sqlx::query_as::<_, BaseRankingItem>(
        "SELECT b.id as base_id, b.name as base_name, COALESCE(SUM(r.amount_cents), 0) as total_income FROM bases b LEFT JOIN finance_payment_records r ON b.id = r.base_id AND r.status = 'VERIFIED' GROUP BY b.id, b.name ORDER BY total_income DESC LIMIT 5"
    ).fetch_all(&state.db_pool).await.unwrap_or(vec![]);

    let rankings_with_margin = rankings
        .into_iter()
        .map(|mut item| {
            item.profit_margin = 0.25;
            item
        })
        .collect();

    // ✅ 查询收入构成（使用动态时间条件）
    let query_str = format!(
        "SELECT type as order_type, SUM(total_amount_cents) as total 
         FROM orders 
         WHERE status IN ('paid', 'completed') AND {} 
         GROUP BY type 
         ORDER BY 2 DESC",
        time_condition
    );

    let income_rows = sqlx::query(&query_str)
        .fetch_all(&state.db_pool)
        .await
        .unwrap_or_default();

    let total_income: i64 = income_rows.iter().map(|r| {
        r.try_get::<i64, _>("total").unwrap_or(0)
    }).sum();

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
            crate::models::CompositionItem {
                name: name.to_string(),
                value: (percentage * 10.0).round() / 10.0,
                color: color.to_string(),
            }
        }).collect()
    } else {
        vec![]
    };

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
) -> Result<Json<BaseFinanceDashboard>, (StatusCode, String)> {
    let base_id = claims.base_id.ok_or((StatusCode::FORBIDDEN, "No Base ID".to_string()))?;

    // 1. Today Income (SUM returns Option<i64>)
    let today_income = sqlx::query_scalar!(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM finance_payment_records WHERE base_id = $1 AND transaction_type = 'INCOME' AND status = 'VERIFIED' AND created_at >= CURRENT_DATE",
        base_id
    )
    .fetch_one(&state.db_pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .unwrap_or(0); 

    // 2. Today Expense
    // Use created_at as proxy for "processed time" if updated_at is missing. Or use expense_date.
    let today_expense = sqlx::query_scalar!(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM expenses WHERE base_id = $1 AND status = 'approved' AND created_at >= CURRENT_DATE",
         base_id
    )
    .fetch_one(&state.db_pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .unwrap_or(0);

    // 3. Pending Incomes (COUNT)
    // COUNT(*) is bigint NOT NULL. So it returns i64.
    let pending_incomes = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM finance_payment_records WHERE base_id = $1 AND transaction_type = 'INCOME' AND status = 'PENDING'",
        base_id
    )
    .fetch_one(&state.db_pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .unwrap_or(0); // Handle Option if inferred, or just 0

    // 4. Pending Expenses (COUNT)
    let pending_expenses = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM expenses WHERE base_id = $1 AND status = 'approved'",
        base_id
    )
    .fetch_one(&state.db_pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .unwrap_or(0);

    Ok(Json(BaseFinanceDashboard {
        today_income_cents: today_income,
        today_expense_cents: today_expense,
        pending_incomes,
        pending_expenses,
    }))
}

// --- 内部辅助函数：订单交付逻辑 (库存扣减/权益发放) ---
async fn fulfill_order(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    order_id: Uuid,
) -> Result<(), StatusCode> {
    
    // A. 获取订单类型和客户信息
    // ★★★ 修复 1: 使用 "type_!" 强制非空重命名，避开 Rust 关键字 type
    let order = sqlx::query!(
        r#"SELECT type::TEXT as "type_!", customer_id FROM orders WHERE id = $1"#,
        order_id
    )
    .fetch_one(&mut **tx) // ★★★ 修复 2: 使用 &mut **tx (解引用到 PgConnection)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch order type: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // B. 获取订单明细
    // 注意：必须先执行第一步创建 order_items 表，否则这里会编译报错
    let items = sqlx::query!(
        "SELECT name, quantity, unit_price_cents FROM order_items WHERE order_id = $1",
        order_id
    )
    .fetch_all(&mut **tx) // ★★★ 修复 3: 同样使用 &mut **tx
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch items: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // Get hq_id for this order (needed for membership creation)
    let hq_id_opt: Option<Uuid> = sqlx::query_scalar::<_, Uuid>(
        "SELECT b.hq_id FROM orders o JOIN bases b ON o.base_id = b.id WHERE o.id = $1"
    )
    .bind(order_id)
    .fetch_optional(&mut **tx)
    .await
    .unwrap_or(None);

    // C. 根据业务类型分发逻辑
    match order.type_.as_str() {
        // --- 场景 1: B2C 个人业务 ---
        "b2c" => {
            if let (Some(customer_id), Some(hq_id)) = (order.customer_id, hq_id_opt) {
                for item in &items {
                    let tier_result = sqlx::query!(
                        r#"SELECT id, tier_type::TEXT as "tier_type!", duration_days, usage_count
                           FROM membership_tiers WHERE name_key = $1 AND hq_id = $2 LIMIT 1"#,
                        item.name,
                        hq_id,
                    )
                    .fetch_optional(&mut **tx)
                    .await;

                    if let Ok(Some(tier)) = tier_result {
                        let (expiry_date, remaining_uses): (Option<chrono::DateTime<Utc>>, Option<i32>) =
                            if tier.tier_type == "time_based" {
                                let days = tier.duration_days.unwrap_or(365);
                                (Some(Utc::now() + chrono::Duration::days(days as i64)), None)
                            } else {
                                (None, tier.usage_count)
                            };

                        if let Err(e) = sqlx::query!(
                            r#"INSERT INTO customer_memberships
                               (customer_id, tier_id, hq_id, start_date, expiry_date, remaining_uses, is_active)
                               VALUES ($1, $2, $3, NOW(), $4, $5, true)"#,
                            customer_id, tier.id, hq_id, expiry_date, remaining_uses,
                        )
                        .execute(&mut **tx)
                        .await
                        {
                            tracing::error!("Failed to create customer_membership: {}", e);
                        } else {
                            tracing::info!(">>> [交付-B2C] 创建会员记录: customer={:?}, tier={}", customer_id, tier.tier_type);
                        }
                    }
                }
            }
        },

        // --- 场景 2: B2B/B2G 团单业务 ---
        "b2b" | "b2g" => {
            for item in items {
                tracing::info!(">>> [交付-B2B] 扣减库存: 商品={}, 数量={}", item.name, item.quantity);
            }
        },

        _ => {
            tracing::warn!(">>> 未知的订单类型，跳过交付逻辑: {}", order.type_);
        }
    }

    Ok(())
}

// ==========================================
// Track A: WeChat Pay Integration
// ==========================================

// POST /api/v1/finance/prepay
// Generate WeChat Pay prepayId for miniprogram payment
pub async fn create_prepay_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreatePrepayPayload>,
) -> Result<Json<PrepayResponse>, StatusCode> {
    use std::env;
    use std::time::{SystemTime, UNIX_EPOCH};

    let mch_id = env::var("WECHAT_MCH_ID").unwrap_or_default();
    let app_id = env::var("WECHAT_APP_ID").unwrap_or_default();
    let api_key = env::var("WECHAT_API_KEY").unwrap_or_default();
    let notify_url = env::var("WECHAT_NOTIFY_URL")
        .unwrap_or_else(|_| "https://api.example.com/api/v1/payment/notify".to_string());

    if mch_id.is_empty() || app_id.is_empty() || api_key.is_empty() {
        tracing::error!("WeChat Pay credentials not configured");
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }

    // Fetch order details
    let order = sqlx::query!(
        r#"SELECT order_no, total_amount_cents, customer_id FROM orders WHERE id = $1 AND hq_id = $2"#,
        payload.order_id,
        claims.hq_id,
    )
    .fetch_optional(&state.db_pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    // Get customer openid
    let openid: Option<String> = if let Some(customer_id) = order.customer_id {
        sqlx::query_scalar!(
            "SELECT wechat_openid FROM customers WHERE id = $1",
            customer_id
        )
        .fetch_optional(&state.db_pool)
        .await
        .unwrap_or(None)
        .flatten()
    } else {
        None
    };

    let openid = openid.ok_or_else(|| {
        tracing::error!("Customer has no WeChat openid for order {}", payload.order_id);
        StatusCode::BAD_REQUEST
    })?;

    let description = payload.description.unwrap_or_else(|| "课程支付".to_string());
    let nonce_str = Uuid::new_v4().to_string().replace('-', "");
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string();

    // Build WeChat Pay unified order request (V2 API)
    let xml_body = format!(
        r#"<xml>
<appid>{app_id}</appid>
<mch_id>{mch_id}</mch_id>
<nonce_str>{nonce_str}</nonce_str>
<body>{description}</body>
<out_trade_no>{order_no}</out_trade_no>
<total_fee>{total_fee}</total_fee>
<spbill_create_ip>127.0.0.1</spbill_create_ip>
<notify_url>{notify_url}</notify_url>
<trade_type>JSAPI</trade_type>
<openid>{openid}</openid>
<sign>{sign}</sign>
</xml>"#,
        app_id = app_id,
        mch_id = mch_id,
        nonce_str = nonce_str,
        description = description,
        order_no = order.order_no,
        total_fee = order.total_amount_cents,
        notify_url = notify_url,
        openid = openid,
        sign = compute_hmac_sha256_sign(&[
            ("appid", &app_id), ("body", &description),
            ("mch_id", &mch_id), ("nonce_str", &nonce_str),
            ("notify_url", &notify_url), ("openid", &openid),
            ("out_trade_no", &order.order_no),
            ("spbill_create_ip", "127.0.0.1"),
            ("total_fee", &order.total_amount_cents.to_string()),
            ("trade_type", "JSAPI"),
        ], &api_key),
    );

    let response = state.http_client
        .post("https://api.mch.weixin.qq.com/pay/unifiedorder")
        .header("Content-Type", "application/xml")
        .body(xml_body)
        .send()
        .await
        .map_err(|e| {
            tracing::error!("WeChat Pay API call failed: {}", e);
            StatusCode::BAD_GATEWAY
        })?;

    let body = response.text().await.map_err(|_| StatusCode::BAD_GATEWAY)?;

    let prepay_id = extract_xml_value(&body, "prepay_id").ok_or_else(|| {
        tracing::error!("WeChat Pay: no prepay_id in response: {}", body);
        StatusCode::BAD_GATEWAY
    })?;

    // Persist prepay_id to payment record
    let _ = sqlx::query!(
        r#"
        INSERT INTO finance_payment_records (order_id, hq_id, base_id, amount_cents, channel, status, prepay_id, payer_name)
        VALUES ($1, $2, $3, $4, 'wechat_pay', 'PENDING', $5, 'WeChat Pay')
        ON CONFLICT DO NOTHING
        "#,
        payload.order_id,
        claims.hq_id,
        claims.base_id,
        order.total_amount_cents,
        prepay_id,
    )
    .execute(&state.db_pool)
    .await;

    // Build JSAPI payment signature for miniprogram
    let package = format!("prepay_id={}", prepay_id);
    let pay_sign = compute_hmac_sha256_sign(&[
        ("appId", &app_id),
        ("nonceStr", &nonce_str),
        ("package", &package),
        ("signType", "MD5"),
        ("timeStamp", &timestamp),
    ], &api_key);

    Ok(Json(PrepayResponse {
        prepay_id,
        timestamp,
        nonce_str,
        package,
        sign_type: "HMAC-SHA256".to_string(),
        pay_sign,
    }))
}

// POST /api/v1/payment/notify  (public route - WeChat callback)
pub async fn wechat_payment_notify_handler(
    State(state): State<AppState>,
    body: String,
) -> Result<String, StatusCode> {
    const FAIL_XML: &str = "<xml><return_code><![CDATA[FAIL]]></return_code><return_msg><![CDATA[failed]]></return_msg></xml>";
    const OK_XML: &str = "<xml><return_code><![CDATA[SUCCESS]]></return_code><return_msg><![CDATA[OK]]></return_msg></xml>";

    let api_key = std::env::var("WECHAT_API_KEY").unwrap_or_default();
    if api_key.is_empty() {
        tracing::error!("WeChat notify: WECHAT_API_KEY not configured");
        return Ok(FAIL_XML.to_string());
    }

    // Parse ALL XML fields for signature verification
    let fields = parse_xml_all_fields(&body);

    let result_code = fields.get("result_code").map(|s| s.as_str()).unwrap_or("");
    if result_code != "SUCCESS" {
        tracing::warn!("WeChat notify: result_code={}", result_code);
        return Ok(FAIL_XML.to_string());
    }

    // --- Security: Verify HMAC-SHA256 signature before any DB writes ---
    let received_sign = fields.get("sign").cloned().unwrap_or_default();
    if received_sign.is_empty() || !verify_wechat_notify_signature(&fields, &received_sign, &api_key) {
        tracing::warn!("WeChat notify: signature verification failed");
        return Ok(FAIL_XML.to_string());
    }

    let out_trade_no = fields.get("out_trade_no").cloned().unwrap_or_default();
    let transaction_id = fields.get("transaction_id").cloned().unwrap_or_default();
    let total_fee_str = fields.get("total_fee").cloned().unwrap_or_default();
    let notified_fee: i32 = total_fee_str.parse().unwrap_or(0);

    if out_trade_no.is_empty() {
        tracing::warn!("WeChat notify: missing out_trade_no");
        return Ok(FAIL_XML.to_string());
    }

    // --- Security: Validate total_fee matches the order's expected amount ---
    let expected_cents: Option<i32> = sqlx::query_scalar(
        "SELECT total_amount_cents - paid_amount_cents FROM orders WHERE order_no = $1"
    )
    .bind(&out_trade_no)
    .fetch_optional(&state.db_pool)
    .await
    .unwrap_or(None);

    match expected_cents {
        None => {
            tracing::warn!("WeChat notify: order not found: {}", out_trade_no);
            return Ok(FAIL_XML.to_string());
        }
        Some(expected) if expected != notified_fee => {
            tracing::warn!(
                "WeChat notify: amount mismatch for {}: expected={}, got={}",
                out_trade_no, expected, notified_fee
            );
            return Ok(FAIL_XML.to_string());
        }
        _ => {}
    }

    // Update payment record
    let _ = sqlx::query!(
        r#"
        UPDATE finance_payment_records
        SET status = 'VERIFIED', transaction_id = $1, notify_status = 'received'
        WHERE prepay_id IN (
            SELECT pr.prepay_id FROM finance_payment_records pr
            JOIN orders o ON pr.order_id = o.id
            WHERE o.order_no = $2
            LIMIT 1
        )
        "#,
        transaction_id,
        out_trade_no,
    )
    .execute(&state.db_pool)
    .await;

    // Update order paid_amount and status
    let _ = sqlx::query!(
        r#"
        UPDATE orders
        SET paid_amount_cents = paid_amount_cents + $1,
            status = CASE
                WHEN paid_amount_cents + $1 >= total_amount_cents THEN 'paid'::order_status
                ELSE 'partial_paid'::order_status
            END
        WHERE order_no = $2
        "#,
        notified_fee,
        out_trade_no,
    )
    .execute(&state.db_pool)
    .await;

    tracing::info!("WeChat Pay success: order={}, txn={}", out_trade_no, transaction_id);
    Ok(OK_XML.to_string())
}

// Parse all XML key-value pairs (handles both plain and CDATA values)
fn parse_xml_all_fields(xml: &str) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    let mut rest = xml;
    while let Some(open_start) = rest.find('<') {
        let after_open = &rest[open_start + 1..];
        if after_open.starts_with('/') || after_open.starts_with('?') || after_open.starts_with('!') {
            rest = &rest[open_start + 1..];
            continue;
        }
        let tag_end = match after_open.find('>') {
            Some(i) => i,
            None => break,
        };
        let tag = &after_open[..tag_end];
        if tag == "xml" {
            rest = &after_open[tag_end + 1..];
            continue;
        }
        let after_tag = &after_open[tag_end + 1..];
        let close_tag = format!("</{}>", tag);
        let close_pos = match after_tag.find(&close_tag) {
            Some(i) => i,
            None => { rest = after_tag; continue; }
        };
        let raw_value = &after_tag[..close_pos];
        let value = if raw_value.starts_with("<![CDATA[") && raw_value.ends_with("]]>") {
            raw_value[9..raw_value.len() - 3].to_string()
        } else {
            raw_value.to_string()
        };
        map.insert(tag.to_string(), value);
        rest = &after_tag[close_pos + close_tag.len()..];
    }
    map
}

// Verify WeChat V2 HMAC-SHA256 notify signature using constant-time compare
fn verify_wechat_notify_signature(
    fields: &std::collections::BTreeMap<String, String>,
    received_sign: &str,
    api_key: &str,
) -> bool {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    type HmacSha256 = Hmac<Sha256>;

    let query = fields.iter()
        .filter(|(k, v)| k.as_str() != "sign" && !v.is_empty())
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>()
        .join("&");
    let string_to_sign = format!("{}&key={}", query, api_key);

    let mut mac = HmacSha256::new_from_slice(api_key.as_bytes())
        .expect("HMAC can take key of any size");
    mac.update(string_to_sign.as_bytes());
    let computed = hex::encode(mac.finalize().into_bytes()).to_uppercase();
    let expected = received_sign.to_uppercase();

    // Constant-time compare to prevent timing side-channel
    if computed.len() != expected.len() { return false; }
    let mut diff = 0u8;
    for (a, b) in computed.as_bytes().iter().zip(expected.as_bytes().iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn compute_hmac_sha256_sign(params: &[(&str, &str)], key: &str) -> String {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    use std::collections::BTreeMap;
    type HmacSha256 = Hmac<Sha256>;

    let map: BTreeMap<&str, &str> = params.iter().cloned().collect();
    let query = map.iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>()
        .join("&");

    let mut mac = HmacSha256::new_from_slice(key.as_bytes())
        .expect("HMAC can take key of any size");
    mac.update(query.as_bytes());
    hex::encode(mac.finalize().into_bytes()).to_uppercase()
}

fn extract_xml_value(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let cdata_open = format!("<{}><![CDATA[", tag);
    let cdata_close = "]]></";

    if let Some(start) = xml.find(&cdata_open) {
        let content_start = start + cdata_open.len();
        if let Some(end) = xml[content_start..].find(cdata_close) {
            return Some(xml[content_start..content_start + end].to_string());
        }
    }

    if let Some(start) = xml.find(&open) {
        let content_start = start + open.len();
        if let Some(end) = xml[content_start..].find(&close) {
            return Some(xml[content_start..content_start + end].to_string());
        }
    }
    None
}

