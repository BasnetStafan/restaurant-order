//! Template structs for the staff surface (English).
//!
//! Every staff page struct carries the signed-in staff member's
//! display name and the asset fingerprint: the shared layout
//! renders both, and Askama resolves the layout's fields from
//! the page's own struct.

pub mod accounts;
pub mod audit;
pub mod auth;
pub mod billing;
pub mod categories;
pub mod content;
pub mod counter_entry;
pub mod dashboard;
pub mod error;
pub mod items;
pub mod options;
pub mod orders;
pub mod printers;
pub mod tables;

pub use crate::views::jst_text;
pub mod register;
pub mod reports;
