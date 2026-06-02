/*
 * src/handlers/hq.rs
 * 职责: 租户级总览 (P7: 迁移至 AppError)
 */
use axum::{extract::{Path, State}, http::StatusCode, Json};
use uuid::Uuid;
use super::{AppError, AppResult, AppState};
use crate::models::{
    Claims, ParticipantDetail, DashboardStats, AdvancedDashboardStats, PendingStaff, BaseRankingItem,
    ContentPackage, CreateContentPackagePayload, UpdateLicenseTierPayload, GrantContentAccessPayload,
};

pub async fn get_all_hq_participants(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<ParticipantDetail>>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("hq.admin required".to_string()));
    }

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
) -> AppResult<Json<crate::models::TenantParticipantStats>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("hq.admin required".to_string()));
    }

    let stats = sqlx::query_as::<_, crate::models::TenantParticipantStats>(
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

pub async fn update_base_license_tier_handler(
    State(state): State<AppState>,
    claims: Claims,
    Path(base_id): Path<Uuid>,
    Json(payload): Json<UpdateLicenseTierPayload>,
) -> AppResult<StatusCode> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("hq.admin required".to_string()));
    }

    let valid_tiers = ["STANDARD", "PREMIUM", "ENTERPRISE"];
    if !valid_tiers.contains(&payload.license_tier.as_str()) {
        return Err(AppError::BadRequest(format!("invalid license_tier: {}", payload.license_tier)));
    }

    let rows = sqlx::query(
        r#"
        UPDATE bases
        SET license_tier = $1,
            auth_start_date = COALESCE($2, auth_start_date),
            auth_end_date = COALESCE($3, auth_end_date)
        WHERE id = $4 AND hq_id = $5
        "#,
    )
    .bind(&payload.license_tier)
    .bind(payload.auth_start_date)
    .bind(payload.auth_end_date)
    .bind(base_id)
    .bind(claims.hq_id)
    .execute(&state.db_pool)
    .await?;

    if rows.rows_affected() == 0 {
        return Err(AppError::NotFound("base not found".to_string()));
    }
    Ok(StatusCode::OK)
}

pub async fn list_content_packages_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<ContentPackage>>> {
    if !claims.roles.iter().any(|r| r.starts_with("role.hq.")) {
        return Err(AppError::Forbidden("hq role required".to_string()));
    }

    let packages = sqlx::query_as::<_, ContentPackage>(
        r#"
        SELECT id, hq_id, name, description, package_type, tier_required,
               file_url, cover_url, is_active, created_at
        FROM content_packages
        WHERE hq_id = $1
        ORDER BY tier_required, package_type, name
        "#,
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(packages))
}

pub async fn create_content_package_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<CreateContentPackagePayload>,
) -> AppResult<Json<ContentPackage>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin" || r == "role.hq.operation") {
        return Err(AppError::Forbidden("hq.admin or hq.operation required".to_string()));
    }

    let valid_tiers = ["STANDARD", "PREMIUM", "ENTERPRISE"];
    if !valid_tiers.contains(&payload.tier_required.as_str()) {
        return Err(AppError::BadRequest(format!("invalid tier_required: {}", payload.tier_required)));
    }

    let pkg = sqlx::query_as::<_, ContentPackage>(
        r#"
        INSERT INTO content_packages (hq_id, name, description, package_type, tier_required, file_url, cover_url)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING *
        "#,
    )
    .bind(claims.hq_id)
    .bind(&payload.name)
    .bind(&payload.description)
    .bind(&payload.package_type)
    .bind(&payload.tier_required)
    .bind(&payload.file_url)
    .bind(&payload.cover_url)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(pkg))
}

pub async fn grant_content_access_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<GrantContentAccessPayload>,
) -> AppResult<Json<serde_json::Value>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("hq.admin required".to_string()));
    }

    let hq_id = claims.hq_id;

    let base_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM bases WHERE id = $1 AND hq_id = $2)"
    )
    .bind(payload.base_id)
    .bind(hq_id)
    .fetch_one(&state.db_pool)
    .await
    .unwrap_or(false);

    let pkg_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM content_packages WHERE id = $1 AND hq_id = $2)"
    )
    .bind(payload.package_id)
    .bind(hq_id)
    .fetch_one(&state.db_pool)
    .await
    .unwrap_or(false);

    if !base_ok || !pkg_ok {
        return Err(AppError::Forbidden("base or package not found in this HQ".to_string()));
    }

    let user_id: Option<Uuid> = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM users WHERE email = $1"
    )
    .bind(&claims.sub)
    .fetch_optional(&state.db_pool)
    .await
    .unwrap_or(None);

    sqlx::query(
        r#"
        INSERT INTO base_content_access (base_id, package_id, granted_by)
        VALUES ($1, $2, $3)
        ON CONFLICT (base_id, package_id) DO NOTHING
        "#,
    )
    .bind(payload.base_id)
    .bind(payload.package_id)
    .bind(user_id)
    .execute(&state.db_pool)
    .await?;

    Ok(Json(serde_json::json!({ "message": "Access granted" })))
}

pub async fn get_base_content_packages_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<ContentPackage>>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    let packages = sqlx::query_as::<_, ContentPackage>(
        r#"
        SELECT cp.id, cp.hq_id, cp.name, cp.description, cp.package_type,
               cp.tier_required, cp.file_url, cp.cover_url, cp.is_active, cp.created_at
        FROM content_packages cp
        JOIN bases b ON b.hq_id = cp.hq_id
        WHERE b.id = $1
          AND cp.is_active = true
          AND (
              cp.tier_required = 'STANDARD'
              OR EXISTS (
                  SELECT 1 FROM base_content_access bca
                  WHERE bca.base_id = $1 AND bca.package_id = cp.id
              )
              OR b.license_tier = 'ENTERPRISE'
              OR (b.license_tier = 'PREMIUM' AND cp.tier_required IN ('STANDARD', 'PREMIUM'))
          )
        ORDER BY cp.package_type, cp.name
        "#,
    )
    .bind(base_id)
    .fetch_all(&state.db_pool)
    .await?;

    Ok(Json(packages))
}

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

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post, put};
    axum::Router::new()
        .route("/api/v1/hq/participants/stats", get(get_hq_participant_stats))
        .route("/api/v1/hq/participants", get(get_all_hq_participants))
        .route("/api/v1/hq/dashboard/stats", get(get_hq_dashboard_stats_handler))
        .route("/api/v1/hq/dashboard/analytics", get(get_hq_dashboard_analytics_handler))
        .route("/api/v1/hq/dashboard/pending-staff", get(get_hq_dashboard_pending_staff_handler))
        .route("/api/v1/hq/bases/:id/license", put(update_base_license_tier_handler))
        .route("/api/v1/hq/content-packages", get(list_content_packages_handler).post(create_content_package_handler))
        .route("/api/v1/hq/content-access", post(grant_content_access_handler))
        .route("/api/v1/base/content-packages", get(get_base_content_packages_handler))
}
