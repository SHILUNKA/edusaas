use serde::{Deserialize, Serialize};
use uuid::Uuid;
use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{request::Parts, StatusCode},
};
use crate::error::{AppError, AppResult};

/// C 端家长/学员角色字符串。签发(customer_auth / dev_token)与中间件 RBAC 校验
/// 必须共用此常量，避免大小写漂移导致真实用户被全量 403。
pub const CONSUMER_ROLE: &str = "CONSUMER";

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

    /// 是否为 C 端家长/学员（CONSUMER）。中间件 Consumer tier 门禁据此放行。
    pub fn is_consumer(&self) -> bool {
        self.roles.iter().any(|r| r == CONSUMER_ROLE)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn claims_with_roles(roles: Vec<&str>) -> Claims {
        Claims {
            sub: "test".to_string(),
            roles: roles.into_iter().map(String::from).collect(),
            hq_id: Uuid::nil(),
            base_id: None,
            base_name: None,
            base_logo: None,
            full_name: String::new(),
            exp: 0,
        }
    }

    /// 回归:真实微信用户登录时 customer_auth 签发 `CONSUMER_ROLE`，
    /// 必须能通过中间件 Consumer tier 的 is_consumer() 闸门。
    /// 此前签发小写 "customer" 而中间件校验 "CONSUMER" 导致全量 403。
    #[test]
    fn issued_consumer_role_passes_consumer_gate() {
        let claims = claims_with_roles(vec![CONSUMER_ROLE]);
        assert!(claims.is_consumer());
    }

    /// B 端角色不得被误判为 Consumer。
    #[test]
    fn b_end_roles_are_not_consumer() {
        assert!(!claims_with_roles(vec!["role.hq.admin"]).is_consumer());
        assert!(!claims_with_roles(vec!["role.base.teacher"]).is_consumer());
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
