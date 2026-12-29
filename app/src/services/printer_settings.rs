//! Printer settings resolution and validation.
//!
//! The effective printer configuration is resolved at
//! job/poll time from two layers, in the shop_profile
//! pattern: values saved on the admin printer setup
//! page (the printer_settings row) win per field; any
//! field the page has not set falls back to the server
//! config file. Nothing here is cached — every caller
//! loads a fresh snapshot, so a save on the page routes
//! the very next job or poll. A database read failure
//! degrades to the config file alone (printing must
//! not stop over a settings read), with the failure
//! logged.

use sqlx::PgPool;

use crate::config::{CONFIG, PrinterChannel, PrinterFormat};
use crate::models::printer_settings::PrinterSettings;
use crate::repositories::printer_settings_repository;
use crate::validation::FieldError;

/// One station's effective settings, with the source
/// of every field (page vs config file) for the setup
/// page's display.
#[derive(Debug, Clone)]
pub struct StationEffective {
    /// Delivery channel.
    pub channel: PrinterChannel,
    /// Whether the page set the channel.
    pub channel_from_page: bool,
    /// TCP host.
    pub host: String,
    /// Whether the page set the host.
    pub host_from_page: bool,
    /// TCP port.
    pub port: u16,
    /// Whether the page set the port.
    pub port_from_page: bool,
    /// CloudPRNT MAC (as stored/configured).
    pub mac: String,
    /// Whether the page set the MAC.
    pub mac_from_page: bool,
    /// Command format.
    pub format: PrinterFormat,
    /// Whether the page set the format.
    pub format_from_page: bool,
    /// Paper width in millimetres (80 or 58), from the
    /// config file: the order slip is laid out to it.
    pub paper_mm: u16,
    /// The station's OWN CloudPRNT user name (S3-05),
    /// when the setup page carries one. Station pairs
    /// live only on the page — the config file has no
    /// per-station pair — so a set value is page-set by
    /// construction and needs no source flag.
    pub cloudprnt_username: Option<String>,
    /// The station's own CloudPRNT credential (the
    /// stored Argon2id hash). Never rendered back.
    pub cloudprnt_credential: Option<String>,
}

impl StationEffective {
    /// Whether the station has a channel set up (print
    /// cluster D): a TCP station needs its host and port, a
    /// CloudPRNT station its MAC. Jobs are queued only for a
    /// set-up station, so an unconfigured one collects
    /// nothing that would sit pending forever.
    pub fn is_configured(&self) -> bool {
        match self.channel {
            PrinterChannel::Tcp => !self.host.trim().is_empty() && self.port != 0,
            PrinterChannel::CloudPrnt => !self.mac.trim().is_empty(),
        }
    }
}

/// The whole effective printer configuration.
#[derive(Debug, Clone)]
pub struct EffectivePrinters {
    /// Kitchen station.
    pub kitchen: StationEffective,
    /// Counter station.
    pub counter: StationEffective,
    /// CloudPRNT basic-auth user name, when configured
    /// on either layer.
    pub cloudprnt_username: Option<String>,
    /// Whether the page set the user name.
    pub username_from_page: bool,
    /// CloudPRNT basic-auth credential, when configured.
    /// Never rendered back; the page shows only that one
    /// is set, and from which layer.
    pub cloudprnt_credential: Option<String>,
    /// Whether the page set the credential.
    pub credential_from_page: bool,
}

impl EffectivePrinters {
    /// The config file's values alone (the fallback
    /// when no page values exist or the row cannot be
    /// read).
    /// No printers at all (W1): a branch other than
    /// the default with no settings row of its own.
    /// The config file's stations and CloudPRNT pair
    /// belong to the default branch — a new branch
    /// must not silently inherit the shop's physical
    /// printers or its poll credentials.
    pub fn unconfigured() -> Self {
        let station = || StationEffective {
            channel: PrinterChannel::Tcp,
            channel_from_page: false,
            host: String::new(),
            host_from_page: false,
            port: 0,
            port_from_page: false,
            mac: String::new(),
            mac_from_page: false,
            format: PrinterFormat::EscPos,
            format_from_page: false,
            paper_mm: 80,
            cloudprnt_username: None,
            cloudprnt_credential: None,
        };
        Self {
            kitchen: station(),
            counter: station(),
            cloudprnt_username: None,
            username_from_page: false,
            cloudprnt_credential: None,
            credential_from_page: false,
        }
    }

    pub fn from_config() -> Self {
        let station = |target: &str| {
            let (host, port) = CONFIG.printer_endpoint(target);
            StationEffective {
                channel: CONFIG.printer_channel(target),
                channel_from_page: false,
                host,
                host_from_page: false,
                port,
                port_from_page: false,
                mac: match target {
                    "counter" => CONFIG.counter_printer_mac.clone(),
                    _ => CONFIG.kitchen_printer_mac.clone(),
                },
                mac_from_page: false,
                format: CONFIG.printer_format(target),
                format_from_page: false,
                paper_mm: CONFIG.printer_paper_mm(target),
                cloudprnt_username: None,
                cloudprnt_credential: None,
            }
        };
        Self {
            kitchen: station("kitchen"),
            counter: station("counter"),
            cloudprnt_username: CONFIG.cloudprnt_username.clone(),
            username_from_page: false,
            cloudprnt_credential: CONFIG.cloudprnt_credential.clone(),
            credential_from_page: false,
        }
    }

    /// One station by print target ("counter" is the
    /// counter station; everything else is the kitchen,
    /// mirroring the config's own routing).
    pub fn station(&self, target: &str) -> &StationEffective {
        match target {
            "counter" => &self.counter,
            _ => &self.kitchen,
        }
    }

    /// Which station a presented CloudPRNT MAC belongs
    /// to, over the effective MACs (the config crate's
    /// own matcher: separator/case-insensitive, an empty
    /// configured MAC never matches).
    pub fn station_for_mac(&self, presented: &str) -> Option<&'static str> {
        crate::config::station_for_mac_in(&self.kitchen.mac, &self.counter.mac, presented)
    }

    /// Whether CloudPRNT basic-auth credentials are
    /// configured (both halves present on either layer).
    pub fn cloudprnt_auth_configured(&self) -> bool {
        self.cloudprnt_username.is_some() && self.cloudprnt_credential.is_some()
    }

    /// The credential pair one station's CloudPRNT
    /// requests are checked against (S3-05): the
    /// station's own pair when the setup page carries a
    /// COMPLETE one for it, else the shared pair. The
    /// triple is (user name, credential, credential is an
    /// Argon2id hash): a station pair is page-only, so
    /// its credential is always the stored hash; the
    /// shared pair keeps its own layer's rule. A station
    /// pair that is only half set counts as unset — the
    /// shared pair stays in force for that station.
    pub fn station_cloudprnt_auth(&self, station: &str) -> (Option<&str>, Option<&str>, bool) {
        let station = self.station(station);
        if station.cloudprnt_username.is_some() && station.cloudprnt_credential.is_some() {
            return (
                station.cloudprnt_username.as_deref(),
                station.cloudprnt_credential.as_deref(),
                true,
            );
        }
        (
            self.cloudprnt_username.as_deref(),
            self.cloudprnt_credential.as_deref(),
            self.credential_from_page,
        )
    }

    /// Whether ANY complete CloudPRNT pair exists — the
    /// shared pair or either station's own (S3-05). The
    /// endpoint exists while any of them is configured.
    pub fn any_cloudprnt_auth_configured(&self) -> bool {
        self.cloudprnt_auth_configured()
            || (self.kitchen.cloudprnt_username.is_some()
                && self.kitchen.cloudprnt_credential.is_some())
            || (self.counter.cloudprnt_username.is_some()
                && self.counter.cloudprnt_credential.is_some())
    }
}

/// Prepares validated values for saving: a credential
/// typed into the form is stored only as an Argon2id
/// hash (CR-08) — the plaintext never reaches the
/// database, and the stored hash is what the CloudPRNT
/// gate verifies presented credentials against. A blank
/// field already arrived as `None` (keep the stored
/// value), so it passes through untouched.
pub async fn hash_typed_credential(
    mut values: PrinterSettings,
) -> Result<PrinterSettings, crate::error::AppError> {
    if let Some(typed) = values.cloudprnt_credential.take() {
        let hash = crate::services::password::hash_password_async(typed).await?;
        values.cloudprnt_credential = Some(hash);
    }
    if let Some(typed) = values.kitchen_cloudprnt_credential.take() {
        let hash = crate::services::password::hash_password_async(typed).await?;
        values.kitchen_cloudprnt_credential = Some(hash);
    }
    if let Some(typed) = values.counter_cloudprnt_credential.take() {
        let hash = crate::services::password::hash_password_async(typed).await?;
        values.counter_cloudprnt_credential = Some(hash);
    }
    Ok(values)
}

/// Loads the effective settings: the page's row over
/// the config file, per field. A failed read degrades
/// to the config file alone and logs — the print paths
/// resolve through here on their way to work and must
/// not stop over a settings read.
/// [`load_effective`] on the caller's connection, for the
/// queueing step inside a placement or payment transaction.
pub async fn load_effective_in(conn: &mut sqlx::PgConnection, branch_id: i64) -> EffectivePrinters {
    let default_id: i64 =
        sqlx::query_scalar("SELECT id FROM branches WHERE is_active ORDER BY id LIMIT 1")
            .fetch_optional(&mut *conn)
            .await
            .ok()
            .flatten()
            .unwrap_or(1);
    match printer_settings_repository::get_settings_in(conn, branch_id).await {
        Ok(Some(row)) => merge(row, branch_id == default_id),
        Ok(None) if branch_id == default_id => EffectivePrinters::from_config(),
        Ok(None) => EffectivePrinters::unconfigured(),
        Err(e) => {
            tracing::error!("printer settings read failed, using the config file: {e}");
            EffectivePrinters::from_config()
        }
    }
}

pub async fn load_effective(pool: &PgPool, branch_id: i64) -> EffectivePrinters {
    // The config baseline belongs to the default
    // branch (W1): another branch with no settings
    // row is unconfigured, not config-backed.
    let default_id = crate::repositories::branch_repository::default_branch_id(pool)
        .await
        .unwrap_or(1);
    if branch_id != default_id {
        match printer_settings_repository::has_settings(pool, branch_id).await {
            Ok(false) => return EffectivePrinters::unconfigured(),
            Ok(true) => {}
            Err(e) => {
                tracing::error!("printer settings existence check failed: {e}");
                return EffectivePrinters::unconfigured();
            }
        }
    }
    match printer_settings_repository::get_settings(pool, branch_id).await {
        Ok(row) => merge(row, branch_id == default_id),
        Err(e) => {
            tracing::error!("printer settings read failed, using the config file: {e}");
            EffectivePrinters::from_config()
        }
    }
}

/// Every branch's effective settings (W1), for the
/// CloudPRNT receiver: a poll arrives carrying only a
/// printer MAC, so the receiver resolves the branch by
/// matching the MAC against each branch's stations.
/// Branches without a settings row still appear: the
/// default branch falls back to the config file's
/// values, any other branch is unconfigured (the
/// config's stations belong to the default branch),
/// so a one-branch shop resolves exactly as before. A failed
/// read degrades to the default branch alone on config
/// values, like [`load_effective`].
pub async fn load_all_effective(pool: &PgPool) -> Vec<(i64, EffectivePrinters)> {
    let branches = match crate::repositories::branch_repository::list_branches(pool).await {
        Ok(branches) => branches,
        Err(e) => {
            tracing::error!("branch list for printer resolution failed: {e}");
            return vec![(1, EffectivePrinters::from_config())];
        }
    };
    let rows = match printer_settings_repository::list_settings(pool).await {
        Ok(rows) => rows,
        Err(e) => {
            tracing::error!("printer settings list failed, using the config file: {e}");
            let default_id = crate::repositories::branch_repository::default_branch_id(pool)
                .await
                .unwrap_or(1);
            return branches
                .iter()
                .map(|branch| {
                    if branch.id == default_id {
                        (branch.id, EffectivePrinters::from_config())
                    } else {
                        (branch.id, EffectivePrinters::unconfigured())
                    }
                })
                .collect();
        }
    };
    let default_id = crate::repositories::branch_repository::default_branch_id(pool)
        .await
        .unwrap_or(1);
    branches
        .iter()
        .map(|branch| {
            let effective = match rows.iter().find(|row| row.branch_id == branch.id) {
                Some(row) => merge(row.settings.clone(), branch.id == default_id),
                None if branch.id == default_id => EffectivePrinters::from_config(),
                None => EffectivePrinters::unconfigured(),
            };
            (branch.id, effective)
        })
        .collect()
}

/// Merges one stored row over its branch's baseline: the
/// config file for the default branch, nothing for any
/// other (W1: the config's stations are the default
/// branch's). A branch's empty row (FN-1: every branch now
/// has one from creation) therefore leaves it unconfigured
/// rather than printing on the default branch's printers;
/// only the paper width carries over from the config.
fn merge(row: PrinterSettings, default_branch: bool) -> EffectivePrinters {
    let mut effective = if default_branch {
        EffectivePrinters::from_config()
    } else {
        let config = EffectivePrinters::from_config();
        let mut base = EffectivePrinters::unconfigured();
        base.kitchen.paper_mm = config.kitchen.paper_mm;
        base.counter.paper_mm = config.counter.paper_mm;
        base
    };
    let apply = |station: &mut StationEffective,
                 channel: Option<String>,
                 host: Option<String>,
                 port: Option<i32>,
                 mac: Option<String>,
                 format: Option<String>| {
        if let Some(channel) = channel {
            station.channel = PrinterChannel::from_config(&channel);
            station.channel_from_page = true;
        }
        if let Some(host) = host {
            station.host = host;
            station.host_from_page = true;
        }
        if let Some(port) = port {
            match u16::try_from(port) {
                Ok(port) if port >= 1 => {
                    station.port = port;
                    station.port_from_page = true;
                }
                _ => {
                    // A stored port outside 1..=65535
                    // cannot be used (CR-18): the config
                    // value stays in force, and the drop
                    // is logged instead of silent. The
                    // save path validates the range, so
                    // this is a hand-edited row.
                    tracing::warn!(
                        "printer_settings holds port {port}, outside 1..=65535; \
                         using the config value"
                    );
                }
            }
        }
        if let Some(mac) = mac {
            station.mac = mac;
            station.mac_from_page = true;
        }
        if let Some(format) = format {
            station.format = PrinterFormat::from_config(&format);
            station.format_from_page = true;
        }
    };
    apply(
        &mut effective.kitchen,
        row.kitchen_channel,
        row.kitchen_host,
        row.kitchen_port,
        row.kitchen_mac,
        row.kitchen_format,
    );
    apply(
        &mut effective.counter,
        row.counter_channel,
        row.counter_host,
        row.counter_port,
        row.counter_mac,
        row.counter_format,
    );
    if row.cloudprnt_username.is_some() {
        effective.cloudprnt_username = row.cloudprnt_username;
        effective.username_from_page = true;
    }
    if row.cloudprnt_credential.is_some() {
        effective.cloudprnt_credential = row.cloudprnt_credential;
        effective.credential_from_page = true;
    }
    effective.kitchen.cloudprnt_username = row.kitchen_cloudprnt_username;
    effective.kitchen.cloudprnt_credential = row.kitchen_cloudprnt_credential;
    effective.counter.cloudprnt_username = row.counter_cloudprnt_username;
    effective.counter.cloudprnt_credential = row.counter_cloudprnt_credential;
    effective
}

/// Canonicalises a MAC address for storage: any
/// separator spelling (colons, dashes, dots, spaces)
/// and any case becomes lowercase colon pairs
/// ("00:11:62:0d:82:98"). Returns None when the input
/// is not exactly 12 hex digits; an empty input is the
/// "no MAC" case and canonicalises to an empty string.
pub fn canonical_mac(raw: &str) -> Option<String> {
    // Strict at save time (the config-side normaliser
    // only compares): separators and hex digits are
    // the only characters allowed — anything else
    // would let a typo silently become a different
    // valid MAC instead of an error.
    let mut hex = String::new();
    for ch in raw.trim().chars() {
        if ch.is_ascii_hexdigit() {
            hex.push(ch.to_ascii_lowercase());
        } else if !matches!(ch, ':' | '-' | '.' | ' ') {
            return None;
        }
    }
    if hex.is_empty() {
        return Some(String::new());
    }
    if hex.len() != 12 {
        return None;
    }
    let pairs: Vec<String> = (0..6).map(|i| hex[i * 2..i * 2 + 2].to_string()).collect();
    Some(pairs.join(":"))
}

/// One station's setup-form fields, as submitted.
#[derive(Debug, Default)]
pub struct StationForm {
    /// Channel select value.
    pub channel: String,
    /// Host text.
    pub host: String,
    /// Port text.
    pub port: String,
    /// MAC text.
    pub mac: String,
    /// Format select value.
    pub format: String,
}

/// The whole setup form, as submitted.
#[derive(Debug, Default)]
pub struct PrinterSettingsForm {
    /// Kitchen station fields.
    pub kitchen: StationForm,
    /// Counter station fields.
    pub counter: StationForm,
    /// CloudPRNT user name text.
    pub cloudprnt_username: String,
    /// CloudPRNT credential text (blank keeps the
    /// stored/configured one).
    pub cloudprnt_credential: String,
    /// Kitchen station's own CloudPRNT user name text
    /// (S3-05; blank clears the station's pair).
    pub kitchen_cloudprnt_username: String,
    /// Kitchen station's own CloudPRNT credential text
    /// (blank keeps the stored one).
    pub kitchen_cloudprnt_credential: String,
    /// Counter station's own CloudPRNT user name text.
    pub counter_cloudprnt_username: String,
    /// Counter station's own CloudPRNT credential text
    /// (blank keeps the stored one).
    pub counter_cloudprnt_credential: String,
}

/// One station's validated values, in save order:
/// channel, host, port, MAC, format.
type StationParts = (
    Option<String>,
    Option<String>,
    Option<i32>,
    Option<String>,
    Option<String>,
);

/// Validates one station's fields into its stored
/// values, appending any errors under the prefixed
/// field names ("kitchen_mac", ...).
fn validate_station(
    form: &StationForm,
    fields: StationFields,
    _label: &str,
    errors: &mut Vec<FieldError>,
) -> StationParts {
    let channel = form.channel.trim().to_string();
    if channel != "tcp" && channel != "cloudprnt" {
        errors.push(FieldError::new(
            fields.channel,
            crate::staff_text::current().msg_channel_must_be_tcp_or,
        ));
    }
    let host = form.host.trim().to_string();
    if channel == "tcp" && host.is_empty() {
        errors.push(FieldError::new(
            fields.host,
            crate::staff_text::current().msg_host_is_required_for_tcp,
        ));
    }
    let port: Option<i32> = match crate::validation::whole_number(&form.port)
        .and_then(|port| i32::try_from(port).ok())
    {
        Some(port) if (1..=65535).contains(&port) => Some(port),
        _ => {
            errors.push(FieldError::new(
                fields.port,
                crate::staff_text::current().msg_port_must_be_a_number,
            ));
            None
        }
    };
    let mac = match canonical_mac(form.mac.trim()) {
        Some(mac) => mac,
        None => {
            errors.push(FieldError::new(
                fields.mac,
                crate::staff_text::current().msg_mac_address_is_not_valid,
            ));
            String::new()
        }
    };
    if channel == "cloudprnt" && mac.is_empty() {
        errors.push(FieldError::new(
            fields.mac,
            crate::staff_text::current().msg_mac_address_is_required_for,
        ));
    }
    let format = form.format.trim().to_string();
    if format != "escpos" && format != "starprnt" {
        errors.push(FieldError::new(
            fields.format,
            crate::staff_text::current().msg_format_must_be_esc_pos,
        ));
    }
    (Some(channel), Some(host), port, Some(mac), Some(format))
}

/// The five form field names of one station, as
/// literals (FieldError carries &'static str names).
#[derive(Clone, Copy)]
struct StationFields {
    /// Channel field name.
    channel: &'static str,
    /// Host field name.
    host: &'static str,
    /// Port field name.
    port: &'static str,
    /// MAC field name.
    mac: &'static str,
    /// Format field name.
    format: &'static str,
}

/// Validates the whole setup form into the row to
/// store. On any error the caller saves NOTHING — a
/// rejected save leaves the previous values fully
/// intact.
pub fn validate(form: &PrinterSettingsForm) -> Result<PrinterSettings, Vec<FieldError>> {
    let mut errors = Vec::new();
    let kitchen = validate_station(
        &form.kitchen,
        StationFields {
            channel: "kitchen_channel",
            host: "kitchen_host",
            port: "kitchen_port",
            mac: "kitchen_mac",
            format: "kitchen_format",
        },
        crate::staff_text::current().msg_kitchen,
        &mut errors,
    );
    let counter = validate_station(
        &form.counter,
        StationFields {
            channel: "counter_channel",
            host: "counter_host",
            port: "counter_port",
            mac: "counter_mac",
            format: "counter_format",
        },
        crate::staff_text::current().msg_counter,
        &mut errors,
    );
    // The same MAC on both stations would collapse the
    // two-station CloudPRNT routing onto whichever the
    // matcher meets first.
    let kitchen_mac = crate::config::normalise_mac(kitchen.3.as_deref().unwrap_or_default());
    let counter_mac = crate::config::normalise_mac(counter.3.as_deref().unwrap_or_default());
    if !kitchen_mac.is_empty() && kitchen_mac == counter_mac {
        errors.push(FieldError::new(
            "kitchen_mac",
            crate::staff_text::current().msg_kitchen_and_counter_printers_must,
        ));
        errors.push(FieldError::new(
            "counter_mac",
            crate::staff_text::current().msg_kitchen_and_counter_printers_must,
        ));
    }
    // S3-05: a station credential typed without its user
    // name can never pair (the form submits the station's
    // stored user name in that field, so a blank one
    // genuinely means none) — refuse it instead of
    // storing a credential nothing could ever present.
    for (username, credential, field, label) in [
        (
            &form.kitchen_cloudprnt_username,
            &form.kitchen_cloudprnt_credential,
            "kitchen_cloudprnt_credential",
            crate::staff_text::current().msg_kitchen,
        ),
        (
            &form.counter_cloudprnt_username,
            &form.counter_cloudprnt_credential,
            "counter_cloudprnt_credential",
            crate::staff_text::current().msg_counter,
        ),
    ] {
        if username.trim().is_empty() && !credential.trim().is_empty() {
            let message = format!(
                "{label} station credential needs its user name too — set both, or leave both blank."
            );
            errors.push(FieldError::new(field, &message));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let username = form.cloudprnt_username.trim().to_string();
    let credential = form.cloudprnt_credential.trim().to_string();
    let station_pair = |username: &str, credential: &str| {
        (
            if username.trim().is_empty() {
                None
            } else {
                Some(username.trim().to_string())
            },
            if credential.trim().is_empty() {
                None
            } else {
                Some(credential.trim().to_string())
            },
        )
    };
    let (kitchen_cloudprnt_username, kitchen_cloudprnt_credential) = station_pair(
        &form.kitchen_cloudprnt_username,
        &form.kitchen_cloudprnt_credential,
    );
    let (counter_cloudprnt_username, counter_cloudprnt_credential) = station_pair(
        &form.counter_cloudprnt_username,
        &form.counter_cloudprnt_credential,
    );
    Ok(PrinterSettings {
        kitchen_channel: kitchen.0,
        kitchen_host: kitchen.1,
        kitchen_port: kitchen.2,
        kitchen_mac: kitchen.3,
        kitchen_format: kitchen.4,
        counter_channel: counter.0,
        counter_host: counter.1,
        counter_port: counter.2,
        counter_mac: counter.3,
        counter_format: counter.4,
        cloudprnt_username: if username.is_empty() {
            None
        } else {
            Some(username)
        },
        cloudprnt_credential: if credential.is_empty() {
            None
        } else {
            Some(credential)
        },
        kitchen_cloudprnt_username,
        kitchen_cloudprnt_credential,
        counter_cloudprnt_username,
        counter_cloudprnt_credential,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(channel: &str, mac: &str) -> StationForm {
        StationForm {
            channel: channel.to_string(),
            host: "127.0.0.1".to_string(),
            port: "9100".to_string(),
            mac: mac.to_string(),
            format: "starprnt".to_string(),
        }
    }

    fn form(kitchen: StationForm, counter: StationForm) -> PrinterSettingsForm {
        PrinterSettingsForm {
            kitchen,
            counter,
            cloudprnt_username: String::new(),
            cloudprnt_credential: String::new(),
            kitchen_cloudprnt_username: String::new(),
            kitchen_cloudprnt_credential: String::new(),
            counter_cloudprnt_username: String::new(),
            counter_cloudprnt_credential: String::new(),
        }
    }

    #[test]
    fn canonical_mac_accepts_any_spelling() {
        assert_eq!(
            canonical_mac("00:11:62:0D:82:98").as_deref(),
            Some("00:11:62:0d:82:98")
        );
        assert_eq!(
            canonical_mac("0011.620d.8298").as_deref(),
            Some("00:11:62:0d:82:98")
        );
        assert_eq!(canonical_mac("").as_deref(), Some(""));
        assert_eq!(canonical_mac("00:11:62:0D:82").as_deref(), None);
        assert_eq!(canonical_mac("zz:11:62:0d:82:98:44").as_deref(), None);
    }

    #[test]
    fn validate_rejects_a_shared_mac() {
        let f = form(
            station("cloudprnt", "00:11:62:0D:82:98"),
            station("cloudprnt", "0011620d8298"),
        );
        let errors = validate(&f).expect_err("a shared MAC must fail");
        assert!(errors.iter().any(|e| e.field == "kitchen_mac"));
        assert!(errors.iter().any(|e| e.field == "counter_mac"));
    }

    #[test]
    fn validate_rejects_bad_port_and_missing_tcp_host() {
        let mut kitchen = station("tcp", "");
        kitchen.port = "70000".to_string();
        kitchen.host = String::new();
        let errors = validate(&form(kitchen, station("tcp", "")))
            .expect_err("bad port and empty host must fail");
        assert!(errors.iter().any(|e| e.field == "kitchen_port"));
        assert!(errors.iter().any(|e| e.field == "kitchen_host"));
    }

    #[test]
    fn validate_requires_a_mac_for_cloudprnt() {
        let errors = validate(&form(station("cloudprnt", ""), station("tcp", "")))
            .expect_err("cloudprnt without a MAC must fail");
        assert!(errors.iter().any(|e| e.field == "kitchen_mac"));
    }

    #[test]
    fn validate_stores_the_canonical_mac() {
        let saved = validate(&form(
            station("cloudprnt", "00-11-62-0D-82-98"),
            station("tcp", ""),
        ))
        .expect("a valid form saves");
        assert_eq!(saved.kitchen_mac.as_deref(), Some("00:11:62:0d:82:98"));
        assert_eq!(saved.cloudprnt_credential, None);
    }
}
