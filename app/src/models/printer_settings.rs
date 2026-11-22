//! The printer-settings row: the admin printer setup
//! page's stored values. Every settings field is
//! optional — a field left NULL means the page has not
//! set it and the server config file's value applies
//! (the shop_profile pattern: the page is the editable
//! source, the config the bootstrap fallback).

use sqlx::FromRow;

/// The printer_settings table's single row (id = 1).
#[derive(Debug, Clone, Default, FromRow)]
pub struct PrinterSettings {
    /// Kitchen delivery channel ("tcp" | "cloudprnt").
    pub kitchen_channel: Option<String>,
    /// Kitchen printer host (raw TCP).
    pub kitchen_host: Option<String>,
    /// Kitchen printer TCP port.
    pub kitchen_port: Option<i32>,
    /// Kitchen printer MAC (canonical colon form).
    pub kitchen_mac: Option<String>,
    /// Kitchen command format ("escpos" | "starprnt").
    pub kitchen_format: Option<String>,
    /// Counter delivery channel.
    pub counter_channel: Option<String>,
    /// Counter printer host (raw TCP).
    pub counter_host: Option<String>,
    /// Counter printer TCP port.
    pub counter_port: Option<i32>,
    /// Counter printer MAC (canonical colon form).
    pub counter_mac: Option<String>,
    /// Counter command format.
    pub counter_format: Option<String>,
    /// CloudPRNT basic-auth user name.
    pub cloudprnt_username: Option<String>,
    /// CloudPRNT basic-auth credential. Stored as an
    /// Argon2id hash of the credential (CR-08) so the
    /// page can own it; never rendered back in any form.
    pub cloudprnt_credential: Option<String>,
    /// The kitchen station's OWN CloudPRNT user name
    /// (S3-05): when a station carries a complete pair of
    /// its own, the gate checks that station's polls
    /// against it alone; the shared pair above is only
    /// the fallback for stations without one.
    pub kitchen_cloudprnt_username: Option<String>,
    /// The kitchen station's own CloudPRNT credential
    /// (Argon2id hash, like the shared one).
    pub kitchen_cloudprnt_credential: Option<String>,
    /// The counter station's own CloudPRNT user name.
    pub counter_cloudprnt_username: Option<String>,
    /// The counter station's own CloudPRNT credential
    /// (Argon2id hash).
    pub counter_cloudprnt_credential: Option<String>,
}
