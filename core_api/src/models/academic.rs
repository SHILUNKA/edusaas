use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use chrono::{DateTime, Utc};

// ── Course ──────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, FromRow)]
pub struct Course {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub name_key: String,
    pub description_key: Option<String>,
    pub target_audience_key: Option<String>,
    pub default_duration_minutes: i32,
    pub points_awarded: i32,
    pub prerequisite_course_id: Option<Uuid>,
    pub is_active: bool,
    pub cover_url: Option<String>,
    pub introduction: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCoursePayload {
    pub name_key: String,
    pub description_key: Option<String>,
    pub target_audience_key: Option<String>,
    pub default_duration_minutes: Option<i32>,
    pub points_awarded: Option<i32>,
    pub prerequisite_course_id: Option<Uuid>,
    pub cover_url: Option<String>,
    pub introduction: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCoursePayload {
    pub name_key: String,
    pub description_key: Option<String>,
    pub target_audience_key: Option<String>,
    pub default_duration_minutes: i32,
    pub points_awarded: i32,
    pub cover_url: Option<String>,
    pub introduction: Option<String>,
}

// ── Room ────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, FromRow)]
pub struct Room {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub base_id: Uuid,
    pub name: String,
    pub capacity: Option<i32>,
    pub is_schedulable: bool,
    pub layout_rows: Option<i32>,
    pub layout_columns: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct CreateRoomPayload {
    pub base_id: Uuid,
    pub name: String,
    pub capacity: Option<i32>,
    pub layout_rows: Option<i32>,
    pub layout_columns: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateRoomPayload {
    pub name: String,
    pub capacity: i32,
    pub layout_rows: i32,
    pub layout_columns: i32,
}

// ── Class & Enrollment ───────────────────────────────────────────────────────

#[derive(Debug, Serialize, FromRow)]
pub struct Class {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub base_id: Uuid,
    pub course_id: Uuid,
    pub room_id: Uuid,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub max_capacity: i32,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateClassPayload {
    pub course_id: Uuid,
    pub teacher_ids: Vec<Uuid>,
    pub room_id: Uuid,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub max_capacity: i32,
    pub recurrence_type: Option<String>,
    pub repeat_count: Option<i32>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ClassDetail {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub base_id: Uuid,
    pub course_id: Uuid,
    pub room_id: Uuid,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub max_capacity: i32,
    pub status: Option<String>,
    pub course_name_key: String,
    pub teacher_names: Option<String>,
    pub room_name: String,
    pub room_rows: Option<i32>,
    pub room_columns: Option<i32>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct ClassEnrollment {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub class_id: Uuid,
    pub participant_id: Uuid,
    pub customer_id: Uuid,
    pub customer_membership_id: Option<Uuid>,
    pub status: Option<String>,
    pub teacher_feedback: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateEnrollmentPayload {
    pub class_id: Uuid,
    pub participant_id: Uuid,
    pub customer_membership_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEnrollmentPayload {
    pub status: String,
    pub teacher_feedback: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct EnrollmentDetail {
    pub id: Uuid,
    pub hq_id: Uuid,
    pub participant_id: Uuid,
    pub participant_name: String,
    pub participant_avatar: Option<String>,
    pub participant_gender: Option<String>,
    pub status: Option<String>,
    pub created_at: DateTime<Utc>,
}

// ── Teacher / Schedule AI ────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, FromRow)]
pub struct TeacherSkill {
    pub course_id: Uuid,
    pub course_name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, FromRow)]
pub struct TeacherAvailability {
    pub id: Uuid,
    pub teacher_id: Uuid,
    pub day_of_week: i32,
    pub start_time: chrono::NaiveTime,
    pub end_time: chrono::NaiveTime,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTeacherSkillsPayload {
    pub course_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateAvailabilityPayload {
    pub day_of_week: i32,
    pub start_time: String,
    pub end_time: String,
}

#[derive(Debug, Serialize)]
pub struct AutoScheduleRequest {
    pub start_date: chrono::NaiveDate,
    pub end_date: chrono::NaiveDate,
    pub hq_id: Uuid,
    pub base_id: Uuid,
}

// ── Teacher Dashboard ────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct TeacherDashboardResponse {
    pub stats: TeacherDashboardStats,
    pub upcoming_classes: Vec<UpcomingClass>,
}

#[derive(Debug, Serialize, Default)]
pub struct TeacherDashboardStats {
    pub today_class_count: i64,
    pub pending_leads_count: i64,
    pub month_lesson_count: i64,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct UpcomingClass {
    pub id: Uuid,
    pub course_name: String,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub room_name: String,
    #[sqlx(default)]
    pub enrolled_count: i64,
    pub max_capacity: i32,
}
