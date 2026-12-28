//! App crate for restaurant-order.
//!
//! The web layer, organised in a one way flow:
//! routes -> controllers -> services -> repositories -> models.
//!
//! Start at [`routes::create_router`]. The shared database pool comes
//! from [`db::init_pool`].
//!
//! Foundation modules were brought in from agentic-commerce where
//! they are domain-independent (see docs/BRING_IN_INVENTORY.md).
//! Session 1 added the staff session, CSRF and logging layers,
//! re-derived for the single staff identity.

pub mod asset_fingerprint;
pub mod auth_throttle;
pub mod controllers;
pub mod csrf;
pub mod csv_cell;
pub mod customer_text;
pub mod db;
pub mod error;
pub mod escpos;
pub mod form_pairs;
pub mod guest_lang;
pub mod hmac_util;
pub mod image_paths;
pub mod logging;
pub mod logo_raster;
pub mod messages;
pub mod models;
pub mod pagination;
pub mod pricing;
pub mod print_text;
pub mod rate_limit_knobs;
pub mod repositories;
pub mod routes;
pub mod seo;
pub mod services;
pub mod session;
pub mod session_store;
pub mod slip_text;
pub mod staff_ip_guard;
pub mod staff_text;
pub mod starprnt;
pub mod validation;
pub mod views;

pub use configuration::config;

pub use asset_fingerprint::asset_fingerprint;
