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
use axum::http::StatusCode;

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

/// 校验某 participant 确属当前 C 端家长（claims.sub = customer_id）且同一 HQ。
/// 所有按 participant_id 取数/写入的 C 端接口入口都必须先调用本助手，堵住 IDOR：
/// 此前课表/荣誉/积分/报告仅按 hq_id 过滤，同体系内枚举 participant_id 即可
/// 读取他人孩子隐私。不存在 / 非本人 / 跨 HQ 统一返回 Forbidden，避免枚举区分。
pub async fn verify_participant_ownership(
    pool: &PgPool,
    claims: &crate::models::Claims,
    participant_id: Uuid,
) -> AppResult<()> {
    let customer_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("invalid customer id".to_string()))?;

    let owned = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM participants WHERE id = $1 AND customer_id = $2 AND hq_id = $3)",
    )
    .bind(participant_id)
    .bind(customer_id)
    .bind(claims.hq_id)
    .fetch_one(pool)
    .await?;

    if owned {
        Ok(())
    } else {
        tracing::warn!(
            "IDOR blocked: customer {} tried to access participant {}",
            claims.sub, participant_id
        );
        Err(AppError::Forbidden("无权访问该学员信息".to_string()))
    }
}

/// 校验某 teacher 在当前操作者的租户作用域内：必须同一 hq_id；若操作者隶属
/// 某基地（claims.base_id 存在），则该 teacher 也必须属于同一基地。HQ 管理员
/// （base_id 为 None）可管理本 HQ 下任意基地的教师。
/// 所有按 Path teacher_id 增删改教师配置（技能/排班）的接口入口都必须先调用，
/// 堵住跨基地/跨 HQ 越权写。不在作用域/不存在统一返回 Forbidden。
pub async fn verify_teacher_in_scope(
    pool: &PgPool,
    claims: &crate::models::Claims,
    teacher_id: Uuid,
) -> AppResult<()> {
    let in_scope = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM teachers \
         WHERE user_id = $1 AND hq_id = $2 AND ($3::uuid IS NULL OR base_id = $3))",
    )
    .bind(teacher_id)
    .bind(claims.hq_id)
    .bind(claims.base_id)
    .fetch_one(pool)
    .await?;

    if in_scope {
        Ok(())
    } else {
        tracing::warn!(
            "cross-tenant teacher write blocked: actor {} hq={} base={:?} teacher={}",
            claims.sub, claims.hq_id, claims.base_id, teacher_id
        );
        Err(AppError::Forbidden("无权操作该教师".to_string()))
    }
}

pub async fn toggle_status_common(
    pool: &PgPool,
    table_name: &str,
    id: Uuid,
    hq_id: Uuid,
    is_active: bool,
) -> AppResult<StatusCode> {
    let query = format!(
        "UPDATE {} SET is_active = $1 WHERE id = $2 AND hq_id = $3",
        table_name
    );

    let result = sqlx::query(&query)
        .bind(is_active)
        .bind(id)
        .bind(hq_id)
        .execute(pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("{} 不存在或无权限", table_name)));
    }

    Ok(StatusCode::OK)
}
