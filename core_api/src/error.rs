/*
 * src/error.rs — 统一应用错误类型
 *
 * AppError 实现 IntoResponse，所有 handler 返回 AppResult<T>。
 * sqlx::Error 通过 From impl 自动转换，handler 内可直接用 `?`。
 */
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug)]
pub enum AppError {
    /// 数据库执行失败（自动记录 error 日志）
    Db(sqlx::Error),
    /// 资源不存在
    NotFound(String),
    /// 无访问权限
    Forbidden(String),
    /// 客户端请求参数错误
    BadRequest(String),
    /// 资源冲突（如唯一约束违反）
    Conflict(String),
    /// 认证失败
    Unauthorized,
    /// 其他内部错误（自动记录 error 日志）
    Internal(String),
}

/// 所有 handler 的结果类型别名
pub type AppResult<T> = Result<T, AppError>;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            AppError::Db(ref e) => {
                tracing::error!("db error: {:?}", e);
                (StatusCode::INTERNAL_SERVER_ERROR, "数据库操作失败".to_string())
            }
            AppError::NotFound(m) => (StatusCode::NOT_FOUND, m),
            AppError::Forbidden(m) => (StatusCode::FORBIDDEN, m),
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            AppError::Conflict(m) => (StatusCode::CONFLICT, m),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "未授权".to_string()),
            AppError::Internal(ref m) => {
                tracing::error!("internal error: {}", m);
                (StatusCode::INTERNAL_SERVER_ERROR, m.clone())
            }
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::Db(e)
    }
}
