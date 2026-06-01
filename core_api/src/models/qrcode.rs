use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct GenerateQrcodePayload {
    pub batch_name: String,
    pub quantity: usize,
}

#[derive(Serialize)]
pub struct GenerateQRResponse {
    pub batch_id: Uuid,
    pub batch_no: String,
    pub message: String,
}

#[derive(Serialize)]
pub struct VerifyQRResponse {
    pub valid: bool,
    pub status: String,
    pub message: String,
    pub product_info: Option<String>,
    pub scan_time: Option<String>,
}

#[derive(sqlx::FromRow)]
pub struct DbExportItem {
    pub short_code: String,
    pub secret_salt: String,
}

#[derive(sqlx::FromRow)]
pub struct DbVerifyItem {
    pub id: i64,
    pub status: Option<String>,
    pub batch_id: Option<Uuid>,
    pub scan_time: Option<String>,
    pub secret_salt: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct BatchSummary {
    pub id: Uuid,
    pub batch_no: String,
    pub name: Option<String>,
    pub quantity: i32,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub active_count: Option<i64>,
    pub scan_count: Option<i64>,
}
