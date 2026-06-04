use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use chrono::NaiveDate;

#[derive(Debug, Serialize, FromRow)]
pub struct Tenant {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct Base {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub name: String,
    pub address: Option<String>,
    pub code: Option<String>,
    pub logo_url: Option<String>,
    pub status: String,
    pub operation_mode: String,

    #[sqlx(default)]
    pub student_count: i64,
    #[sqlx(default)]
    pub revenue_toc: f64,
    #[sqlx(default)]
    pub revenue_tob: f64,

    pub auth_start_date: Option<NaiveDate>,
    pub auth_end_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBasePayload {
    pub name: String,
    pub address: Option<String>,
    pub code: String,
    pub auth_start_date: Option<NaiveDate>,
    pub auth_end_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBasePayload {
    pub name: String,
    pub address: Option<String>,
    pub code: String,
    pub logo_url: Option<String>,
    pub status: String,
    pub operation_mode: String,
    pub auth_start_date: Option<NaiveDate>,
    pub auth_end_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateStatusPayload {
    pub is_active: bool,
}
