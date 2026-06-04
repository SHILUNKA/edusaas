use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── HQ 财务看板 ───────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct HqFinanceDashboardData {
    pub total_prepaid_pool: i64,
    pub month_cash_in: i64,
    pub month_revenue: i64,
    pub month_cost: i64,
    pub total_asset_value: i64,
    pub total_asset_count: i64,
    pub yesterday_cash_in: Option<i64>,
    pub yesterday_revenue: Option<i64>,

    pub trend_labels: Vec<String>,
    pub trend_cash_in: Vec<i64>,
    pub trend_revenue: Vec<i64>,
    pub trend_cost: Vec<i64>,

    pub income_composition: Vec<CompositionItem>,
    pub base_rankings: Vec<BaseRankingItem>,
}

#[derive(Debug, Serialize)]
pub struct CompositionItem {
    pub name: String,
    pub value: f64,
    pub color: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct BaseRankingItem {
    pub base_id: Uuid,
    pub base_name: String,
    pub total_income: Option<i64>,
    #[sqlx(skip)]
    pub profit_margin: f64,
}

// ── HQ 运营看板 ───────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct DashboardStats {
    pub total_bases: i64,
    pub today_revenue: i64,
    pub month_revenue: i64,
    pub revenue_growth_rate: f64,
    pub today_new_students: i64,
    pub student_growth_rate: f64,
    pub active_bases: i64,
    pub pending_audit_count: i64,
    pub revenue_trend: Vec<i64>,
    pub trend_dates: Vec<String>,
    pub student_trend: Vec<i64>,
    pub base_rankings: Vec<BaseRankingItem>,
    pub expense_composition: Vec<ExpenseComposition>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ExpenseComposition {
    pub category: String,
    pub category_name: String,
    pub total_amount: i64,
    pub percentage: f64,
    pub color: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AdvancedDashboardStats {
    pub trial_class_count: i64,
    pub new_leads_count: i64,
    pub new_members_count: i64,
    pub conversion_rate: f64,
    pub active_rate: f64,
    pub staff_pending_count: i64,
    pub staff_total_count: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PendingStaff {
    pub full_name: String,
    pub role_name: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

// ── 基地驾驶舱 ────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, FromRow)]
pub struct BaseDashboardStats {
    pub participant_count: i64,
    pub member_count: i64,
    pub today_class_count: i64,
}

#[derive(Debug, Serialize)]
pub struct BaseDashboardFullData {
    pub month_revenue: i64,
    pub revenue_growth: f64,
    pub month_headcount: i64,
    pub headcount_growth: f64,
    pub pending_payment_amount: i64,
    pub pending_alerts: i64,

    pub trend_labels: Vec<String>,
    pub trend_headcount: Vec<i64>,
    pub trend_revenue: Vec<i64>,

    pub customer_composition: Vec<CompositionItem>,
    pub upcoming_events: Vec<UpcomingEventItem>,
    pub todo_list: Vec<DashboardTodoItem>,
}

#[derive(Debug, Serialize)]
pub struct DashboardTodoItem {
    pub id: String,
    pub title: String,
    pub tag: String,
    pub tag_color: String,
    pub date: String,
}

#[derive(Debug, Serialize)]
pub struct UpcomingEventItem {
    pub date: String,
    pub customer_name: String,
    pub type_name: String,
    pub headcount: i32,
    pub status: String,
}
