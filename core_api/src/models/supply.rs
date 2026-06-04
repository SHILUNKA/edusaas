use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct HqProduct {
    pub id: Uuid,
    pub name: String,
    pub sku: Option<String>,
    #[sqlx(rename = "type")]
    pub type_: String,
    pub price_cents: i32,
    pub stock_quantity: i32,
    pub image_url: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Serialize, FromRow)]
pub struct SupplyOrder {
    pub id: Uuid,
    pub order_no: String,
    pub base_id: Uuid,
    pub base_name: Option<String>,
    pub total_amount_cents: i32,
    pub status: String,
    pub payment_proof_url: Option<String>,
    pub logistics_info: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    #[sqlx(default)]
    pub items_summary: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSupplyOrderPayload {
    pub items: Vec<SupplyOrderItemPayload>,
}

#[derive(Debug, Deserialize)]
pub struct SupplyOrderItemPayload {
    pub product_id: Uuid,
    pub quantity: i32,
}

#[derive(Debug, Deserialize)]
pub struct UploadPaymentProofPayload {
    pub proof_url: String,
}

#[derive(Debug, Deserialize)]
pub struct ShipOrderPayload {
    pub logistics_info: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateProductPayload {
    pub name: String,
    pub sku: Option<String>,
    #[serde(rename = "type")]
    pub type_: String,
    pub price_cents: i32,
    pub stock_quantity: i32,
    pub image_url: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProductPayload {
    pub name: Option<String>,
    pub sku: Option<String>,
    #[serde(rename = "type")]
    pub type_: Option<String>,
    pub price_cents: Option<i32>,
    pub stock_quantity: Option<i32>,
    pub image_url: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ConsumeInventoryPayload {
    pub quantity: i32,
    pub reason: String,
}
