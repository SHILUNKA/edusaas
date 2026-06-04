use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use chrono::{DateTime, NaiveDate, Utc};

#[derive(Debug, Serialize, FromRow)]
pub struct ContentPackage {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub package_type: String,
    pub tier_required: String,
    pub file_url: Option<String>,
    pub cover_url: Option<String>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateContentPackagePayload {
    pub name: String,
    pub description: Option<String>,
    pub package_type: String,
    pub tier_required: String,
    pub file_url: Option<String>,
    pub cover_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateLicenseTierPayload {
    pub license_tier: String,
    pub auth_start_date: Option<NaiveDate>,
    pub auth_end_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct GrantContentAccessPayload {
    pub base_id: Uuid,
    pub package_id: Uuid,
}
