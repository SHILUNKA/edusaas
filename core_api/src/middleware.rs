/*
 * src/middleware.rs
 * 职责: 拦截所有请求，校验 JWT Token，做粗粒度角色门禁，并将用户信息注入到请求上下文中
 */
use axum::{
    extract::Request,
    http::{header, StatusCode},
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{decode, DecodingKey, Validation};
use uuid::Uuid;
use crate::models::Claims;

pub async fn auth_middleware(
    mut req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // 1. 获取 Authorization Header
    let auth_header = req.headers()
        .get(header::AUTHORIZATION)
        .and_then(|header| header.to_str().ok());

    let auth_header = if let Some(auth_header) = auth_header {
        auth_header
    } else {
        return Err(StatusCode::UNAUTHORIZED);
    };

    // 2. 检查 "Bearer " 前缀
    if !auth_header.starts_with("Bearer ") {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let token = &auth_header[7..];

    // 2.5 开发环境"后门"：支持 dev_token_ 直接绕过 JWT 校验。
    //     ⚠️ 安全：仅当显式设置环境变量 ALLOW_DEV_TOKEN=true 时才启用。
    //     生产环境绝不设置该变量，后门即彻底关闭（dev_token_ 会被当作无效 Token 拒绝）。
    let claims = if token.starts_with("dev_token_") {
        let dev_token_enabled = std::env::var("ALLOW_DEV_TOKEN")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(false);
        if !dev_token_enabled {
            tracing::warn!("Rejected dev_token_ request: ALLOW_DEV_TOKEN is not enabled");
            return Err(StatusCode::UNAUTHORIZED);
        }
        Claims {
            sub: "02352317-d905-4429-9bc7-577e4907660c".to_string(), // 李希圣的ID
            roles: vec!["CONSUMER".to_string()],
            hq_id: Uuid::parse_str("dc53fe5d-1212-4259-8350-bb443df1717e").unwrap(),
            base_id: Some(Uuid::parse_str("841e6e10-4507-467e-af42-ebbcff2dbb6e").unwrap()),
            base_name: Some("哑巴湖基地".to_string()),
            base_logo: None,
            full_name: "测试用户(李希圣)".to_string(),
            exp: 9999999999,
        }
    } else {
        // 3. 解析 Token
        let secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| "secret".to_string());

        // 如果你的 Token 没有设置 exp 过期时间，可以把 validate_exp 设为 false，但在生产环境建议开启
        let mut validation = Validation::default();
        validation.validate_exp = true;

        decode::<Claims>(
            token,
            &DecodingKey::from_secret(secret.as_bytes()),
            &validation,
        )
        .map_err(|_| StatusCode::UNAUTHORIZED)? // Token 过期或无效
        .claims
    };

    // 3.5 粗粒度 RBAC 门禁（fail-closed）：按角色族做端到端隔离，集中堵住跨端越权。
    //     - /api/v1/customer/* 仅 C 端 CONSUMER
    //     - /api/v1/hq/*       仅 HQ 角色
    //     - 其余所有受保护路由（含 /base/* 以及 /customers /courses /finance/* /supply/*
    //       /enrollments /procurements /honor-ranks /asset-types /materials /rooms
    //       /teachers/* /upload /admin/qrcodes/* /bases ...）一律视为 B 端（总部/基地）资源，
    //       CONSUMER token 一概拒绝 —— 从中间件层根除"裸奔端点被 C 端 token 越权读取"。
    //     (细粒度的"具体哪个 HQ/Base 角色 + hq_id/base_id 过滤"仍由各 handler 校验；此处只做端到端隔离。)
    let path = req.uri().path();
    let has_hq = claims.roles.iter().any(|r| r.starts_with("role.hq."));
    let has_base = claims
        .roles
        .iter()
        .any(|r| r.starts_with("role.base.") || r == "role.teacher");
    let has_consumer = claims.roles.iter().any(|r| r == "CONSUMER");

    let allowed = if path.starts_with("/api/v1/customer/") {
        has_consumer
    } else if path.starts_with("/api/v1/hq/") {
        has_hq
    } else {
        has_base || has_hq
    };

    if !allowed {
        tracing::warn!("RBAC blocked: roles={:?} path={}", claims.roles, path);
        return Err(StatusCode::FORBIDDEN);
    }

    // 4. 将 Claims 放入请求扩展中 (Extensions)
    // 这一步至关重要，后续的 Handler 通过 Claims::from_request_parts 获取数据
    req.extensions_mut().insert(claims);

    // 5. 放行
    Ok(next.run(req).await)
}
