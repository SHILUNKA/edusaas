use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Debug, Serialize, Deserialize, sqlx::Type, PartialEq, Eq, Clone, Copy)]
#[sqlx(type_name = "membership_tier_type", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum MembershipTierType { TimeBased, UsageBased }

#[derive(Debug, Serialize, FromRow)]
pub struct Customer {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub base_id: Option<Uuid>,
    pub name: Option<String>,
    pub phone_number: String,
    pub wechat_openid: Option<String>,
    pub avatar_url: Option<String>,

    #[sqlx(default)]
    pub customer_type: Option<String>,
    #[sqlx(default)]
    pub lead_source: Option<String>,
    #[sqlx(default)]
    pub assigned_sales: Option<Uuid>,
    #[sqlx(default)]
    pub tags: Option<Vec<String>>,
    #[sqlx(default)]
    pub last_contact_at: Option<DateTime<Utc>>,
    #[sqlx(default)]
    pub notes: Option<String>,
    #[sqlx(default)]
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCustomerPayload {
    pub name: Option<String>,
    pub phone_number: String,
    pub base_id: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct Participant {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub customer_id: Uuid,
    pub name: String,
    pub date_of_birth: Option<chrono::NaiveDate>,
    pub gender: Option<String>,
    pub school_name: Option<String>,
    pub notes: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateParticipantPayload {
    pub customer_id: Uuid,
    pub name: String,
    pub date_of_birth: Option<chrono::NaiveDate>,
    pub gender: Option<String>,
    pub school_name: Option<String>,
    pub notes: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ParticipantDetail {
    pub id: Uuid,
    pub name: String,
    pub date_of_birth: Option<chrono::NaiveDate>,
    pub gender: Option<String>,
    pub customer_name: Option<String>,
    pub customer_phone: String,
    pub current_total_points: Option<i32>,
    pub rank_name_key: Option<String>,
    pub base_id: Option<Uuid>,
    pub base_name: Option<String>,
    pub last_class_time: Option<chrono::DateTime<chrono::Utc>>,
    #[sqlx(default)]
    pub remaining_counts: Option<i64>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct TenantParticipantStats {
    pub total_count: i64,
    pub new_this_month: i64,
    pub active_members: i64,
}

#[derive(Debug, Serialize, FromRow)]
pub struct MembershipTier {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub name_key: String,
    pub description_key: Option<String>,
    pub tier_type: MembershipTierType,
    pub price_in_cents: i32,
    pub duration_days: Option<i32>,
    pub usage_count: Option<i32>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateMembershipTierPayload {
    pub name_key: String,
    pub description_key: Option<String>,
    pub tier_type: MembershipTierType,
    pub price: f64,
    pub duration_days: Option<i32>,
    pub usage_count: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct CustomerMembership {
    pub id: Uuid,
    pub customer_id: Uuid,
    pub participant_id: Option<Uuid>,
    pub tier_id: Uuid,
    pub hq_id: Uuid,
    pub start_date: DateTime<Utc>,
    pub expiry_date: Option<DateTime<Utc>>,
    pub remaining_uses: Option<i32>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateCustomerMembershipPayload {
    pub customer_id: Uuid,
    pub tier_id: Uuid,
    pub participant_id: Option<Uuid>,
}
