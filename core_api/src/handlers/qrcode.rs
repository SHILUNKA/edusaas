/*
 * src/handlers/qrcode.rs
 * 职责: 防伪二维码管理 (P7: 迁移至 AppError)
 */
use axum::{
    extract::{Path, State, Json, Query},
    http::header,
    response::IntoResponse,
    Json as AxumJson,
};
use rand::{distributions::Alphanumeric, Rng};
use uuid::Uuid;
use sqlx::Postgres;
use super::{AppError, AppResult, AppState};
use serde::Deserialize;
use crate::models::{
    Claims,
    GenerateQrcodePayload,
    GenerateQRResponse,
    VerifyQRResponse,
    DbExportItem,
    DbVerifyItem,
    BatchSummary
};

#[derive(Deserialize)]
pub struct VerifyQuery {
    pub s: Option<String>,
}

fn generate_secure_string(len: usize) -> String {
    rand::thread_rng().sample_iter(&Alphanumeric).take(len).map(char::from).collect()
}

pub async fn generate_qrcodes_handler(
    State(state): State<AppState>,
    claims: Claims,
    Json(payload): Json<GenerateQrcodePayload>,
) -> AppResult<impl IntoResponse> {
    if payload.quantity > 50000 {
        return Err(AppError::BadRequest("quantity exceeds 50000 limit".to_string()));
    }

    let batch_no = format!("B{}-{}", chrono::Utc::now().format("%Y%m%d"), generate_secure_string(4).to_uppercase());

    let mut tx = state.db_pool.begin().await?;

    let batch_id: Uuid = sqlx::query_scalar::<Postgres, Uuid>(
        "INSERT INTO qrcode_batches (batch_no, name, quantity, created_by) VALUES ($1, $2, $3, $4) RETURNING id"
    )
    .bind(&batch_no)
    .bind(&payload.batch_name)
    .bind(payload.quantity as i32)
    .bind(Uuid::parse_str(&claims.sub).unwrap_or_default())
    .fetch_one(&mut *tx)
    .await?;

    let mut all_items = Vec::with_capacity(payload.quantity);
    for _ in 0..payload.quantity {
        all_items.push((generate_secure_string(8), generate_secure_string(16)));
    }

    for chunk in all_items.chunks(1000) {
        let mut query_builder = sqlx::QueryBuilder::new("INSERT INTO qrcode_items (batch_id, short_code, secret_salt) ");
        query_builder.push_values(chunk, |mut b, item| {
            b.push_bind(batch_id).push_bind(&item.0).push_bind(&item.1);
        });
        query_builder.build().execute(&mut *tx).await?;
    }

    tx.commit().await?;

    Ok(AxumJson(GenerateQRResponse {
        batch_id,
        batch_no,
        message: format!("成功生成 {} 个码", payload.quantity),
    }))
}

pub async fn export_batch_csv_handler(
    State(state): State<AppState>,
    _claims: Claims,
    Path(batch_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let items = sqlx::query_as::<Postgres, DbExportItem>(
        "SELECT short_code, secret_salt FROM qrcode_items WHERE batch_id = $1 ORDER BY id ASC"
    )
    .bind(batch_id)
    .fetch_all(&state.db_pool)
    .await?;

    let base_url = "http://192.168.10.59:3000/verify/";
    let mut csv_content = String::from("QR_URL,SHORT_CODE,SALT_SIGN\n");
    for item in items {
        let sign = &item.secret_salt[0..6];
        let url = format!("{}{}{}?s={}", base_url, item.short_code, "", sign);
        csv_content.push_str(&format!("{},{},{}\n", url, item.short_code, sign));
    }

    let headers = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
        (header::CONTENT_DISPOSITION, "attachment; filename=\"qrcodes_secure.csv\""),
    ];

    Ok((headers, csv_content))
}

pub async fn verify_qrcode_handler(
    State(state): State<AppState>,
    Path(code): Path<String>,
    Query(query): Query<VerifyQuery>,
) -> AppResult<impl IntoResponse> {
    let item = sqlx::query_as::<Postgres, DbVerifyItem>(
        r#"
        SELECT id, status, batch_id, secret_salt,
               to_char(first_scan_time, 'YYYY-MM-DD HH24:MI:SS') as scan_time
        FROM qrcode_items WHERE short_code = $1
        "#
    )
    .bind(code)
    .fetch_optional(&state.db_pool)
    .await?;

    let res = match item {
        None => VerifyQRResponse {
            valid: false,
            status: "NOT_FOUND".to_string(),
            message: "未识别的防伪码 (Code Invalid)".to_string(),
            product_info: None,
            scan_time: None,
        },
        Some(record) => {
            let real_sign = &record.secret_salt[0..6];
            let user_sign = query.s.unwrap_or_default();

            if user_sign != real_sign {
                return Ok(AxumJson(VerifyQRResponse {
                    valid: false,
                    status: "FAKE_LINK".to_string(),
                    message: "安全校验失败：二维码链接可能被篡改！".to_string(),
                    product_info: None,
                    scan_time: None,
                }));
            }

            let status = record.status.unwrap_or_else(|| "UNKNOWN".to_string());
            if status == "DORMANT" {
                VerifyQRResponse {
                    valid: false,
                    status: "DORMANT".to_string(),
                    message: "该防伪码尚未激活（未出库），请联系商家。".to_string(),
                    product_info: None,
                    scan_time: None,
                }
            } else if status == "SCANNED" {
                VerifyQRResponse {
                    valid: true,
                    status: "SCANNED".to_string(),
                    message: "正品认证 (注意：此码已被查询过)".to_string(),
                    product_info: Some("IP正版授权文创".to_string()),
                    scan_time: record.scan_time,
                }
            } else {
                let _ = sqlx::query(
                    "UPDATE qrcode_items SET status = 'SCANNED', scan_count = 1, first_scan_time = NOW() WHERE id = $1"
                )
                .bind(record.id)
                .execute(&state.db_pool)
                .await;

                VerifyQRResponse {
                    valid: true,
                    status: "ACTIVE".to_string(),
                    message: "正品认证 (首次查询)".to_string(),
                    product_info: Some("IP正版授权文创".to_string()),
                    scan_time: None,
                }
            }
        }
    };

    Ok(AxumJson(res))
}

pub async fn list_batches_handler(
    State(state): State<AppState>,
    _claims: Claims,
) -> AppResult<impl IntoResponse> {
    let sql = r#"
        SELECT
            b.id,
            b.batch_no,
            b.name,
            b.quantity,
            b.created_at,
            COUNT(CASE WHEN i.status = 'ACTIVE' THEN 1 END) as active_count,
            COUNT(CASE WHEN i.status = 'SCANNED' THEN 1 END) as scan_count
        FROM qrcode_batches b
        LEFT JOIN qrcode_items i ON b.id = i.batch_id
        GROUP BY b.id
        ORDER BY b.created_at DESC
    "#;

    let batches = sqlx::query_as::<Postgres, BatchSummary>(sql)
        .fetch_all(&state.db_pool)
        .await?;

    Ok(AxumJson(batches))
}

pub async fn activate_batch_handler(
    State(state): State<AppState>,
    _claims: Claims,
    Path(batch_id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let mut tx = state.db_pool.begin().await?;

    let result = sqlx::query(
        "UPDATE qrcode_items SET status = 'ACTIVE' WHERE batch_id = $1::uuid AND status = 'DORMANT'"
    )
    .bind(batch_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(AxumJson(serde_json::json!({
        "success": true,
        "message": format!("成功激活 {} 个防伪码", result.rows_affected()),
        "activated_count": result.rows_affected()
    })))
}

pub fn public_routes() -> axum::Router<AppState> {
    use axum::routing::get;
    axum::Router::new()
        .route("/api/v1/verify/:code", get(verify_qrcode_handler))
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/api/v1/hq/qrcodes/generate", post(generate_qrcodes_handler))
        .route("/api/v1/admin/qrcodes/:batch_id/export", get(export_batch_csv_handler))
        .route("/api/v1/admin/qrcodes/batches", get(list_batches_handler))
        .route("/api/v1/admin/qrcodes/:batch_id/activate", post(activate_batch_handler))
}
