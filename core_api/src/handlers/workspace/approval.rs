/*
 * src/handlers/workspace/approval.rs
 * 职责: 基地审批流 — 审批列表与操作（折扣/退费/报销/请假）
 */
use axum::{extract::{Query, State}, Json};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::handlers::{AppError, AppResult, AppState};
use crate::models::Claims;

// ── 请求/响应类型 ─────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ApprovalListQuery {
    #[serde(rename = "type")]
    pub type_: String,
}

#[derive(Debug, Serialize)]
pub struct ApprovalItem {
    pub id: Uuid,
    pub type_: String,
    pub title: String,
    pub subtitle: String,
    pub amount_cents: Option<i64>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub requester_name: Option<String>,
    pub proof_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ApprovalActionPayload {
    pub id: Uuid,
    #[serde(rename = "type")]
    pub type_: String,
    pub action: String,
    pub reason: Option<String>,
}

// ── 本地查询辅助结构 ─────────────────────────────────────────────────────────

#[derive(sqlx::FromRow)]
struct DiscountRow {
    id: Uuid,
    order_no: String,
    discount_amount_cents: i32,
    created_at: Option<DateTime<Utc>>,
    customer_name: Option<String>,
}

#[derive(sqlx::FromRow)]
struct RefundRow {
    id: Uuid,
    amount_cents: i32,
    reason: String,
    created_at: Option<DateTime<Utc>>,
    requester_email: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ExpenseRow {
    id: Uuid,
    amount_cents: i32,
    description: Option<String>,
    created_at: Option<DateTime<Utc>>,
    proof_image_url: Option<String>,
    requester_email: Option<String>,
}

#[derive(sqlx::FromRow)]
struct LeaveRow {
    id: Uuid,
    type_: String,
    reason: Option<String>,
    start_time: Option<DateTime<Utc>>,
    end_time: Option<DateTime<Utc>>,
    created_at: Option<DateTime<Utc>>,
    requester_email: Option<String>,
}

// ── Handlers ─────────────────────────────────────────────────────────────────

pub async fn get_approval_list_handler(
    State(state): State<AppState>,
    claims: Claims,
    Query(query): Query<ApprovalListQuery>,
) -> AppResult<Json<Vec<ApprovalItem>>> {
    let base_id = claims.base_id.ok_or_else(|| AppError::Forbidden("base_id required".to_string()))?;
    let mut items = Vec::new();

    match query.type_.as_str() {
        "discount" => {
            let rows = sqlx::query_as::<_, DiscountRow>(
                r#"
                SELECT o.id, o.order_no, o.discount_amount_cents, o.created_at, c.name as customer_name
                FROM orders o
                LEFT JOIN customers c ON o.customer_id = c.id
                WHERE o.base_id = $1 AND o.approval_status = 'pending' AND o.discount_amount_cents > 0
                ORDER BY o.created_at DESC
                "#,
            )
            .bind(base_id).fetch_all(&state.db_pool).await?;

            for r in rows {
                items.push(ApprovalItem {
                    id: r.id, type_: "discount".to_string(),
                    title: format!("折扣申请: {}", r.customer_name.unwrap_or("未知客户".to_string())),
                    subtitle: format!("订单号: {}", r.order_no),
                    amount_cents: Some(r.discount_amount_cents as i64),
                    status: "pending".to_string(),
                    created_at: r.created_at.unwrap_or_else(Utc::now),
                    requester_name: None, proof_url: None,
                });
            }
        },
        "refund" => {
            let rows = sqlx::query_as::<_, RefundRow>(
                r#"
                SELECT rr.id, rr.amount_cents, rr.reason, rr.created_at, u.email as requester_email
                FROM refund_requests rr
                LEFT JOIN users u ON rr.created_by = u.id
                WHERE rr.base_id = $1 AND rr.status = 'pending'
                ORDER BY rr.created_at DESC
                "#,
            )
            .bind(base_id).fetch_all(&state.db_pool).await?;

            for r in rows {
                items.push(ApprovalItem {
                    id: r.id, type_: "refund".to_string(),
                    title: "退费申请".to_string(), subtitle: r.reason,
                    amount_cents: Some(r.amount_cents as i64),
                    status: "pending".to_string(),
                    created_at: r.created_at.unwrap_or_else(Utc::now),
                    requester_name: r.requester_email, proof_url: None,
                });
            }
        },
        "expense" => {
            let rows = sqlx::query_as::<_, ExpenseRow>(
                r#"
                SELECT e.id, e.amount_cents, e.description, e.created_at, e.proof_image_url, u.email as requester_email
                FROM expenses e
                LEFT JOIN users u ON e.created_by = u.id
                WHERE e.base_id = $1 AND e.status = 'pending'
                ORDER BY e.created_at DESC
                "#,
            )
            .bind(base_id).fetch_all(&state.db_pool).await?;

            for r in rows {
                items.push(ApprovalItem {
                    id: r.id, type_: "expense".to_string(),
                    title: "报销/支出申请".to_string(),
                    subtitle: r.description.unwrap_or_default(),
                    amount_cents: Some(r.amount_cents as i64),
                    status: "pending".to_string(),
                    created_at: r.created_at.unwrap_or_else(Utc::now),
                    requester_name: r.requester_email, proof_url: r.proof_image_url,
                });
            }
        },
        "leave" => {
            let rows = sqlx::query_as::<_, LeaveRow>(
                r#"
                SELECT lr.id, lr.type as type_, lr.reason, lr.start_time, lr.end_time, lr.created_at, u.email as requester_email
                FROM leave_requests lr
                LEFT JOIN users u ON lr.user_id = u.id
                WHERE lr.base_id = $1 AND lr.status = 'pending'
                ORDER BY lr.created_at DESC
                "#,
            )
            .bind(base_id).fetch_all(&state.db_pool).await?;

            for r in rows {
                let leave_type = match r.type_.as_str() {
                    "sick" => "病假", "casual" => "事假", "annual" => "年假", _ => "其他"
                };
                items.push(ApprovalItem {
                    id: r.id, type_: "leave".to_string(),
                    title: format!("请假申请: {}", r.requester_email.clone().unwrap_or("未知".to_string())),
                    subtitle: format!("{} - {}", leave_type, r.reason.unwrap_or_default()),
                    amount_cents: None,
                    status: "pending".to_string(),
                    created_at: r.created_at.unwrap_or_else(Utc::now),
                    requester_name: r.requester_email, proof_url: None,
                });
            }
        },
        _ => return Err(AppError::BadRequest("invalid approval type".to_string())),
    }

    Ok(Json(items))
}

pub async fn handle_approval_action_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<ApprovalActionPayload>,
) -> AppResult<Json<serde_json::Value>> {
    let user_id = Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)?;

    let new_status = match payload.action.as_str() {
        "approve" => "approved",
        "reject" => "rejected",
        _ => return Err(AppError::BadRequest("invalid action".to_string())),
    };

    match payload.type_.as_str() {
        "discount" => {
            sqlx::query("UPDATE orders SET approval_status = $1, approved_by = $2, approved_at = NOW() WHERE id = $3")
                .bind(new_status).bind(user_id).bind(payload.id)
                .execute(&state.db_pool).await?;
        },
        "refund" => {
            sqlx::query("UPDATE refund_requests SET status = $1, approved_by = $2, approved_at = NOW(), rejection_reason = $3 WHERE id = $4")
                .bind(new_status).bind(user_id).bind(&payload.reason).bind(payload.id)
                .execute(&state.db_pool).await?;
        },
        "expense" => {
            sqlx::query("UPDATE expenses SET status = $1, approved_by = $2, approved_at = NOW(), rejection_reason = $3 WHERE id = $4")
                .bind(new_status).bind(user_id).bind(&payload.reason).bind(payload.id)
                .execute(&state.db_pool).await?;
        },
        "leave" => {
            sqlx::query("UPDATE leave_requests SET status = $1, approved_by = $2, approved_at = NOW(), rejection_reason = $3 WHERE id = $4")
                .bind(new_status).bind(user_id).bind(&payload.reason).bind(payload.id)
                .execute(&state.db_pool).await?;
        },
        _ => return Err(AppError::BadRequest("invalid approval type".to_string())),
    }

    Ok(Json(serde_json::json!({ "success": true })))
}
