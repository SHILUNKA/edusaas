/*
 * src/handlers/auth.rs
 * 职责: 注册 / 登录 (P7: 迁移至 AppError，移除冗余 CustomAuthError)
 */
use axum::{
    extract::State,
    Json,
};
use sqlx::Row;
use uuid::Uuid;
use bcrypt::{hash, verify, DEFAULT_COST};
use jsonwebtoken::{encode, Header, EncodingKey};
use chrono::{Utc, Duration};
use tokio::task;

use super::{AppError, AppResult, AppState};
use crate::models::{Claims, User, AuthBody, AuthResponse};

pub async fn register_handler(
    State(state): State<AppState>,
    Json(payload): Json<AuthBody>,
) -> AppResult<Json<User>> {
    let hq_id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM hqs LIMIT 1")
        .fetch_one(&state.db_pool)
        .await?;

    let password_to_hash = payload.password.clone();
    let password_hash = task::spawn_blocking(move || -> Result<String, bcrypt::BcryptError> {
        hash(&password_to_hash, DEFAULT_COST)
    })
    .await
    .map_err(|e| AppError::Internal(format!("spawn_blocking error: {}", e)))?
    .map_err(|e| AppError::Internal(format!("bcrypt error: {}", e)))?;

    let new_user = sqlx::query_as::<_, User>(
        r#"
        INSERT INTO users (hq_id, email, password_hash, full_name, staff_status)
        VALUES ($1, $2, $3, 'New User', 'active')
        RETURNING
            id, email, full_name, hq_id, base_id, is_active,
            created_at, phone_number,
            staff_status::TEXT,
            NULL as role_name
        "#,
    )
    .bind(hq_id)
    .bind(&payload.email)
    .bind(password_hash)
    .fetch_one(&state.db_pool)
    .await?;

    Ok(Json(new_user))
}

pub async fn login_handler(
    State(state): State<AppState>,
    Json(payload): Json<AuthBody>,
) -> AppResult<Json<AuthResponse>> {
    let user_row = sqlx::query(
        r#"
        SELECT
            u.id, u.password_hash, u.hq_id, u.base_id, u.is_active, u.password_changed_at, u.full_name,
            b.name as base_name, b.logo_url as base_logo
        FROM users u
        LEFT JOIN bases b ON u.base_id = b.id
        WHERE u.email = $1
        "#
    )
    .bind(&payload.email)
    .fetch_optional(&state.db_pool)
    .await?
    .ok_or(AppError::Unauthorized)?;

    let user_id: Uuid = user_row.get("id");
    let password_hash: String = user_row.get("password_hash");
    let hq_id: Uuid = user_row.get("hq_id");
    let base_id: Option<Uuid> = user_row.get("base_id");
    let is_active: bool = user_row.get("is_active");
    let full_name: String = user_row.get("full_name");
    let base_name: Option<String> = user_row.get("base_name");
    let base_logo: Option<String> = user_row.get("base_logo");

    let password_to_verify = payload.password.clone();
    let stored_hash = password_hash.clone();
    let valid_password = task::spawn_blocking(move || -> Result<bool, bcrypt::BcryptError> {
        verify(&password_to_verify, &stored_hash)
    })
    .await
    .map_err(|e| AppError::Internal(format!("spawn_blocking error: {}", e)))?
    .unwrap_or(false);

    if !valid_password || !is_active {
        return Err(AppError::Unauthorized);
    }

    let roles: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT r.name_key
        FROM user_roles ur
        JOIN roles r ON ur.role_id = r.id
        WHERE ur.user_id = $1
        "#
    )
    .bind(user_id)
    .fetch_all(&state.db_pool)
    .await?;

    let claims = Claims {
        sub: user_id.to_string(),
        hq_id,
        base_id,
        roles,
        base_name,
        base_logo,
        full_name,
        exp: (Utc::now() + Duration::days(1)).timestamp() as usize,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.jwt_secret.as_ref())
    )
    .map_err(|e| AppError::Internal(format!("jwt encode error: {}", e)))?;

    let _ = sqlx::query(
        r#"INSERT INTO user_login_history (email_attempted, user_id, hq_id, status) VALUES ($1, $2, $3, 'success')"#
    )
    .bind(&payload.email)
    .bind(user_id)
    .bind(hq_id)
    .execute(&state.db_pool).await;

    Ok(Json(AuthResponse { token }))
}

pub fn public_routes() -> axum::Router<AppState> {
    use axum::routing::post;
    axum::Router::new()
        .route("/api/v1/auth/register", post(register_handler))
        .route("/api/v1/auth/login", post(login_handler))
}
