use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreatePrepayPayload {
    pub order_id: Uuid,
    pub description: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PrepayResponse {
    pub prepay_id: String,
    pub timestamp: String,
    pub nonce_str: String,
    pub package: String,
    pub sign_type: String,
    pub pay_sign: String,
}

#[derive(Debug, Deserialize)]
pub struct WechatNotifyPayload {
    pub id: Option<String>,
    pub resource: Option<WechatNotifyResource>,
}

#[derive(Debug, Deserialize)]
pub struct WechatNotifyResource {
    pub algorithm: Option<String>,
    pub ciphertext: Option<String>,
    pub nonce: Option<String>,
    pub associated_data: Option<String>,
}
