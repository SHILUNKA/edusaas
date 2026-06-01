use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use chrono::{DateTime, NaiveDate, Utc};

#[derive(Debug, Serialize, FromRow)]
pub struct Equipment {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub base_id: Option<Uuid>,
    pub name: String,
    pub equipment_type: String,
    pub model_number: Option<String>,
    pub serial_number: Option<String>,
    pub status: String,
    pub purchased_at: Option<NaiveDate>,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    #[sqlx(default)]
    pub base_name: Option<String>,
    #[sqlx(default)]
    pub fault_count: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateEquipmentPayload {
    pub name: String,
    pub equipment_type: String,
    pub model_number: Option<String>,
    pub serial_number: Option<String>,
    pub purchased_at: Option<NaiveDate>,
    pub notes: Option<String>,
    pub base_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEquipmentStatusPayload {
    pub status: String,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct EquipmentFaultReport {
    pub id: Uuid,
    pub equipment_id: Uuid,
    pub reported_by: Option<Uuid>,
    pub description: String,
    pub severity: String,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    #[sqlx(default)]
    pub reporter_name: Option<String>,
    #[sqlx(default)]
    pub equipment_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateFaultReportPayload {
    pub equipment_id: Uuid,
    pub description: String,
    pub severity: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ResolveFaultPayload {
    pub resolution_notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EquipmentStats {
    pub total: i64,
    pub idle: i64,
    pub in_use: i64,
    pub fault: i64,
    pub maintenance: i64,
}
