/*
 * src/handlers/workspace/report.rs
 * 职责: 基地报表统计 — 营收/销售/转化漏斗/课程维度
 */
use axum::{extract::{Query, State}, Json};
use serde::{Deserialize, Serialize};
use crate::handlers::{AppError, AppResult, AppState};
use crate::models::Claims;

// ── 请求/响应类型 ─────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    pub dimension: String,
    pub range: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ChartData {
    pub labels: Vec<String>,
    pub datasets: Vec<ChartDataset>,
    pub summary: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct ChartDataset {
    pub label: String,
    pub data: Vec<f64>,
}

// ── 本地查询辅助结构 ─────────────────────────────────────────────────────────

#[derive(sqlx::FromRow)]
struct RevenueRow {
    month: Option<String>,
    total: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct SalesRow {
    name: Option<String>,
    total: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct CourseRow {
    name: String,
    count: Option<i64>,
}

// ── Handler ───────────────────────────────────────────────────────────────────

pub async fn get_report_stats_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(query): Query<ReportQuery>,
) -> AppResult<Json<ChartData>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;

    match query.dimension.as_str() {
        "revenue" => {
            let rows = sqlx::query_as::<_, RevenueRow>(
                r#"
                SELECT to_char(date_trunc('month', created_at), 'YYYY-MM') as month,
                       SUM(total_amount_cents) as total
                FROM orders
                WHERE base_id = $1 AND status = 'paid'
                      AND created_at >= date_trunc('month', CURRENT_DATE - INTERVAL '5 months')
                GROUP BY 1
                ORDER BY 1
                "#,
            )
            .bind(base_id).fetch_all(&state.db_pool).await?;

            let (labels, data): (Vec<_>, Vec<_>) = rows.iter()
                .map(|r| (r.month.clone().unwrap_or_default(), r.total.unwrap_or(0) as f64 / 100.0))
                .unzip();

            Ok(Json(ChartData {
                labels,
                datasets: vec![ChartDataset { label: "实收金额".to_string(), data }],
                summary: Some(serde_json::json!({ "trend": "up", "msg": "营收稳步增长" })),
            }))
        },
        "sales" => {
            let rows = sqlx::query_as::<_, SalesRow>(
                r#"
                SELECT u.full_name as name, SUM(o.total_amount_cents) as total
                FROM orders o
                JOIN customers c ON o.customer_id = c.id
                JOIN users u ON c.created_by = u.id
                WHERE o.base_id = $1 AND o.status = 'paid'
                GROUP BY u.full_name
                ORDER BY total DESC
                LIMIT 5
                "#,
            )
            .bind(base_id).fetch_all(&state.db_pool).await?;

            let (labels, data): (Vec<_>, Vec<_>) = rows.iter()
                .map(|r| (r.name.clone().unwrap_or("Unknown".to_string()), r.total.unwrap_or(0) as f64 / 100.0))
                .unzip();

            let top_sales = labels.first().cloned().unwrap_or("无".to_string());
            Ok(Json(ChartData {
                labels,
                datasets: vec![ChartDataset { label: "成交金额".to_string(), data }],
                summary: Some(serde_json::json!({
                    "top_sales": top_sales,
                    "msg": format!("{} 本月表现最佳", top_sales)
                })),
            }))
        },
        "funnel" => {
            let lead_count: i64 = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM customers WHERE base_id = $1 AND created_at >= date_trunc('month', CURRENT_DATE)"
            ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

            let trial_count: i64 = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM trial_classes WHERE base_id = $1 AND created_at >= date_trunc('month', CURRENT_DATE)"
            ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

            let deal_count: i64 = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM orders WHERE base_id = $1 AND status = 'paid' AND created_at >= date_trunc('month', CURRENT_DATE)"
            ).bind(base_id).fetch_one(&state.db_pool).await.unwrap_or(0);

            Ok(Json(ChartData {
                labels: vec!["新增线索".to_string(), "试听排课".to_string(), "成交报名".to_string()],
                datasets: vec![ChartDataset {
                    label: "本月转化".to_string(),
                    data: vec![lead_count as f64, trial_count as f64, deal_count as f64],
                }],
                summary: Some(serde_json::json!({
                    "conversion_rate": if lead_count > 0 {
                        format!("{:.1}%", (deal_count as f64 / lead_count as f64) * 100.0)
                    } else {
                        "0%".to_string()
                    }
                })),
            }))
        },
        "course" => {
            let rows = sqlx::query_as::<_, CourseRow>(
                r#"
                SELECT oi.name, COUNT(DISTINCT o.id) as count
                FROM order_items oi
                JOIN orders o ON oi.order_id = o.id
                WHERE o.base_id = $1 AND o.status = 'paid'
                GROUP BY oi.name
                ORDER BY count DESC
                LIMIT 5
                "#,
            )
            .bind(base_id).fetch_all(&state.db_pool).await?;

            let (labels, data): (Vec<_>, Vec<_>) = rows.iter()
                .map(|r| (r.name.clone(), r.count.unwrap_or(0) as f64))
                .unzip();

            Ok(Json(ChartData {
                labels,
                datasets: vec![ChartDataset { label: "报名人数".to_string(), data }],
                summary: None,
            }))
        },
        _ => Err(AppError::BadRequest("invalid dimension".to_string())),
    }
}
