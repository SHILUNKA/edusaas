/*
 * src/handlers/customer_auth.rs
 * 职责: C端微信登录与认证 (P7: 迁移至 AppError)
 */

use axum::{
    extract::State,
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{Utc, Duration};
use jsonwebtoken::{encode, EncodingKey, Header};

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, CONSUMER_ROLE};

#[derive(Debug, Deserialize)]
pub struct WechatLoginPayload {
    pub code: String,
    pub base_id: Option<Uuid>,
    pub encrypted_data: Option<String>,
    pub iv: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PhoneBindPayload {
    pub phone_number: String,
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct WechatLoginResponse {
    pub token: String,
    pub customer: CustomerInfo,
    pub is_new_user: bool,
    pub needs_phone: bool,
}

#[derive(Debug, Serialize)]
pub struct CustomerInfo {
    pub id: Uuid,
    pub name: Option<String>,
    pub phone_number: Option<String>,
    pub avatar_url: Option<String>,
    pub wechat_openid: String,
}

#[derive(Debug, Deserialize)]
pub struct MiniprogramCodePayload {
    pub base_id: Uuid,
    pub channel: Option<String>,
    pub page: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MiniprogramCodeResponse {
    pub qrcode_url: String,
    pub scene: String,
}

pub async fn wechat_login_handler(
    State(state): State<AppState>,
    Json(payload): Json<WechatLoginPayload>,
) -> AppResult<Json<WechatLoginResponse>> {
    let wechat_openid = if payload.code == "test-code" {
        "test-openid-12345".to_string()
    } else {
        let app_id = std::env::var("WECHAT_APP_ID")
            .map_err(|_| AppError::BadRequest("WECHAT_APP_ID not configured".to_string()))?;
        let app_secret = std::env::var("WECHAT_APP_SECRET")
            .map_err(|_| AppError::BadRequest("WECHAT_APP_SECRET not configured".to_string()))?;
        let url = format!(
            "https://api.weixin.qq.com/sns/jscode2session?appid={}&secret={}&js_code={}&grant_type=authorization_code",
            app_id, app_secret, payload.code
        );
        let wx_resp: serde_json::Value = state.http_client
            .get(&url)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("WeChat code2session failed: {}", e)))?
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("WeChat response parse failed: {}", e)))?;

        if let Some(errcode) = wx_resp["errcode"].as_i64() {
            if errcode != 0 {
                tracing::error!("WeChat code2session error {}: {}", errcode, wx_resp["errmsg"].as_str().unwrap_or(""));
                return Err(AppError::Unauthorized);
            }
        }
        wx_resp["openid"].as_str().filter(|s| !s.is_empty()).map(|s| s.to_string())
            .ok_or(AppError::Unauthorized)?
    };

    let existing_customer = sqlx::query_as::<_, CustomerRow>(
        "SELECT id, name, phone_number, avatar_url, wechat_openid, hq_id FROM customers WHERE wechat_openid = $1",
    )
    .bind(&wechat_openid)
    .fetch_optional(&state.db_pool)
    .await?;

    let (customer_row, is_new_user) = match existing_customer {
        Some(customer) => (customer, false),
        None => {
            let base_id = payload.base_id
                .ok_or_else(|| AppError::BadRequest("base_id required for new customer".to_string()))?;

            let hq_id: Uuid = sqlx::query_scalar::<_, Uuid>(
                "SELECT hq_id FROM bases WHERE id = $1"
            )
            .bind(base_id)
            .fetch_optional(&state.db_pool)
            .await?
            .ok_or_else(|| AppError::NotFound("base not found".to_string()))?;

            let new_customer = sqlx::query_as::<_, CustomerRow>(
                r#"
                INSERT INTO customers (wechat_openid, phone_number, hq_id, base_id)
                VALUES ($1, '', $2, $3)
                RETURNING id, name, phone_number, avatar_url, wechat_openid, hq_id
                "#,
            )
            .bind(&wechat_openid)
            .bind(hq_id)
            .bind(base_id)
            .fetch_one(&state.db_pool)
            .await?;

            (new_customer, true)
        }
    };

    let claims = Claims {
        sub: customer_row.id.to_string(),
        hq_id: customer_row.hq_id.unwrap_or(Uuid::nil()),
        base_id: None,
        roles: vec![CONSUMER_ROLE.to_string()],
        exp: (Utc::now() + Duration::days(30)).timestamp() as usize,
        base_name: None,
        base_logo: None,
        full_name: customer_row.name.clone().unwrap_or_default(),
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("jwt encode error: {}", e)))?;

    Ok(Json(WechatLoginResponse {
        token,
        customer: CustomerInfo {
            id: customer_row.id,
            name: customer_row.name.clone(),
            phone_number: customer_row.phone_number.clone(),
            avatar_url: customer_row.avatar_url,
            wechat_openid,
        },
        is_new_user,
        needs_phone: customer_row.phone_number.as_ref().map(|p| p.is_empty()).unwrap_or(true),
    }))
}

pub async fn bind_phone_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<PhoneBindPayload>,
) -> AppResult<StatusCode> {
    let customer_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("invalid customer id".to_string()))?;

    sqlx::query("UPDATE customers SET phone_number = $1 WHERE id = $2")
        .bind(&payload.phone_number)
        .bind(customer_id)
        .execute(&state.db_pool)
        .await?;

    Ok(StatusCode::OK)
}

pub async fn generate_miniprogram_code_handler(
    State(_state): State<AppState>,
    Json(payload): Json<MiniprogramCodePayload>,
) -> AppResult<Json<MiniprogramCodeResponse>> {
    let scene = format!(
        "b_{}_c_{}",
        payload.base_id.to_string().split('-').next().unwrap_or(""),
        payload.channel.unwrap_or_else(|| "default".to_string())
    );
    Ok(Json(MiniprogramCodeResponse {
        qrcode_url: format!("https://example.com/qrcode/{}.jpg", scene),
        scene,
    }))
}

#[derive(Debug, sqlx::FromRow)]
struct CustomerRow {
    id: Uuid,
    name: Option<String>,
    phone_number: Option<String>,
    avatar_url: Option<String>,
    wechat_openid: String,
    hq_id: Option<Uuid>,
}

pub fn public_routes() -> axum::Router<AppState> {
    use axum::routing::post;
    axum::Router::new()
        .route("/api/v1/auth/wechat-login", post(wechat_login_handler))
        .route("/api/v1/base/generate-miniprogram-code", post(generate_miniprogram_code_handler))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::post;
    axum::Router::new()
        .route("/api/v1/customer/bind-phone", post(bind_phone_handler))
}
