use serde::{Deserialize, Serialize};
use uuid::Uuid;
use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{request::Parts, StatusCode},
};
use crate::error::{AppError, AppResult};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,
    pub roles: Vec<String>,
    pub hq_id: Uuid,
    pub base_id: Option<Uuid>,
    pub base_name: Option<String>,
    pub base_logo: Option<String>,
    pub full_name: String,
    pub exp: usize,
}

impl Claims {
    pub fn is_hq_admin(&self) -> bool {
        self.roles.contains(&"role.hq.admin".to_string())
    }

    pub fn is_base_admin(&self) -> bool {
        self.roles.contains(&"role.base.admin".to_string())
    }

    /// 要求调用者是 HQ 管理员，否则返回 Forbidden。
    pub fn require_hq_admin(&self) -> AppResult<()> {
        if self.is_hq_admin() {
            Ok(())
        } else {
            Err(AppError::Forbidden("需要总部管理员权限".to_string()))
        }
    }

    /// 要求调用者是 HQ 管理员或基地管理员。
    pub fn require_hq_or_base_admin(&self) -> AppResult<()> {
        if self.is_hq_admin() || self.is_base_admin() {
            Ok(())
        } else {
            Err(AppError::Forbidden("需要管理员权限".to_string()))
        }
    }

    /// 要求调用者隶属某个基地（base_id 存在）或是 HQ 管理员。
    pub fn require_base_or_hq_admin(&self) -> AppResult<()> {
        if self.base_id.is_some() || self.is_hq_admin() {
            Ok(())
        } else {
            Err(AppError::Forbidden("无操作权限".to_string()))
        }
    }
}

#[async_trait]
impl<S> FromRequestParts<S> for Claims
where
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<Claims>()
            .cloned()
            .ok_or(StatusCode::UNAUTHORIZED)
    }
}

#[derive(Debug, Deserialize)]
pub struct AuthBody {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
}
