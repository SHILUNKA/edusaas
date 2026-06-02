/*
 * src/handlers/mod.rs (P5 - 错误处理标准化)
 *
 * 职责:
 * 1. 定义所有 handler 共享的 AppState。
 * 2. 声明所有子模块（pub mod），让 main.rs 可通过 handlers::X::routes() 组装路由。
 * 3. 重导出 AppError / AppResult，让各 handler 直接 use super::{AppError, AppResult}。
 * 4. 提供跨模块共享的辅助函数（toggle_status_common）。
 */

use sqlx::PgPool;
use uuid::Uuid;
use reqwest::StatusCode;

// --- 统一错误类型（P5）---
pub use crate::error::{AppError, AppResult};

// --- 共享的 AppState ---
#[derive(Clone)]
pub struct AppState {
    pub db_pool: PgPool,
    pub ai_api_url: String,
    pub http_client: reqwest::Client,
    pub jwt_secret: String,
}

// --- 子模块声明 ---

pub mod health;
pub mod auth;
pub mod base;
pub mod customer;
pub mod customer_schedule;
pub mod customer_honor;
pub mod customer_auth;
pub mod participant;
pub mod honor;
pub mod material;
pub mod asset;
pub mod membership;
pub mod course;
pub mod dashboard;
pub mod hq;
pub mod room;
pub mod teacher;
pub mod class;
pub mod enrollment;
pub mod stock;
pub mod user;
pub mod procurement;
pub mod schedule_ai;
pub mod finance;
pub mod supply;
pub mod upload;
pub mod qrcode;
pub mod staff;
pub mod report;
pub mod lead;
pub mod trial_class;
pub mod workspace;
pub mod equipment;

// --- 共享辅助函数（供子模块通过 super:: 调用）---
pub async fn toggle_status_common(
    pool: &PgPool,
    table_name: &str,
    id: Uuid,
    hq_id: Uuid,
    is_active: bool,
) -> Result<StatusCode, StatusCode> {
    let query = format!(
        "UPDATE {} SET is_active = $1 WHERE id = $2 AND hq_id = $3",
        table_name
    );

    let result = sqlx::query(&query)
        .bind(is_active)
        .bind(id)
        .bind(hq_id)
        .execute(pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to toggle status for {}: {}", table_name, e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }

    Ok(StatusCode::OK)
}
