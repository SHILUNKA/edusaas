/*
 * src/models/mod.rs (P4 - 模型拆分)
 *
 * 原 models.rs（1363 行）按业务域拆分为 14 个子模块。
 * 通过 pub use X::* 全量再导出，保持所有 handler 的
 * `use crate::models::XStruct` 调用无需修改。
 */

pub mod auth;
pub use auth::*;

pub mod base;
pub use base::*;

pub mod user;
pub use user::*;

pub mod asset;
pub use asset::*;

pub mod customer;
pub use customer::*;

pub mod academic;
pub use academic::*;

pub mod ops;
pub use ops::*;

pub mod finance;
pub use finance::*;

pub mod supply;
pub use supply::*;

pub mod dashboard;
pub use dashboard::*;

pub mod qrcode;
pub use qrcode::*;

pub mod equipment;
pub use equipment::*;

pub mod hq;
pub use hq::*;

pub mod wechat_pay;
pub use wechat_pay::*;
