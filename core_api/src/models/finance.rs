use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use chrono::{DateTime, NaiveDate, Utc};

#[derive(Debug, Serialize, Deserialize, sqlx::Type, PartialEq, Eq, Clone, Copy)]
#[sqlx(type_name = "order_type", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum OrderType { B2b, B2c, B2g }

#[derive(Debug, Serialize, Deserialize, sqlx::Type, PartialEq, Eq, Clone, Copy)]
#[sqlx(type_name = "order_status", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus { Pending, PartialPaid, Paid, Completed, Refunded, Cancelled }

#[derive(Debug, Serialize, Deserialize, sqlx::Type, PartialEq, Eq, Clone, Copy)]
#[sqlx(type_name = "cost_category", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum CostCategory { Transport, Catering, Accommodation, Labor, Material, Insurance, Other }

// ── Orders ───────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, FromRow)]
pub struct OrderDetail {
    pub id: Uuid,
    pub order_no: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub status: String,
    pub customer_name: Option<String>,
    pub contact_name: Option<String>,

    pub event_date: Option<NaiveDate>,
    #[sqlx(default)]
    pub expected_attendees: i32,

    pub total_amount_cents: i32,
    pub paid_amount_cents: i32,
    pub created_at: DateTime<Utc>,
    #[sqlx(default)]
    pub payment_status: Option<String>,

    #[sqlx(default)]
    pub sales_name: Option<String>,
    #[sqlx(default)]
    pub invoice_status: Option<String>,
    pub contract_url: Option<String>,
    pub invoice_no: Option<String>,
    pub invoice_url: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct OrderItem {
    pub id: Uuid,
    pub name: String,
    pub quantity: i32,
    pub unit_price_cents: i32,
    pub total_price_cents: i32,
}

#[derive(Debug, Deserialize)]
pub struct CreateOrderPayload {
    pub type_: OrderType,
    pub customer_id: Option<Uuid>,
    pub contact_name: String,
    pub total_amount: Option<f64>,
    pub event_date: Option<NaiveDate>,
    pub expected_attendees: Option<i32>,
    pub sales_id: Option<Uuid>,
    pub items: Option<Vec<CreateOrderItemPayload>>,
    pub contract_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateOrderItemPayload {
    pub name: String,
    pub quantity: i32,
    pub unit_price: f64,
}

#[derive(Debug, Deserialize)]
pub struct UpdateInvoiceStatusPayload {
    pub status: String,
    pub invoice_no: Option<String>,
    pub invoice_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateOrderPayload {
    pub event_date: Option<NaiveDate>,
    pub expected_attendees: Option<i32>,
    pub total_amount: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct CancelOrderPayload {
    pub reason: String,
    pub proof_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OrderQueryParams {
    pub base_id: Option<Uuid>,
    pub status: Option<String>,
    pub id: Option<Uuid>,
}

// ── Expenses ──────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, FromRow)]
pub struct Expense {
    pub id: Uuid,
    pub base_id: Uuid,
    pub category: String,
    pub amount_cents: i32,
    pub description: Option<String>,
    pub expense_date: NaiveDate,
    pub created_at: DateTime<Utc>,
    pub proof_image_url: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateExpensePayload {
    pub category: String,
    pub amount: f64,
    pub description: String,
    pub date: NaiveDate,
    pub proof_url: Option<String>,
}

// ── Payment Records ───────────────────────────────────────────────────────────

#[derive(Debug, Serialize, FromRow)]
pub struct FinancePaymentRecord {
    pub id: Uuid,
    pub order_id: Uuid,
    pub transaction_type: String,
    pub channel: String,
    pub amount_cents: i32,
    pub payer_name: Option<String>,
    pub proof_image_url: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SubmitPaymentProofPayload {
    pub order_id: Uuid,
    pub amount: f64,
    pub channel: String,
    pub payer_name: String,
    pub proof_url: Option<String>,
}

#[derive(Deserialize)]
pub struct PaymentQuery {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct VerifyPaymentPayload {
    pub payment_record_id: Uuid,
    pub action: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct PendingPaymentRecord {
    pub id: Uuid,
    pub order_id: Uuid,
    pub order_no: String,
    pub customer_name: String,
    pub sales_name: Option<String>,
    pub payer_name: Option<String>,
    pub amount_cents: i32,
    pub channel: String,
    pub proof_image_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub status: String,
}
