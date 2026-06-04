/*
 * src/handlers/hq/dashboard.rs
 * 职责: 总部仪表盘 — 整体统计、分析指标、待审批员工
 */
use axum::{extract::State, Json};
use crate::handlers::{AppError, AppResult, AppState};
use crate::models::{
    Claims, DashboardStats, AdvancedDashboardStats, PendingStaff, BaseRankingItem,
};

// ── 本地查询辅助结构 ─────────────────────────────────────────────────────────

#[derive(sqlx::FromRow)]
struct HqDashboardStatsRow {
    total_bases: Option<i64>,
    active_bases: Option<i64>,
    total_students: Option<i64>,
    today_revenue: Option<i64>,
    month_revenue: Option<i64>,
    yesterday_revenue: Option<i64>,
    today_new_students: Option<i64>,
    yesterday_new_students: Option<i64>,
    pending_audit_count: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct TrendRevenueRow {
    date: chrono::NaiveDate,
    revenue: i64,
}

#[derive(sqlx::FromRow)]
struct TrendStudentRow {
    date: chrono::NaiveDate,
    count: i64,
}

#[derive(sqlx::FromRow)]
struct ExpenseRow {
    category: String,
    total_amount: i64,
}

#[derive(sqlx::FromRow)]
struct HqAnalyticsRow {
    trial_count: Option<i64>,
    leads_count: Option<i64>,
    members_count: Option<i64>,
    pending_count: Option<i64>,
    total_staff: Option<i64>,
    active_members: Option<i64>,
    total_students: Option<i64>,
}

// ── Handlers ─────────────────────────────────────────────────────────────────

pub async fn get_hq_dashboard_stats_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<DashboardStats>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.finance") {
        return Err(AppError::Forbidden("hq.admin or hq.finance required".to_string()));
    }

    let hq_id = claims.hq_id;

    let stats_row = sqlx::query_as::<_, HqDashboardStatsRow>(
        r#"
        SELECT
            (SELECT COUNT(*) FROM bases WHERE hq_id = $1) as total_bases,
            (SELECT COUNT(*) FROM bases WHERE hq_id = $1 AND status = 'active') as active_bases,
            (SELECT COUNT(*) FROM participants WHERE hq_id = $1) as total_students,
            (SELECT COALESCE(SUM(total_amount_cents), 0) FROM orders WHERE hq_id = $1 AND status IN ('paid', 'completed') AND created_at >= CURRENT_DATE) as today_revenue,
            (SELECT COALESCE(SUM(total_amount_cents), 0) FROM orders WHERE hq_id = $1 AND status IN ('paid', 'completed') AND created_at >= date_trunc('month', CURRENT_DATE)) as month_revenue,
            (SELECT COALESCE(SUM(total_amount_cents), 0) FROM orders WHERE hq_id = $1 AND status IN ('paid', 'completed') AND created_at >= CURRENT_DATE - INTERVAL '1 day' AND created_at < CURRENT_DATE) as yesterday_revenue,
            (SELECT COUNT(*) FROM participants WHERE hq_id = $1 AND created_at >= CURRENT_DATE) as today_new_students,
            (SELECT COUNT(*) FROM participants WHERE hq_id = $1 AND created_at >= CURRENT_DATE - INTERVAL '1 day' AND created_at < CURRENT_DATE) as yesterday_new_students,
            (SELECT COUNT(*) FROM finance_payment_records WHERE hq_id = $1 AND status = 'PENDING') as pending_audit_count
        "#,
    )
    .bind(hq_id)
    .fetch_one(&state.db_pool)
    .await?;

    let revenue_growth = if stats_row.yesterday_revenue.unwrap_or(0) > 0 {
        ((stats_row.today_revenue.unwrap_or(0) - stats_row.yesterday_revenue.unwrap_or(0)) as f64
            / stats_row.yesterday_revenue.unwrap_or(0) as f64) * 100.0
    } else {
        0.0
    };

    let student_growth = if stats_row.yesterday_new_students.unwrap_or(0) > 0 {
        ((stats_row.today_new_students.unwrap_or(0) - stats_row.yesterday_new_students.unwrap_or(0)) as f64
            / stats_row.yesterday_new_students.unwrap_or(0) as f64) * 100.0
    } else {
        0.0
    };

    let revenue_trend_rows = sqlx::query_as::<_, TrendRevenueRow>(
        r#"
        SELECT
            d.day::date as date,
            COALESCE(SUM(o.total_amount_cents), 0) as revenue
        FROM (
            SELECT generate_series(CURRENT_DATE - INTERVAL '6 days', CURRENT_DATE, '1 day')::date as day
        ) d
        LEFT JOIN orders o ON date(o.created_at) = d.day AND o.hq_id = $1 AND o.status IN ('paid', 'completed')
        GROUP BY d.day
        ORDER BY d.day ASC
        "#,
    )
    .bind(hq_id)
    .fetch_all(&state.db_pool)
    .await
    .unwrap_or_default();

    let student_trend_rows = sqlx::query_as::<_, TrendStudentRow>(
        r#"
        SELECT
            d.day::date as date,
            COUNT(p.id) as count
        FROM (
            SELECT generate_series(CURRENT_DATE - INTERVAL '6 days', CURRENT_DATE, '1 day')::date as day
        ) d
        LEFT JOIN participants p ON date(p.created_at) = d.day AND p.hq_id = $1
        GROUP BY d.day
        ORDER BY d.day ASC
        "#,
    )
    .bind(hq_id)
    .fetch_all(&state.db_pool)
    .await
    .unwrap_or_default();

    let rankings = sqlx::query_as::<_, BaseRankingItem>(
        r#"
        SELECT
            b.id as base_id,
            b.name as base_name,
            SUM(o.total_amount_cents) as total_income
        FROM bases b
        LEFT JOIN orders o ON b.id = o.base_id AND o.status IN ('paid', 'completed')
        WHERE b.hq_id = $1
        GROUP BY b.id, b.name
        ORDER BY total_income DESC NULLS LAST
        LIMIT 5
        "#
    )
    .bind(hq_id)
    .fetch_all(&state.db_pool)
    .await
    .unwrap_or_default();

    let expense_rows = sqlx::query_as::<_, ExpenseRow>(
        r#"
        SELECT
            category,
            SUM(amount_cents) as total_amount
        FROM expenses
        WHERE hq_id = $1
            AND status = 'approved'
            AND created_at >= date_trunc('month', CURRENT_DATE)
        GROUP BY category
        ORDER BY 2 DESC
        "#,
    )
    .bind(hq_id)
    .fetch_all(&state.db_pool)
    .await
    .unwrap_or_default();

    let total_expenses: i64 = expense_rows.iter().map(|r| r.total_amount).sum();

    let expense_composition: Vec<crate::models::ExpenseComposition> = if total_expenses > 0 {
        expense_rows.iter().map(|row| {
            let percentage = (row.total_amount as f64 / total_expenses as f64) * 100.0;
            let (category_name, color) = match row.category.as_str() {
                "salary" => ("人员薪资", "bg-blue-500"),
                "rent" => ("房租物业", "bg-indigo-500"),
                "utility" => ("水电杂费", "bg-cyan-500"),
                "supplies" => ("采购物料", "bg-orange-500"),
                "marketing" => ("营销推广", "bg-green-500"),
                "other" => ("其他支出", "bg-gray-500"),
                _ => ("未分类", "bg-gray-400"),
            };
            crate::models::ExpenseComposition {
                category: row.category.clone(),
                category_name: category_name.to_string(),
                total_amount: row.total_amount,
                percentage: (percentage * 10.0).round() / 10.0,
                color: color.to_string(),
            }
        }).collect()
    } else {
        vec![]
    };

    Ok(Json(DashboardStats {
        total_bases: stats_row.total_bases.unwrap_or(0),
        today_revenue: stats_row.today_revenue.unwrap_or(0),
        month_revenue: stats_row.month_revenue.unwrap_or(0),
        revenue_growth_rate: revenue_growth,
        today_new_students: stats_row.today_new_students.unwrap_or(0),
        student_growth_rate: student_growth,
        active_bases: stats_row.active_bases.unwrap_or(0),
        pending_audit_count: stats_row.pending_audit_count.unwrap_or(0),
        revenue_trend: revenue_trend_rows.iter().map(|r| r.revenue).collect(),
        trend_dates: revenue_trend_rows.iter().map(|r| r.date.format("%m-%d").to_string()).collect(),
        student_trend: student_trend_rows.iter().map(|r| r.count).collect(),
        base_rankings: rankings,
        expense_composition,
    }))
}

pub async fn get_hq_dashboard_analytics_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<AdvancedDashboardStats>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.finance" || r == "role.hq.operation") {
        return Err(AppError::Forbidden("hq.admin, hq.finance or hq.operation required".to_string()));
    }

    let hq_id = claims.hq_id;

    let stats = sqlx::query_as::<_, HqAnalyticsRow>(
        r#"
        SELECT
            (SELECT COUNT(*) FROM trial_classes tc JOIN bases b ON tc.base_id = b.id WHERE b.hq_id = $1 AND tc.created_at >= date_trunc('week', CURRENT_DATE)) as trial_count,
            (SELECT COUNT(*) FROM leads WHERE hq_id = $1 AND created_at >= date_trunc('week', CURRENT_DATE)) as leads_count,
            (SELECT COUNT(*) FROM customer_memberships WHERE hq_id = $1 AND created_at >= date_trunc('week', CURRENT_DATE)) as members_count,
            (SELECT COUNT(*) FROM users WHERE hq_id = $1 AND staff_status = 'pending') as pending_count,
            (SELECT COUNT(*) FROM users WHERE hq_id = $1) as total_staff,
            (SELECT COUNT(DISTINCT participant_id) FROM customer_memberships WHERE hq_id = $1 AND is_active = true AND participant_id IS NOT NULL) as active_members,
            (SELECT COUNT(*) FROM participants WHERE hq_id = $1) as total_students
        "#,
    )
    .bind(hq_id)
    .fetch_one(&state.db_pool)
    .await?;

    let conversion_rate = if stats.leads_count.unwrap_or(0) > 0 {
        (stats.members_count.unwrap_or(0) as f64 / stats.leads_count.unwrap_or(0) as f64) * 100.0
    } else {
        0.0
    };

    let active_rate = if stats.total_students.unwrap_or(0) > 0 {
        (stats.active_members.unwrap_or(0) as f64 / stats.total_students.unwrap_or(0) as f64) * 100.0
    } else {
        0.0
    };

    Ok(Json(AdvancedDashboardStats {
        trial_class_count: stats.trial_count.unwrap_or(0),
        new_leads_count: stats.leads_count.unwrap_or(0),
        new_members_count: stats.members_count.unwrap_or(0),
        conversion_rate,
        active_rate,
        staff_pending_count: stats.pending_count.unwrap_or(0),
        staff_total_count: stats.total_staff.unwrap_or(0),
    }))
}

pub async fn get_hq_dashboard_pending_staff_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<PendingStaff>>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.hr") {
        return Err(AppError::Forbidden("hq.admin or hq.hr required".to_string()));
    }

    let staff = sqlx::query_as::<_, PendingStaff>(
        r#"
        SELECT
            u.full_name,
            COALESCE(r.name_key, '员工') as role_name,
            u.created_at
        FROM users u
        LEFT JOIN user_roles ur ON u.id = ur.user_id
        LEFT JOIN roles r ON ur.role_id = r.id
        WHERE u.hq_id = $1 AND u.staff_status = 'pending'
        ORDER BY u.created_at DESC
        LIMIT 10
        "#
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(staff))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route("/api/v1/hq/dashboard/stats", get(get_hq_dashboard_stats_handler))
        .route("/api/v1/hq/dashboard/analytics", get(get_hq_dashboard_analytics_handler))
        .route("/api/v1/hq/dashboard/pending-staff", get(get_hq_dashboard_pending_staff_handler))
}
