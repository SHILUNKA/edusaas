use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Debug, Serialize, Deserialize, sqlx::Type, PartialEq, Eq, Clone, Copy)]
#[sqlx(type_name = "procurement_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum ProcurementStatus { Pending, Approved, Rejected, Shipped, Received }

#[derive(Debug, Serialize, FromRow)]
pub struct ProcurementOrder {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub base_id: Uuid,
    pub base_name: Option<String>,
    pub applicant_name: Option<String>,
    pub status: ProcurementStatus,
    pub submit_note: Option<String>,
    pub reject_reason: Option<String>,
    pub logistics_company: Option<String>,
    pub tracking_number: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ProcurementItem {
    pub id: Uuid,
    pub material_id: Uuid,
    pub material_name: String,
    pub unit: Option<String>,
    pub quantity: i32,
}

#[derive(Debug, Deserialize)]
pub struct CreateProcurementPayload {
    pub submit_note: Option<String>,
    pub items: Vec<CreateProcurementItemPayload>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProcurementItemPayload {
    pub material_id: Uuid,
    pub quantity: i32,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProcurementStatusPayload {
    pub status: ProcurementStatus,
    pub reject_reason: Option<String>,
    pub logistics_company: Option<String>,
    pub tracking_number: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct StockAlert {
    pub material_id: Uuid,
    pub name_key: String,
    pub current_stock: i64,
}
