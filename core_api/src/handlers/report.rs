/*
 * src/handlers/report.rs — 数据报表 (P5: 迁移至 AppError)
 */
use axum::{extract::State, Json};
use super::{AppError, AppResult, AppState};
use crate::models::Claims;

// ── 局部响应结构体 ────────────────────────────────────────────────────────────

#[derive(serde::Serialize)]
pub struct TopProductItem {
    pub id: i32,
    pub name: String,
    pub category: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub sales: i64,
    pub amount: String,
}

#[derive(serde::Serialize)]
pub struct OrderTrendData {
    pub labels: Vec<String>,
    pub values: Vec<i64>,
}

#[derive(serde::Serialize)]
pub struct FunnelData {
    pub leads: i64,
    pub contracts: i64,
    pub first_orders: i64,
    pub contract_rate: i64,
    pub order_rate: i64,
}

// ── Handlers ──────────────────────────────────────────────────────────────────

pub async fn get_top_products_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<Vec<TopProductItem>>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("仅 HQ 管理员可查看报表".into()));
    }

    let rows = sqlx::query_as::<_, (Option<i64>, String, Option<String>, Option<String>, Option<i64>, Option<i64>)>(
        r#"
        SELECT
            ROW_NUMBER() OVER (ORDER BY SUM(oi.total_price_cents) DESC) as row_num,
            oi.name,
            CASE
                WHEN oi.name LIKE '%课%' THEN '课程'
                WHEN oi.name LIKE '%教具%' OR oi.name LIKE '%机器%' THEN '教具'
                ELSE '物料'
            END as category,
            CASE WHEN oi.name LIKE '%课%' THEN 'course' ELSE 'material' END as type_,
            COUNT(*) as sales_count,
            SUM(oi.total_price_cents) as total_amount
        FROM order_items oi
        JOIN orders o ON oi.order_id = o.id
        WHERE o.hq_id = $1
          AND o.status IN ('paid', 'completed')
          AND o.created_at >= NOW() - INTERVAL '90 days'
        GROUP BY oi.name
        ORDER BY total_amount DESC
        LIMIT 5
        "#,
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await
    .unwrap_or_default();

    let result = rows.into_iter().map(|(row_num, name, category, type_, sales, amount)| {
        TopProductItem {
            id: row_num.unwrap_or(0) as i32,
            name,
            category: category.unwrap_or_else(|| "其他".into()),
            type_: type_.unwrap_or_else(|| "material".into()),
            sales: sales.unwrap_or(0),
            amount: format!("{:.0}", amount.unwrap_or(0) as f64 / 100.0),
        }
    }).collect();

    Ok(Json(result))
}

pub async fn get_order_trend_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<OrderTrendData>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("仅 HQ 管理员可查看报表".into()));
    }

    let trends = sqlx::query_as::<_, (Option<String>, Option<i64>)>(
        r#"
        SELECT
            TO_CHAR(d, 'MM月') as month_label,
            COALESCE(SUM(o.total_amount_cents), 0) as monthly_total
        FROM generate_series(
            date_trunc('month', CURRENT_DATE) - INTERVAL '5 months',
            date_trunc('month', CURRENT_DATE),
            '1 month'
        ) as d
        LEFT JOIN orders o ON
            date_trunc('month', o.created_at) = d
            AND o.hq_id = $1
            AND o.status IN ('paid', 'completed')
        GROUP BY d
        ORDER BY d
        "#,
    )
    .bind(claims.hq_id)
    .fetch_all(&state.db_pool)
    .await
    .unwrap_or_default();

    Ok(Json(OrderTrendData {
        labels: trends.iter().map(|(l, _)| l.clone().unwrap_or_else(|| "--".into())).collect(),
        values: trends.iter().map(|(_, v)| v.unwrap_or(0) / 10000).collect(),
    }))
}

pub async fn get_funnel_data_handler(
    State(state): State<AppState>,
    claims: Claims,
) -> AppResult<Json<FunnelData>> {
    if !claims.roles.iter().any(|r| r == "role.hq.admin") {
        return Err(AppError::Forbidden("仅 HQ 管理员可查看报表".into()));
    }

    let hq_id = claims.hq_id;

    let leads = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM bases WHERE hq_id = $1")
        .bind(hq_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let contracts = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM bases WHERE hq_id = $1 AND auth_start_date IS NOT NULL",
    )
    .bind(hq_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    let first_orders = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(DISTINCT base_id) FROM supply_orders WHERE status IN ('paid', 'shipped', 'completed')",
    )
    .bind(hq_id).fetch_one(&state.db_pool).await.unwrap_or(0);

    Ok(Json(FunnelData {
        leads,
        contracts,
        first_orders,
        contract_rate: if leads > 0 { contracts * 100 / leads } else { 0 },
        order_rate: if contracts > 0 { first_orders * 100 / contracts } else { 0 },
    }))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route("/api/v1/hq/reports/top-products", get(get_top_products_handler))
        .route("/api/v1/hq/reports/order-trend", get(get_order_trend_handler))
        .route("/api/v1/hq/reports/funnel", get(get_funnel_data_handler))
}
