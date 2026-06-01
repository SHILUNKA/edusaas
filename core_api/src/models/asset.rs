use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use chrono::NaiveDate;

#[derive(Debug, Serialize, Deserialize, sqlx::Type, PartialEq, Eq, Clone, Copy)]
#[sqlx(type_name = "asset_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum AssetStatus { InStock, InUse, InClass, InMaintenance, Retired }

#[derive(Debug, Serialize, FromRow)]
pub struct Material {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub name_key: String,
    pub description_key: Option<String>,
    pub sku: Option<String>,
    pub unit_of_measure: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMaterialPayload {
    pub name_key: String,
    pub description_key: Option<String>,
    pub sku: Option<String>,
    pub unit_of_measure: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AssetDetail {
    pub id: Uuid,
    pub name: String,
    pub model_number: Option<String>,
    pub serial_number: Option<String>,
    pub status: AssetStatus,
    pub purchase_date: Option<NaiveDate>,
    pub warranty_until: Option<NaiveDate>,
    pub price_in_cents: i32,
    pub type_name: Option<String>,
    pub base_name: Option<String>,
    pub base_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct AssetQuery {
    pub base_id: Option<Uuid>,
    pub status: Option<String>,
    pub keyword: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct AssetType {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub name_key: String,
    pub description_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateAssetTypePayload {
    pub name_key: String,
    pub description_key: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct Asset {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub base_id: Option<Uuid>,
    pub asset_type_id: Option<Uuid>,
    pub name: String,
    pub model_number: Option<String>,
    pub status: AssetStatus,
    pub purchase_date: Option<NaiveDate>,
    pub serial_number: Option<String>,
    pub price_in_cents: i32,
    pub warranty_until: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct CreateAssetPayload {
    pub base_id: Option<Uuid>,
    pub asset_type_id: Option<Uuid>,
    pub name: String,
    pub model_number: Option<String>,
    pub status: Option<AssetStatus>,
    pub purchase_date: Option<NaiveDate>,
    pub serial_number: Option<String>,
    pub price: Option<f64>,
    pub warranty_until: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct TransferAssetPayload {
    pub target_base_id: Uuid,
}
