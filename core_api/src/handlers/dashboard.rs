/*
 * src/handlers/dashboard.rs
 * 职责: 基地老板决策看板 (P7: 迁移至 AppError)
 */

use axum::{extract::State, Json};
use serde::Serialize;
use super::{AppError, AppResult, AppState};
use crate::models::Claims;
use chrono::{Datelike, Utc};

// ── 1. 响应数据结构 ──────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct DashboardOverview {
    pub timestamp: chrono::DateTime<Utc>,
    pub base_id: uuid::Uuid,
    pub base_name: String,
    pub metrics: DashboardMetrics,
}

#[derive(Serialize)]
pub struct DashboardMetrics {
    pub cash_flow: CashFlowMetric,
    pub today_revenue: TodayRevenueMetric,
    pub students: StudentsMetric,
    pub recruitment: RecruitmentMetric,
    pub revenue_progress: RevenueProgressMetric,
    pub profitability: ProfitabilityMetric,
    pub tob_status: ToBStatusMetric,
    pub alerts: AlertsMetric,
    pub trends: TrendMetric,
    pub customer_composition: Vec<CompositionMetric>,
    pub upcoming_events: Vec<EventMetric>,
    pub todo_list: Vec<TodoMetric>,
}

#[derive(Serialize)]
pub struct TrendMetric { pub labels: Vec<String>, pub revenue: Vec<i32>, pub students: Vec<i64> }

#[derive(Serialize)]
pub struct CompositionMetric { pub name: String, pub value: i64, pub color: String }

#[derive(Serialize)]
pub struct EventMetric { pub date: String, pub customer_name: String, pub type_name: String, pub headcount: i64 }

#[derive(Serialize)]
pub struct TodoMetric { pub id: String, pub title: String, pub tag: String, pub tag_color: String, pub date: String }

#[derive(Serialize)]
pub struct CashFlowMetric {
    pub cash_on_hand: i32, pub accounts_receivable: i32, pub overdue_count: i64,
    pub available_funds: i32, pub runway_months: f32, pub status: String,
}

#[derive(Serialize)]
pub struct TodayRevenueMetric { pub total: i32, pub toc: i32, pub tob: i32, pub order_count: i64 }

#[derive(Serialize)]
pub struct StudentsMetric {
    pub active_students: i64, pub capacity: i32, pub utilization_rate: f32,
    pub this_month_new: i64, pub this_month_churned: i64, pub net_growth: i64, pub trend: String,
}

#[derive(Serialize)]
pub struct RecruitmentMetric {
    pub leads_count: i64, pub trial_scheduled: i64, pub trial_completed: i64,
    pub trial_converted: i64, pub signed_count: i64, pub trial_conversion_rate: f32,
    pub overall_conversion_rate: f32, pub cac: i32, pub ltv: i32, pub ltv_cac_ratio: f32, pub status: String,
}

#[derive(Serialize)]
pub struct RevenueProgressMetric {
    pub target: i32, pub actual: i32, pub completion_rate: f32,
    pub days_passed: i32, pub days_total: i32, pub expected_pace: i32,
    pub pace_status: String, pub projection: i32,
}

#[derive(Serialize)]
pub struct ProfitabilityMetric {
    pub total_revenue: i32, pub toc_revenue: i32, pub tob_revenue: i32,
    pub total_expense: i32, pub gross_profit: i32, pub gross_margin: f32,
    pub tob_ratio: f32, pub tob_target: f32, pub profit_status: String,
}

#[derive(Serialize)]
pub struct ToBStatusMetric {
    pub tomorrow_events_count: i64, pub in_progress_count: i64,
    pub in_progress_amount: i32, pub overdue_count: i64,
}

#[derive(Serialize)]
pub struct AlertsMetric { pub critical: Vec<Alert>, pub warning: Vec<Alert>, pub info: Vec<Alert> }

#[derive(Serialize)]
pub struct Alert {
    pub alert_type: String, pub severity: String,
    pub count: Option<i64>, pub amount: Option<i32>, pub value: Option<f32>, pub message: String,
}

// ── 本地查询辅助结构 ─────────────────────────────────────────────────────────

#[derive(sqlx::FromRow)]
struct ReceivableRow { count: i64, amount: i64 }

#[derive(sqlx::FromRow)]
struct TodayRevenueRow { count: i64, toc: i64, tob: i64, total: i64 }

#[derive(sqlx::FromRow)]
struct TrialStatsRow { total: i64, completed: i64 }

#[derive(sqlx::FromRow)]
struct ProfitabilityRow { toc: i64, tob: i64, total: i64 }

#[derive(sqlx::FromRow)]
struct ToBProgressRow { count: i64, amount: i64 }

#[derive(sqlx::FromRow)]
struct TrendRow { day: String, revenue: i64, count: i64 }

#[derive(sqlx::FromRow)]
struct CompositionRow { type_: String, count: i64 }

#[derive(sqlx::FromRow)]
struct EventRow { date: String, customer_name: String, type_: String, headcount: i64 }

// ── 2. 主 Handler ─────────────────────────────────────────────────────────────

pub async fn get_dashboard_overview_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<DashboardOverview>> {
    if !claims.roles.iter().any(|r| r.starts_with("role.base.")) {
        return Err(AppError::Forbidden("base role required".to_string()));
    }
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let base_name = sqlx::query_scalar::<_, String>("SELECT name FROM bases WHERE id = $1")
        .bind(base_id).fetch_one(&state.db_pool).await?;

    let cash_flow = get_cash_flow_metric(&state, base_id).await?;
    let today_revenue = get_today_revenue_metric(&state, base_id).await?;
    let students = get_students_metric(&state, base_id).await?;
    let recruitment = get_recruitment_metric(&state, base_id).await?;
    let revenue_progress = get_revenue_progress_metric(&state, base_id).await?;
    let profitability = get_profitability_metric(&state, base_id).await?;
    let tob_status = get_tob_status_metric(&state, base_id).await?;
    let alerts = get_alerts_metric(&cash_flow, &profitability).await?;
    let trends = get_trends_metric(&state, base_id).await?;
    let customer_composition = get_composition_metric(&state, base_id).await?;
    let upcoming_events = get_upcoming_events_metric(&state, base_id).await?;
    let todo_list = get_todo_list_metric(&state, base_id).await?;

    Ok(Json(DashboardOverview {
        timestamp: Utc::now(), base_id, base_name,
        metrics: DashboardMetrics {
            cash_flow, today_revenue, students, recruitment, revenue_progress,
            profitability, tob_status, alerts, trends, customer_composition,
            upcoming_events, todo_list,
        },
    }))
}

// ── 3. 指标计算函数 ──────────────────────────────────────────────────────────

async fn get_cash_flow_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<CashFlowMetric> {
    let cash_on_hand: i32 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(balance_cents), 0) FROM finance_accounts WHERE base_id = $1 AND account_type = 'cash' AND is_active = true"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let receivable = sqlx::query_as::<_, ReceivableRow>(
        r#"
        SELECT
            COUNT(*) as count,
            COALESCE(SUM(total_amount_cents - paid_amount_cents), 0) as amount
        FROM orders
        WHERE base_id = $1
          AND status IN ('pending', 'partial_paid')
          AND (due_date < CURRENT_DATE - INTERVAL '7 days' OR due_date IS NULL)
        "#,
    ).bind(base_id).fetch_one(&state.db_pool).await?;

    let avg_monthly_expense: Option<i32> = sqlx::query_scalar(
        r#"
        SELECT AVG(monthly_expense)::INT FROM (
            SELECT SUM(amount_cents) as monthly_expense
            FROM expenses
            WHERE base_id = $1 AND expense_date >= CURRENT_DATE - INTERVAL '3 months'
            GROUP BY EXTRACT(MONTH FROM expense_date)
        ) as monthly_avg
        "#
    ).bind(base_id).fetch_optional(&state.db_pool).await?.flatten();

    let runway_months = match avg_monthly_expense {
        Some(e) if e > 0 => cash_on_hand as f32 / e as f32,
        _ => 999.0,
    };

    let status = if runway_months < 1.0 { "critical" } else if runway_months < 2.0 { "warning" } else { "healthy" };

    Ok(CashFlowMetric {
        cash_on_hand, accounts_receivable: receivable.amount as i32,
        overdue_count: receivable.count, available_funds: cash_on_hand,
        runway_months, status: status.to_string(),
    })
}

async fn get_today_revenue_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<TodayRevenueMetric> {
    let result = sqlx::query_as::<_, TodayRevenueRow>(
        r#"
        SELECT
            COUNT(*) as count,
            COALESCE(SUM(CASE WHEN type = 'b2c' THEN paid_amount_cents ELSE 0 END), 0) as toc,
            COALESCE(SUM(CASE WHEN type = 'b2b' THEN paid_amount_cents ELSE 0 END), 0) as tob,
            COALESCE(SUM(paid_amount_cents), 0) as total
        FROM orders
        WHERE base_id = $1
          AND (DATE(paid_date) = CURRENT_DATE OR (status = 'paid' AND DATE(updated_at) = CURRENT_DATE))
        "#,
    ).bind(base_id).fetch_one(&state.db_pool).await?;

    Ok(TodayRevenueMetric {
        total: result.total as i32, toc: result.toc as i32,
        tob: result.tob as i32, order_count: result.count,
    })
}

async fn get_students_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<StudentsMetric> {
    let active_students: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT p.id) FROM participants p INNER JOIN customers c ON p.customer_id = c.id WHERE c.base_id = $1 AND p.is_active = true"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let this_month_new: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT p.id) FROM participants p INNER JOIN customers c ON p.customer_id = c.id WHERE c.base_id = $1 AND p.created_at >= DATE_TRUNC('month', CURRENT_DATE) AND p.is_active = true"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let this_month_churned: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM participant_status_changes psc WHERE psc.base_id = $1 AND psc.changed_to = 'inactive' AND psc.changed_at >= DATE_TRUNC('month', CURRENT_DATE)"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let net_growth = this_month_new - this_month_churned;
    let trend = if net_growth > 0 { "up" } else if net_growth < 0 { "down" } else { "stable" };
    let capacity = 500;

    Ok(StudentsMetric {
        active_students, capacity, utilization_rate: active_students as f32 / capacity as f32,
        this_month_new, this_month_churned, net_growth, trend: trend.to_string(),
    })
}

async fn get_recruitment_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<RecruitmentMetric> {
    let leads_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM leads WHERE base_id = $1 AND created_at >= DATE_TRUNC('month', CURRENT_DATE)"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let trial_stats = sqlx::query_as::<_, TrialStatsRow>(
        r#"
        SELECT
            COUNT(*) as total,
            COUNT(CASE WHEN status = 'completed' THEN 1 END) as completed
        FROM trial_classes
        WHERE base_id = $1 AND created_at >= DATE_TRUNC('month', CURRENT_DATE)
        "#,
    ).bind(base_id).fetch_one(&state.db_pool).await?;

    let signed_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM customers WHERE base_id = $1 AND created_at >= DATE_TRUNC('month', CURRENT_DATE)"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let trial_conversion_rate = if trial_stats.completed > 0 { signed_count as f32 / trial_stats.completed as f32 } else { 0.0 };
    let overall_conversion_rate = if leads_count > 0 { signed_count as f32 / leads_count as f32 } else { 0.0 };
    let cac = 800; let ltv = 3500;
    let ltv_cac_ratio = ltv as f32 / cac as f32;
    let status = if ltv_cac_ratio > 3.0 { "healthy" } else if ltv_cac_ratio > 1.5 { "warning" } else { "poor" };

    Ok(RecruitmentMetric {
        leads_count, trial_scheduled: trial_stats.total, trial_completed: trial_stats.completed,
        trial_converted: signed_count, signed_count, trial_conversion_rate, overall_conversion_rate,
        cac, ltv, ltv_cac_ratio, status: status.to_string(),
    })
}

async fn get_revenue_progress_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<RevenueProgressMetric> {
    let actual: i32 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(total_amount_cents), 0)
        FROM orders
        WHERE base_id = $1
          AND status IN ('paid', 'partial_paid')
          AND EXTRACT(MONTH FROM paid_date) = EXTRACT(MONTH FROM CURRENT_DATE)
          AND EXTRACT(YEAR FROM paid_date) = EXTRACT(YEAR FROM CURRENT_DATE)
        "#
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let target: i32 = sqlx::query_scalar(
        "SELECT monthly_revenue_target_cents FROM base_settings WHERE base_id = $1"
    ).bind(base_id).fetch_optional(&state.db_pool).await?.flatten().unwrap_or(30000000);

    let now = Utc::now();
    let days_passed = now.day() as i32;
    let days_total = chrono::NaiveDate::from_ymd_opt(now.year(), now.month(), 1)
        .and_then(|d| d.iter_days().last())
        .map(|d| d.day() as i32).unwrap_or(30);

    let expected_pace = (target as f32 * days_passed as f32 / days_total as f32) as i32;
    let completion_rate = actual as f32 / target as f32;
    let pace_status = if actual >= expected_pace { "ahead" } else if actual as f32 >= expected_pace as f32 * 0.9 { "on_track" } else { "behind" };
    let projection = if days_passed > 0 { (actual as f32 / days_passed as f32 * days_total as f32) as i32 } else { 0 };

    Ok(RevenueProgressMetric { target, actual, completion_rate, days_passed, days_total, expected_pace, pace_status: pace_status.to_string(), projection })
}

async fn get_profitability_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<ProfitabilityMetric> {
    let revenue = sqlx::query_as::<_, ProfitabilityRow>(
        r#"
        SELECT
            COALESCE(SUM(CASE WHEN type = 'b2c' THEN total_amount_cents ELSE 0 END), 0) as toc,
            COALESCE(SUM(CASE WHEN type = 'b2b' THEN total_amount_cents ELSE 0 END), 0) as tob,
            COALESCE(SUM(total_amount_cents), 0) as total
        FROM orders
        WHERE base_id = $1
          AND status IN ('paid', 'partial_paid')
          AND EXTRACT(MONTH FROM paid_date) = EXTRACT(MONTH FROM CURRENT_DATE)
        "#,
    ).bind(base_id).fetch_one(&state.db_pool).await?;

    let total_expense: i32 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_cents), 0) FROM expenses WHERE base_id = $1 AND EXTRACT(MONTH FROM expense_date) = EXTRACT(MONTH FROM CURRENT_DATE)"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let total_revenue = revenue.total as i32;
    let toc_revenue = revenue.toc as i32;
    let tob_revenue = revenue.tob as i32;
    let gross_profit = total_revenue - total_expense;
    let gross_margin = if total_revenue > 0 { gross_profit as f32 / total_revenue as f32 } else { 0.0 };
    let tob_ratio = if total_revenue > 0 { tob_revenue as f32 / total_revenue as f32 } else { 0.0 };
    let profit_status = if gross_margin >= 0.50 { "healthy" } else if gross_margin >= 0.30 { "warning" } else { "poor" };

    Ok(ProfitabilityMetric { total_revenue, toc_revenue, tob_revenue, total_expense, gross_profit, gross_margin, tob_ratio, tob_target: 0.50, profit_status: profit_status.to_string() })
}

async fn get_tob_status_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<ToBStatusMetric> {
    let tomorrow_events_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM orders WHERE base_id = $1 AND type = 'b2b' AND event_date = CURRENT_DATE + 1 AND status NOT IN ('cancelled', 'completed')"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let in_progress = sqlx::query_as::<_, ToBProgressRow>(
        "SELECT COUNT(*) as count, COALESCE(SUM(total_amount_cents), 0) as amount FROM orders WHERE base_id = $1 AND type = 'b2b' AND status IN ('pending', 'partial_paid')"
    ).bind(base_id).fetch_one(&state.db_pool).await?;

    let overdue_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM orders WHERE base_id = $1 AND type = 'b2b' AND status NOT IN ('completed', 'cancelled') AND event_date < CURRENT_DATE"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    Ok(ToBStatusMetric { tomorrow_events_count, in_progress_count: in_progress.count, in_progress_amount: in_progress.amount as i32, overdue_count })
}

async fn get_alerts_metric(cash_flow: &CashFlowMetric, profitability: &ProfitabilityMetric) -> AppResult<AlertsMetric> {
    let mut critical = Vec::new();
    let mut warning = Vec::new();

    if cash_flow.overdue_count > 0 {
        critical.push(Alert { alert_type: "overdue_payment".to_string(), severity: "critical".to_string(), count: Some(cash_flow.overdue_count), amount: Some(cash_flow.accounts_receivable), value: None, message: format!("应收款逾期7天以上：{}人", cash_flow.overdue_count) });
    }
    if cash_flow.runway_months < 1.0 {
        critical.push(Alert { alert_type: "low_cash".to_string(), severity: "critical".to_string(), count: None, amount: Some(cash_flow.available_funds), value: Some(cash_flow.runway_months), message: format!("现金仅够 {:.1} 个月", cash_flow.runway_months) });
    }
    if profitability.gross_margin < 0.30 {
        warning.push(Alert { alert_type: "low_profit_margin".to_string(), severity: "warning".to_string(), count: None, amount: None, value: Some(profitability.gross_margin), message: format!("利润率仅 {:.1}%", profitability.gross_margin * 100.0) });
    }

    Ok(AlertsMetric { critical, warning, info: vec![] })
}

async fn get_trends_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<TrendMetric> {
    let rows = sqlx::query_as::<_, TrendRow>(
        r#"
        SELECT
            TO_CHAR(curr_date, 'MM-DD') as day,
            COALESCE(SUM(o.total_amount_cents), 0) as revenue,
            COUNT(o.id) as count
        FROM generate_series(CURRENT_DATE - INTERVAL '6 days', CURRENT_DATE, '1 day') as curr_date
        LEFT JOIN orders o ON DATE(o.created_at) = DATE(curr_date) AND o.base_id = $1 AND o.status = 'paid'
        GROUP BY curr_date
        ORDER BY curr_date
        "#,
    ).bind(base_id).fetch_all(&state.db_pool).await?;

    let mut labels = Vec::new();
    let mut revenue = Vec::new();
    let mut students = Vec::new();
    for r in rows {
        labels.push(r.day); revenue.push(r.revenue as i32); students.push(r.count);
    }
    Ok(TrendMetric { labels, revenue, students })
}

async fn get_composition_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<Vec<CompositionMetric>> {
    let rows = sqlx::query_as::<_, CompositionRow>(
        "SELECT type::TEXT as type_, COUNT(*) as count FROM orders WHERE base_id = $1 AND status = 'paid' GROUP BY type"
    ).bind(base_id).fetch_all(&state.db_pool).await?;

    let colors = vec!["#3b82f6", "#10b981", "#f59e0b", "#8b5cf6"];
    let mut res: Vec<CompositionMetric> = rows.iter().enumerate().map(|(i, r)| {
        CompositionMetric {
            name: match r.type_.as_str() { "b2c" => "个人学员", "b2b" => "企业团建", "b2g" => "政府合作", _ => "其他" }.to_string(),
            value: r.count,
            color: colors[i % colors.len()].to_string(),
        }
    }).collect();

    if res.is_empty() {
        res.push(CompositionMetric { name: "暂无数据".to_string(), value: 1, color: "#e5e7eb".to_string() });
    }
    Ok(res)
}

async fn get_upcoming_events_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<Vec<EventMetric>> {
    let rows = sqlx::query_as::<_, EventRow>(
        r#"
        SELECT
            TO_CHAR(event_date, 'MM-DD') as date,
            contact_name as customer_name,
            type::TEXT as type_,
            COALESCE(expected_attendees, 0) as headcount
        FROM orders
        WHERE base_id = $1 AND event_date >= CURRENT_DATE AND type IN ('b2b', 'b2g')
        ORDER BY event_date ASC
        LIMIT 5
        "#,
    ).bind(base_id).fetch_all(&state.db_pool).await?;

    Ok(rows.into_iter().map(|r| EventMetric {
        date: r.date, customer_name: r.customer_name,
        type_name: if r.type_ == "b2b" { "企业".to_string() } else { "政府".to_string() },
        headcount: r.headcount,
    }).collect())
}

async fn get_todo_list_metric(state: &AppState, base_id: uuid::Uuid) -> AppResult<Vec<TodoMetric>> {
    let mut todos = Vec::new();

    let pending_approvals: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM expenses WHERE base_id = $1 AND status = 'pending'"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    if pending_approvals > 0 {
        todos.push(TodoMetric { id: "1".to_string(), title: format!("有 {} 笔报销待审批", pending_approvals), tag: "待办".to_string(), tag_color: "blue".to_string(), date: "今日".to_string() });
    }

    let overdue: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM orders WHERE base_id = $1 AND status = 'pending' AND due_date < CURRENT_DATE"
    ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    if overdue > 0 {
        todos.push(TodoMetric { id: "2".to_string(), title: format!("有 {} 笔款项已逾期", overdue), tag: "紧急".to_string(), tag_color: "red".to_string(), date: "今日".to_string() });
    }

    Ok(todos)
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route("/api/v1/base/dashboard/overview", get(get_dashboard_overview_handler))
}
