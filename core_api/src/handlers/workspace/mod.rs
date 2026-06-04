/*
 * src/handlers/workspace/mod.rs
 * 职责: 基地工作台 — 总览、财务摘要、员工列表、通知
 */
pub mod approval;
pub mod report;

use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};
use super::{AppError, AppResult, AppState};
use crate::models::Claims;

// ── 公开响应类型 ─────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct WorkspaceOverview {
    pub approvals: ApprovalCounts,
    pub risks: Vec<RiskItem>,
}

#[derive(Debug, Serialize)]
pub struct ApprovalCounts {
    pub discount: i64,
    pub refund: i64,
    pub expense: i64,
    pub leave: i64,
}

#[derive(Debug, Serialize)]
pub struct RiskItem {
    pub id: String,
    pub text: String,
    pub desc: String,
}

#[derive(Debug, Serialize)]
pub struct FinanceSummary {
    pub today_income_cents: i64,
    pub month_income_cents: i64,
    pub month_expense_cents: i64,
    pub recent_transactions: Vec<TransactionItem>,
}

#[derive(Debug, Serialize)]
pub struct TransactionItem {
    pub id: Uuid,
    pub title: String,
    pub amount_cents: i64,
    pub type_: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct StaffItem {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub role: String,
    pub phone_number: Option<String>,
    pub avatar_url: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateNoticePayload {
    pub title: String,
    pub content: String,
    pub priority: Option<String>,
}

// ── 本地查询辅助结构 ─────────────────────────────────────────────────────────

#[derive(sqlx::FromRow)]
struct OrderRow {
    id: Uuid,
    order_no: String,
    total_amount_cents: i32,
    created_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct RecentExpenseRow {
    id: Uuid,
    description: Option<String>,
    amount_cents: i32,
    created_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct StaffRow {
    id: Uuid,
    name: Option<String>,
    email: String,
    role: Option<String>,
    phone_number: Option<String>,
    avatar_url: Option<String>,
    status: Option<String>,
    created_at: Option<DateTime<Utc>>,
}

// ── Handlers ─────────────────────────────────────────────────────────────────

pub async fn get_workspace_overview_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<WorkspaceOverview>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let discount_count: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM orders WHERE base_id = $1 AND approval_status = 'pending' AND discount_amount_cents > 0"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let refund_count: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM refund_requests WHERE base_id = $1 AND status = 'pending'"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let expense_count: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM expenses WHERE base_id = $1 AND status = 'pending'"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let leave_count: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM leave_requests WHERE base_id = $1 AND status = 'pending'"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let overdue_count: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM orders WHERE base_id = $1 AND status = 'pending' AND created_at < NOW() - INTERVAL '7 days'"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let mut risks = Vec::new();
    if overdue_count > 0 {
        risks.push(RiskItem {
            id: "OVERDUE_ORDERS".to_string(),
            text: "回款逾期预警".to_string(),
            desc: format!("有{}笔订单逾期超过7天未付款", overdue_count),
        });
    }

    Ok(Json(WorkspaceOverview {
        approvals: ApprovalCounts { discount: discount_count, refund: refund_count, expense: expense_count, leave: leave_count },
        risks,
    }))
}

pub async fn get_finance_summary_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<FinanceSummary>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let today_income: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT SUM(total_amount_cents) FROM orders WHERE base_id = $1 AND status = 'paid' AND created_at >= CURRENT_DATE"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let month_income: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT SUM(total_amount_cents) FROM orders WHERE base_id = $1 AND status = 'paid' AND created_at >= date_trunc('month', CURRENT_DATE)"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let month_expense: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT SUM(amount_cents) FROM expenses WHERE base_id = $1 AND status = 'approved' AND created_at >= date_trunc('month', CURRENT_DATE)"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let recent_orders = sqlx::query_as::<_, OrderRow>(
        "SELECT id, order_no, total_amount_cents, created_at FROM orders WHERE base_id = $1 AND status = 'paid' ORDER BY created_at DESC LIMIT 5"
    ).bind(base_id).fetch_all(&state.db_pool).await.unwrap_or_default();

    let recent_expenses = sqlx::query_as::<_, RecentExpenseRow>(
        "SELECT id, description, amount_cents, created_at FROM expenses WHERE base_id = $1 AND status = 'approved' ORDER BY created_at DESC LIMIT 5"
    ).bind(base_id).fetch_all(&state.db_pool).await.unwrap_or_default();

    let mut transactions = Vec::new();
    for o in recent_orders {
        transactions.push(TransactionItem {
            id: o.id,
            title: format!("收入-订单 {}", o.order_no),
            amount_cents: o.total_amount_cents as i64,
            type_: "income".to_string(),
            created_at: o.created_at.unwrap_or_else(Utc::now),
        });
    }
    for e in recent_expenses {
        transactions.push(TransactionItem {
            id: e.id,
            title: format!("支出-{}", e.description.unwrap_or("未知".to_string())),
            amount_cents: e.amount_cents as i64,
            type_: "expense".to_string(),
            created_at: e.created_at.unwrap_or_else(Utc::now),
        });
    }
    transactions.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    transactions.truncate(10);

    Ok(Json(FinanceSummary {
        today_income_cents: today_income,
        month_income_cents: month_income,
        month_expense_cents: month_expense,
        recent_transactions: transactions,
    }))
}

pub async fn get_base_staff_list_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<StaffItem>>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let rows = sqlx::query_as::<_, StaffRow>(
        r#"
        SELECT
            id,
            full_name as name,
            email,
            (SELECT r.name_key FROM user_roles ur JOIN roles r ON ur.role_id = r.id WHERE ur.user_id = users.id LIMIT 1) as role,
            phone_number,
            NULL::text as avatar_url,
            staff_status::text as status,
            created_at
        FROM users
        WHERE base_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(base_id).fetch_all(&state.db_pool).await?;

    let items = rows.into_iter().map(|r| StaffItem {
        id: r.id,
        name: r.name.unwrap_or_else(|| "Unknown".to_string()),
        email: r.email,
        role: r.role.unwrap_or_else(|| "unknown".to_string()),
        phone_number: r.phone_number,
        avatar_url: r.avatar_url,
        status: r.status.unwrap_or_else(|| "unknown".to_string()),
        created_at: r.created_at.unwrap_or_else(Utc::now),
    }).collect();

    Ok(Json(items))
}

pub async fn create_notice_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateNoticePayload>,
) -> AppResult<Json<serde_json::Value>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)?;

    sqlx::query(
        "INSERT INTO notices (base_id, title, content, priority, created_by) VALUES ($1, $2, $3, $4, $5)"
    )
    .bind(base_id).bind(&payload.title).bind(&payload.content)
    .bind(payload.priority.unwrap_or("normal".to_string())).bind(user_id)
    .execute(&state.db_pool).await?;

    Ok(Json(serde_json::json!({ "success": true })))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/api/v1/base/workspace/overview", get(get_workspace_overview_handler))
        .route("/api/v1/base/approval/list", get(approval::get_approval_list_handler))
        .route("/api/v1/base/approval/action", post(approval::handle_approval_action_handler))
        .route("/api/v1/base/finance/summary", get(get_finance_summary_handler))
        .route("/api/v1/base/staff/list", get(get_base_staff_list_handler))
        .route("/api/v1/base/report/stats", get(report::get_report_stats_handler))
        .route("/api/v1/base/notice/create", post(create_notice_handler))
}
