//! Typed application configuration, loaded once from `config.toml`.
//!
//! Fails fast when the file is missing or invalid. Secrets are not
//! part of this config: they come from environment variables.

use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

/// Returns the default log directory used when config.toml omits it.
fn default_log_dir() -> String {
    "logs".to_string()
}

/// Returns the default bind host: local development only.
///
/// The AWS deployment overrides it with `0.0.0.0` so the ALB can
/// reach the container.
fn default_trusted_proxy_hops() -> usize {
    1
}

fn default_bind_host() -> String {
    "127.0.0.1".to_string()
}

/// Returns the default database SSL mode: local PostgreSQL has no
/// TLS; the AWS deployment sets `require` for RDS.
fn default_db_ssl_mode() -> String {
    "disable".to_string()
}

/// Returns the default runtime database user: the least-
/// privilege role the server serves traffic as, while
/// `user` stays the owner that runs migrations.
fn default_db_app_user() -> String {
    "restaurant_app".to_string()
}

/// Returns the default log retention in days: rotated daily
/// log files older than this are pruned by the server. Zero
/// keeps files forever.
fn default_log_retention_days() -> u32 {
    30
}

/// Returns the default worker thread stack, in MiB (release
/// audit B6): the async runtime's own 2 MiB default has
/// overflowed on deep template renders.
fn default_worker_stack_mib() -> u32 {
    8
}

/// Returns the default database pool size.
fn default_db_max_connections() -> u32 {
    15
}

fn default_image_thumb_max_px() -> u32 {
    480
}

fn default_image_medium_max_px() -> u32 {
    1024
}

fn default_image_jpeg_quality() -> u8 {
    82
}

/// Returns the default admin list page size: twenty rows fill a
/// management screen without paging for everyday volumes.
fn default_staff_per_page() -> i64 {
    20
}

/// The command set one printer station speaks, resolved
/// from the deploy-time format strings in `config.toml`.
///
/// Resolution stays lenient (anything other than the
/// exact string "starprnt" resolves to ESC/POS), but
/// since Batch 3b the config file's spellings are
/// validated at load (`printer_string_problems`), so a
/// typo in config.toml fails the boot with the bad value
/// named instead of silently degrading; the leniency is
/// now only the last resort for values built in code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrinterFormat {
    /// ESC/POS, the Epson TM series' command set.
    EscPos,
    /// StarPRNT, the Star mC-Print series' command set.
    StarPrnt,
}

impl PrinterFormat {
    /// Resolves one configured format string.
    pub fn from_config(value: &str) -> Self {
        match value {
            "starprnt" => Self::StarPrnt,
            _ => Self::EscPos,
        }
    }
}

/// How jobs reach one printer station, resolved from the
/// deploy-time channel strings in `config.toml`.
///
/// Same arrangement as [`PrinterFormat`]: resolution is
/// lenient (anything other than the exact string
/// "cloudprnt" resolves to TCP), and config.toml
/// spellings are validated at load since Batch 3b.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrinterChannel {
    /// The print worker pushes bytes to the printer over
    /// raw TCP (port 9100).
    Tcp,
    /// The printer polls this app over HTTPS (Star
    /// CloudPRNT) and pulls its jobs.
    CloudPrnt,
}

impl PrinterChannel {
    /// Resolves one configured channel string.
    pub fn from_config(value: &str) -> Self {
        match value {
            "cloudprnt" => Self::CloudPrnt,
            _ => Self::Tcp,
        }
    }
}

/// Normalises a MAC address for comparison: lowercase
/// hex digits only, every separator (colon, dash, dot,
/// whitespace) dropped, so the spelling a printer uses
/// in its CloudPRNT polls and the spelling an operator
/// typed into `config.toml` meet in the middle.
pub fn normalise_mac(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Which station a presented MAC address belongs to:
/// "kitchen", "counter", or neither. An empty configured
/// MAC never matches — a station without a configured
/// MAC is not reachable over CloudPRNT at all.
pub fn station_for_mac_in(
    kitchen_mac: &str,
    counter_mac: &str,
    presented: &str,
) -> Option<&'static str> {
    let presented = normalise_mac(presented);
    if presented.is_empty() {
        return None;
    }
    if !kitchen_mac.is_empty() && normalise_mac(kitchen_mac) == presented {
        return Some("kitchen");
    }
    if !counter_mac.is_empty() && normalise_mac(counter_mac) == presented {
        return Some("counter");
    }
    None
}

/// The printer format/channel spelling problems in a
/// config (Batch 3b, platform P3): the format and channel
/// strings resolve leniently in [`PrinterFormat::from_config`]
/// and [`PrinterChannel::from_config`], so a typo in
/// config.toml used to degrade a station silently to
/// ESC/POS over TCP. The setup page validates its own
/// values at save time; the config file gets the same
/// standard at load, with the bad value named.
fn printer_string_problems(
    kitchen_format: &str,
    counter_format: &str,
    kitchen_channel: &str,
    counter_channel: &str,
) -> Vec<String> {
    let mut problems = Vec::new();
    for (field, value) in [
        ("kitchen_printer_format", kitchen_format),
        ("counter_printer_format", counter_format),
    ] {
        if !matches!(value, "escpos" | "starprnt") {
            problems.push(format!(
                "{field} must be \"escpos\" or \"starprnt\", got \"{value}\""
            ));
        }
    }
    for (field, value) in [
        ("kitchen_printer_channel", kitchen_channel),
        ("counter_printer_channel", counter_channel),
    ] {
        if !matches!(value, "tcp" | "cloudprnt") {
            problems.push(format!(
                "{field} must be \"tcp\" or \"cloudprnt\", got \"{value}\""
            ));
        }
    }
    problems
}

/// Top-level application settings from `config.toml`; database
/// settings live in [`Database`].
///
/// Unknown keys are rejected: a misspelled key must fail the
/// load, not be silently ignored while the `#[serde(default)]`
/// value quietly takes its place.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Deployment environment: "dev" (the default) or
    /// "production". Production turns the deploy-day
    /// postures into hard validation errors (RP-03): a
    /// staff allowlist range wider than /8 (the deliberate
    /// 0.0.0.0/0 and ::/0 wildcards excepted), `cookie_secure = false`
    /// or a loopback `public_base_url` refuse the boot
    /// instead of shipping silently.
    #[serde(default = "default_environment")]
    pub environment: String,
    /// How yen amounts are displayed, either "￥" or "円".
    pub yen_symbol: String,
    /// The shop name printed at the top of tickets and
    /// receipts.
    #[serde(default = "default_shop_name")]
    pub shop_name: String,
    /// A one-line notice shown as a band on the customer
    /// menu pages (the restaurant form of the EC store's
    /// announcement band): opening hours, a seasonal note,
    /// a closure. Empty hides the band.
    #[serde(default)]
    pub customer_notice: String,
    /// Kitchen printer host (raw TCP).
    #[serde(default = "default_printer_host")]
    pub kitchen_printer_host: String,
    /// Counter (receipt) printer host.
    #[serde(default = "default_printer_host")]
    pub counter_printer_host: String,
    /// Raw TCP port both printers listen on.
    #[serde(default = "default_printer_port")]
    pub printer_port: u16,
    /// Raw TCP port for the kitchen printer only, when it
    /// differs from `printer_port` (the setup page has
    /// always carried per-station ports; the config file
    /// gains them too, Batch 3b). Absent keeps the shared
    /// port.
    #[serde(default)]
    pub kitchen_printer_port: Option<u16>,
    /// Raw TCP port for the counter printer only; see
    /// `kitchen_printer_port`.
    #[serde(default)]
    pub counter_printer_port: Option<u16>,
    /// Command format the kitchen printer speaks:
    /// "escpos" (Epson, the default) or "starprnt" (Star).
    #[serde(default = "default_printer_format")]
    pub kitchen_printer_format: String,
    /// Command format the counter printer speaks:
    /// "escpos" (Epson, the default) or "starprnt" (Star).
    #[serde(default = "default_printer_format")]
    pub counter_printer_format: String,
    /// Delivery channel the kitchen printer uses: "tcp"
    /// (the worker pushes to its host, the default) or
    /// "cloudprnt" (the printer polls this app — Star
    /// CloudPRNT, see docs/CLOUDPRNT.md).
    #[serde(default = "default_printer_channel")]
    pub kitchen_printer_channel: String,
    /// Delivery channel the counter printer uses; see
    /// `kitchen_printer_channel`.
    #[serde(default = "default_printer_channel")]
    pub counter_printer_channel: String,
    /// Paper width of the kitchen printer in millimetres:
    /// 80 (the default; 48 columns) or 58 (32 columns).
    /// The order slip is laid out to this width.
    #[serde(default = "default_printer_paper_mm")]
    pub kitchen_printer_paper_mm: u16,
    /// Paper width of the counter printer in millimetres;
    /// see `kitchen_printer_paper_mm`.
    #[serde(default = "default_printer_paper_mm")]
    pub counter_printer_paper_mm: u16,
    /// Ethernet MAC address of the kitchen printer, used
    /// to route its CloudPRNT polls to the kitchen
    /// station. Any common spelling is accepted (colons,
    /// dashes or bare hex, any case); empty disables
    /// CloudPRNT routing for the station.
    #[serde(default)]
    pub kitchen_printer_mac: String,
    /// Ethernet MAC address of the counter printer; see
    /// `kitchen_printer_mac`.
    #[serde(default)]
    pub counter_printer_mac: String,
    /// How long a CloudPRNT claim (a job offered to a
    /// printer, awaiting its fetch and confirmation) may
    /// sit unconfirmed before the job returns to the
    /// queue as a failed attempt. A lost confirmation is
    /// indistinguishable from a printer that died
    /// mid-job; the timeout is the shop's patience for
    /// the duplicate-versus-lost trade-off, so it is an
    /// operator knob, not a constant.
    #[serde(default = "default_cloudprnt_claim_timeout_secs")]
    pub cloudprnt_claim_timeout_secs: u64,
    /// How many outstanding form tickets one staff
    /// session keeps (the lost-update guard's transport;
    /// docs/LOCKING_INVENTORY.md). The tables list mints
    /// one ticket per row for its inline rename forms,
    /// so the cap must cover a whole list; beyond it the
    /// oldest render's ticket stops validating and its
    /// submit is refused as stale, which a page reload
    /// cures.
    #[serde(default = "default_form_ticket_limit")]
    pub form_ticket_limit: usize,
    /// CloudPRNT basic-auth user name. A credential: it
    /// comes from the CLOUDPRNT_USERNAME environment
    /// variable at load, never from config.toml.
    #[serde(skip)]
    pub cloudprnt_username: Option<String>,
    /// Square access token (sandbox or production). A
    /// credential: it comes from the SQUARE_ACCESS_TOKEN
    /// environment variable at load, never from config.toml.
    #[serde(skip)]
    pub square_access_token: Option<String>,
    /// Square location id the terminal checkout is created
    /// under (SQUARE_LOCATION_ID).
    #[serde(skip)]
    pub square_location_id: Option<String>,
    /// Square Terminal device id checkouts are pushed to
    /// (SQUARE_DEVICE_ID).
    #[serde(skip)]
    pub square_device_id: Option<String>,
    /// Square webhook signature key (SQUARE_WEBHOOK_SIGNATURE_KEY):
    /// verifies that a webhook really came from Square.
    #[serde(skip)]
    pub square_webhook_signature_key: Option<String>,
    /// `sandbox` or `production` (SQUARE_ENVIRONMENT);
    /// anything else counts as sandbox.
    #[serde(skip)]
    pub square_environment: Option<String>,
    /// Square API base URL override (SQUARE_API_BASE), for
    /// tests and the stub only; never set in production.
    #[serde(skip)]
    pub square_api_base: Option<String>,
    /// The public URL of the Square webhook endpoint,
    /// exactly as registered with Square
    /// (SQUARE_WEBHOOK_URL): webhook signatures are
    /// computed over this string, so it must match
    /// byte for byte.
    #[serde(skip)]
    pub square_webhook_url: Option<String>,
    /// Whether `X-Forwarded-For` / `X-Forwarded-Proto` from
    /// the peer are trusted (the AWS/ALB deployment). Read
    /// once at load from the TRUST_PROXY_HEADERS environment
    /// variable ("1" = trusted), never per request.
    #[serde(skip)]
    pub trust_proxy_headers: bool,
    /// How many trusted proxies append to `X-Forwarded-For`
    /// in front of the app (default 1: one ALB). The client
    /// address is the entry this many places from the right;
    /// anything further left was written by the client and
    /// is never trusted (app review H5).
    #[serde(default = "default_trusted_proxy_hops")]
    pub trusted_proxy_hops: usize,
    /// CloudPRNT basic-auth credential's second half
    /// (environment variable CLOUDPRNT_PASSWORD).
    #[serde(skip)]
    pub cloudprnt_credential: Option<String>,
    /// The public base URL of this app (no trailing slash):
    /// the address customers' phones reach. In the shop this
    /// is the LAN address; in dev, localhost.
    #[serde(default = "default_public_base_url")]
    pub public_base_url: String,
    /// Google Search Console's ownership token (the `content`
    /// value of its HTML tag), shown on the homepage; empty
    /// adds nothing.
    #[serde(default)]
    pub google_site_verification: String,
    /// Port the HTTP server listens on.
    pub port: u16,
    /// Database connection settings, without any password.
    pub database: Database,
    /// Directory for log files, relative to the workspace root when not absolute.
    #[serde(default = "default_log_dir")]
    pub log_dir: String,
    /// Directory for uploaded images (app review L5), served
    /// at `/assets/images/uploads/`. Relative to the workspace
    /// root when not absolute. Unset keeps today's place
    /// inside the asset tree, so nothing moves until the
    /// operator points it at a data directory.
    #[serde(default)]
    pub uploads_dir: Option<String>,
    /// Days of rotated log files to keep in `log_dir`
    /// (Pass 3, OBS-1); older files are deleted by the
    /// server's retention pass. Zero keeps everything.
    #[serde(default = "default_log_retention_days")]
    pub log_retention_days: u32,
    /// Stack size of each async worker thread, in MiB
    /// (release audit B6). Clamped to 2..=64; see
    /// [`Config::worker_stack_bytes`].
    #[serde(default = "default_worker_stack_mib")]
    pub worker_stack_mib: u32,
    /// Most connections the database pool opens. Clamped to
    /// 2..=100; see [`Config::db_pool_size`].
    #[serde(default = "default_db_max_connections")]
    pub db_max_connections: u32,
    /// Host/interface the HTTP server binds to.
    #[serde(default = "default_bind_host")]
    pub bind_host: String,
    /// Whether the session cookie carries the Secure flag: false for
    /// local HTTP, true behind TLS at the ALB.
    #[serde(default)]
    pub cookie_secure: bool,
    /// Database SSL mode: "disable" locally, "require" on RDS.
    #[serde(default = "default_db_ssl_mode")]
    pub db_ssl_mode: String,

    /// Longest edge, in pixels, of the thumbnail derivative
    /// generated beside an uploaded product image (PERF-7):
    /// the storefront's cards and the detail gallery strip
    /// serve it instead of the original. Zero skips the
    /// derivative.
    #[serde(default = "default_image_thumb_max_px")]
    pub image_thumb_max_px: u32,
    /// Longest edge, in pixels, of the medium derivative
    /// generated beside an uploaded product image (PERF-7):
    /// the detail page's main image serves it, and the
    /// original remains the lightbox view. Zero skips the
    /// derivative.
    #[serde(default = "default_image_medium_max_px")]
    pub image_medium_max_px: u32,
    /// JPEG quality (1-100) for derivatives of JPEG uploads
    /// (PERF-7): a JPEG original's derivatives stay JPEG,
    /// where a quality near 80 is visually transparent at
    /// card and detail sizes and far smaller than a lossless
    /// copy. PNG and WebP originals get lossless WebP
    /// derivatives instead, so transparency survives.
    #[serde(default = "default_image_jpeg_quality")]
    pub image_jpeg_quality: u8,
    /// Rows per page on the admin list screens.
    #[serde(default = "default_staff_per_page")]
    pub staff_per_page: i64,
    /// Consumption-tax fraction handling. RETAINED FOR
    /// COMPATIBILITY ONLY: displayed tax figures are pinned
    /// to the floor in code (M16, Basnet's OQ-1 ruling) and
    /// this value is no longer read; it is still validated
    /// so an existing config file keeps loading identically.
    #[serde(default = "default_tax_rounding")]
    pub tax_rounding: String,
    /// How long an admin session may sit idle before it
    /// expires, in the same duration form (for example
    /// "8h"; sliding, as the member session). Far shorter
    /// than the member span: the back office is the
    /// privileged surface.
    #[serde(default = "default_staff_session_ttl")]
    pub staff_session_ttl: String,
    /// How long a customer phone session may sit idle before
    /// it expires, in the same duration form (for example
    /// "12h"; sliding). A phone at a table keeps its table
    /// binding and language choice for the sitting; far longer
    /// than the staff span, because the phone is not a
    /// privileged surface.
    #[serde(default = "default_customer_session_ttl")]
    pub customer_session_ttl: String,
    /// How often the expired-session cleanup deletes
    /// session rows past their expiry, in the same
    /// duration form (for example "20m"). The lifetimes
    /// above decide when a session dies; this only
    /// decides how soon its row leaves the table.
    #[serde(default = "default_session_cleanup_interval")]
    pub session_cleanup_interval: String,
    /// Source IPs allowed to reach the `/admin` surface, as
    /// exact addresses or CIDR ranges (for example
    /// `"203.0.113.7"` or `"203.0.113.0/24"`), enforced by the
    /// admin IP guard before any session work. The default is
    /// loopback only: the back office stays unreachable from
    /// the network until the operator lists an address.
    #[serde(default = "default_staff_allowed_ips")]
    pub staff_allowed_ips: Vec<String>,
    /// Proxies whose `CF-Connecting-IP` header the staff IP
    /// guard trusts (exact addresses or CIDR ranges, same
    /// shape as `staff_allowed_ips`). Nothing is trusted by
    /// default, loopback included (release audit SEC-2: a
    /// same-host nginx or Caddy also connects from
    /// loopback and passes a client's header through). The
    /// Cloudflare tunnel setup lists `127.0.0.1` here and
    /// sets `trust_cf_connecting_ip`.
    #[serde(default)]
    pub trusted_proxy_ips: Vec<String>,
    /// Whether `CF-Connecting-IP` is honoured at all (from a
    /// peer in `trusted_proxy_ips`). Off by default; the
    /// TRUST_CF_CONNECTING_IP environment variable ("1")
    /// turns it on for the Cloudflare tunnel deployment.
    #[serde(default)]
    pub trust_cf_connecting_ip: bool,
    /// Whether Square terminal payments are approved for a
    /// production install (SQUARE_PAYMENTS_APPROVED="1").
    /// Off by default: the production gate refuses a Square
    /// configuration until the owner approves it (release
    /// audit B1).
    #[serde(skip)]
    pub square_payments_approved: bool,
}

/// Returns the default deployment environment: dev. A
/// deployment must opt into "production" explicitly, and
/// production opts into the deploy gate (RP-03).
fn default_environment() -> String {
    "dev".to_string()
}

/// Returns the default admin allowlist: this machine only.
/// The operator's own addresses are listed explicitly in
/// `config.toml`; until then the back office is local-only.
fn default_staff_allowed_ips() -> Vec<String> {
    vec!["127.0.0.1".to_string(), "::1".to_string()]
}

/// Returns the default consumption-tax rounding mode: floor
/// (切り捨て), the Japanese invoice convention.
fn default_tax_rounding() -> String {
    "floor".to_string()
}

/// Returns the default admin session idle lifetime:
/// twenty minutes, the same fallback as the member
/// lifetime; the deployed config.toml sets the back
/// office's real lifetime.
fn default_staff_session_ttl() -> String {
    "20m".to_string()
}

/// Returns the default expired-session cleanup interval:
/// twenty minutes, so a dead session's row never lingers
/// long in the store's largest table.
/// Returns the default customer session idle lifetime: 12h.
fn default_public_base_url() -> String {
    "http://127.0.0.1:3200".to_string()
}

fn default_shop_name() -> String {
    "TIMuRu".to_string()
}

/// Localhost: the dev default reaches a capture listener, and
/// in the shop the server PC sits beside the printers — the
/// real LAN addresses go into config.toml at deploy time.
fn default_printer_host() -> String {
    "127.0.0.1".to_string()
}

fn default_printer_port() -> u16 {
    9100
}

/// Returns the default printer command format: ESC/POS, the
/// long-standing single format from before StarPRNT support.
fn default_printer_format() -> String {
    "escpos".to_string()
}

/// Returns the default printer delivery channel: TCP
/// push, the only channel that existed before CloudPRNT.
fn default_printer_channel() -> String {
    "tcp".to_string()
}

/// Returns the default paper width: 80mm, the roll both
/// supported printer families take.
fn default_printer_paper_mm() -> u16 {
    80
}

/// Returns the default CloudPRNT claim timeout: ten
/// minutes — far longer than a healthy print cycle
/// (seconds), short enough that a genuinely lost job is
/// back in the retry flow within one service rush.
/// Returns the default form-ticket cap: the value the
/// cap carried as a bare constant before it became a
/// named setting (CR-29).
fn default_form_ticket_limit() -> usize {
    1024
}

fn default_cloudprnt_claim_timeout_secs() -> u64 {
    600
}

fn default_customer_session_ttl() -> String {
    "12h".to_string()
}

fn default_session_cleanup_interval() -> String {
    "20m".to_string()
}

/// Database connection settings from `config.toml`.
///
/// The password is absent on purpose: it comes from the
/// `DB_PASSWORD` environment variable, so no secret is committed.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Database {
    /// Database host, for example localhost.
    pub host: String,
    /// Database port, 5432 for PostgreSQL.
    pub port: u16,
    /// Database name.
    pub name: String,
    /// Database user.
    pub user: String,
    /// Runtime database user: the least-privilege role the
    /// server connects as once migrations have run as `user`
    /// (the owner). Its password comes from the
    /// `APP_DB_PASSWORD` environment variable.
    #[serde(default = "default_db_app_user")]
    pub app_user: String,
}

impl Config {
    /// The admin session idle lifetime as a duration,
    /// parsed from `staff_session_ttl`. Same load-time
    /// validation guarantee as the member lifetime.
    pub fn staff_session_ttl_duration(&self) -> std::time::Duration {
        parse_ttl(&self.staff_session_ttl).expect("staff_session_ttl validated at load")
    }

    /// The customer session idle lifetime as a duration,
    /// parsed from `customer_session_ttl`. Same load-time
    /// validation guarantee as the staff lifetime.
    pub fn customer_session_ttl_duration(&self) -> std::time::Duration {
        parse_ttl(&self.customer_session_ttl).expect("customer_session_ttl validated at load")
    }

    /// The TCP endpoint for a print target ("kitchen" or
    /// "counter"): (host, port) from the printer fields.
    pub fn printer_endpoint(&self, target: &str) -> (String, u16) {
        let (host, port) = if target == "counter" {
            (self.counter_printer_host.clone(), self.counter_printer_port)
        } else {
            (self.kitchen_printer_host.clone(), self.kitchen_printer_port)
        };
        (host, port.unwrap_or(self.printer_port))
    }

    /// The command format for a print target ("counter"
    /// uses the counter printer's format, everything else
    /// the kitchen's), mirroring `printer_endpoint`.
    pub fn printer_format(&self, target: &str) -> PrinterFormat {
        let configured = match target {
            "counter" => &self.counter_printer_format,
            _ => &self.kitchen_printer_format,
        };
        PrinterFormat::from_config(configured)
    }

    /// The paper width in millimetres for a print target
    /// ("counter" uses the counter printer's, everything
    /// else the kitchen's), mirroring `printer_format`.
    pub fn printer_paper_mm(&self, target: &str) -> u16 {
        match target {
            "counter" => self.counter_printer_paper_mm,
            _ => self.kitchen_printer_paper_mm,
        }
    }

    /// The delivery channel for a print target ("counter"
    /// uses the counter printer's channel, everything
    /// else the kitchen's), mirroring `printer_format`.
    pub fn printer_channel(&self, target: &str) -> PrinterChannel {
        let configured = match target {
            "counter" => &self.counter_printer_channel,
            _ => &self.kitchen_printer_channel,
        };
        PrinterChannel::from_config(configured)
    }

    /// The station ("kitchen" or "counter") a CloudPRNT
    /// client's MAC address belongs to, from the
    /// configured printer MAC addresses; `None` when the
    /// address is not a configured printer.
    pub fn station_for_mac(&self, presented: &str) -> Option<&'static str> {
        station_for_mac_in(
            &self.kitchen_printer_mac,
            &self.counter_printer_mac,
            presented,
        )
    }

    /// Whether CloudPRNT basic-auth credentials are
    /// configured (both halves present). Without them the
    /// CloudPRNT endpoint refuses every request: an
    /// unauthenticated print endpoint on the public
    /// internet would let anyone drain the job queue.
    pub fn cloudprnt_auth_configured(&self) -> bool {
        self.cloudprnt_username.is_some() && self.cloudprnt_credential.is_some()
    }

    /// Whether Square terminal payments are configured
    /// (token, location and device all present). Without
    /// them the bill page offers record-only card exactly
    /// as before: no half-enabled payment state.
    pub fn square_configured(&self) -> bool {
        self.square_access_token.is_some()
            && self.square_location_id.is_some()
            && self.square_device_id.is_some()
    }

    /// The Square API base URL: the explicit override when
    /// set (tests/stub), else the sandbox or production
    /// endpoint by SQUARE_ENVIRONMENT.
    pub fn square_base_url(&self) -> &str {
        if let Some(base) = &self.square_api_base {
            return base;
        }
        if self.square_environment.as_deref() == Some("production") {
            "https://connect.squareup.com"
        } else {
            "https://connect.squareupsandbox.com"
        }
    }

    /// The expired-session cleanup interval as a
    /// duration, parsed from `session_cleanup_interval`.
    /// Same load-time validation guarantee as the
    /// session lifetimes.
    pub fn session_cleanup_interval_duration(&self) -> std::time::Duration {
        parse_ttl(&self.session_cleanup_interval)
            .expect("session_cleanup_interval validated at load")
    }

    /// Checks the loaded values whose meaning the code assumes.
    ///
    /// The stringly-typed settings are the dangerous ones: an
    /// unrecognised `db_ssl_mode` reads as "disable" and an
    /// unrecognised `tax_rounding` as "floor" at their use sites,
    /// so a typo would silently weaken the deployment. Page sizes
    /// are divisors as well as limits, so they must be positive.
    ///
    /// # Panics
    ///
    /// Panics naming the offending key: a misconfigured
    /// deployment must not start silently.
    /// Whether this installation runs with the production
    /// gate (`environment = "production"`).
    #[must_use]
    pub fn is_production(&self) -> bool {
        self.environment == "production"
    }

    /// The worker thread stack in bytes: `worker_stack_mib`
    /// clamped to 2..=64 MiB, so a typo cannot leave the
    /// runtime with a useless or enormous stack.
    #[must_use]
    pub fn worker_stack_bytes(&self) -> usize {
        clamp_stack_mib(self.worker_stack_mib) * 1024 * 1024
    }

    /// The database pool size: `db_max_connections` clamped
    /// to 2..=100.
    #[must_use]
    pub fn db_pool_size(&self) -> u32 {
        clamp_pool_size(self.db_max_connections)
    }

    pub fn validate(&self) {
        let mut problems: Vec<String> = Vec::new();
        if !matches!(self.db_ssl_mode.as_str(), "disable" | "require") {
            problems.push(format!(
                "db_ssl_mode must be \"disable\" or \"require\", got \"{}\"",
                self.db_ssl_mode
            ));
        }
        if !matches!(self.tax_rounding.as_str(), "floor" | "round" | "ceil") {
            problems.push(format!(
                "tax_rounding must be \"floor\", \"round\" or \"ceil\", got \"{}\"",
                self.tax_rounding
            ));
        }
        if !matches!(self.environment.as_str(), "dev" | "production") {
            problems.push(format!(
                "environment must be \"dev\" or \"production\", got \"{}\"",
                self.environment
            ));
        }
        if self.environment == "production" {
            problems.extend(production_problems(
                &self.staff_allowed_ips,
                self.cookie_secure,
                &self.public_base_url,
            ));
            problems.extend(square_production_problems(
                self.square_access_token.is_some()
                    || self.square_location_id.is_some()
                    || self.square_device_id.is_some(),
                self.square_payments_approved,
                self.square_api_base.as_deref(),
            ));
            problems.extend(path_production_problems(
                &self.log_dir,
                self.uploads_dir.as_deref(),
            ));
        }
        problems.extend(printer_string_problems(
            &self.kitchen_printer_format,
            &self.counter_printer_format,
            &self.kitchen_printer_channel,
            &self.counter_printer_channel,
        ));
        for (field, value) in [
            ("kitchen_printer_paper_mm", self.kitchen_printer_paper_mm),
            ("counter_printer_paper_mm", self.counter_printer_paper_mm),
        ] {
            if !matches!(value, 58 | 80) {
                problems.push(format!("{field} must be 58 or 80, got {value}"));
            }
        }
        if !matches!(self.yen_symbol.as_str(), "￥" | "円") {
            problems.push(format!(
                "yen_symbol must be \"￥\" or \"円\", got \"{}\"",
                self.yen_symbol
            ));
        }
        if self.staff_per_page < 1 {
            problems.push(format!(
                "staff_per_page must be at least 1, got {}",
                self.staff_per_page
            ));
        }
        if self.cloudprnt_claim_timeout_secs == 0 {
            problems.push("cloudprnt_claim_timeout_secs must be at least 1".to_string());
        }
        if self.form_ticket_limit < 1 {
            problems.push("form_ticket_limit must be at least 1".to_string());
        }
        for (key, value) in [
            ("staff_session_ttl", &self.staff_session_ttl),
            ("customer_session_ttl", &self.customer_session_ttl),
            ("session_cleanup_interval", &self.session_cleanup_interval),
        ] {
            if parse_ttl(value).is_none() {
                problems.push(format!(
                    "{key} must be a duration like \"30m\", \"8h\" or \"14d\", got \"{value}\""
                ));
            }
        }
        // Printer MACs are held to the setup page's
        // standard (CR-11): the page validates these at
        // save time, so the config file must too — a
        // mis-typed MAC fails the boot instead of
        // silently never routing, a CloudPRNT station
        // without a MAC could never be recognised, and
        // the same MAC on both stations would route
        // every poll to the kitchen (the matcher's
        // first hit).
        for (field, mac) in [
            ("kitchen_printer_mac", &self.kitchen_printer_mac),
            ("counter_printer_mac", &self.counter_printer_mac),
        ] {
            if !mac.is_empty() && normalise_mac(mac).len() != 12 {
                problems.push(format!(
                    "{field} is not a recognisable MAC address: {mac:?}"
                ));
            }
        }
        for (station, channel, mac) in [
            (
                "kitchen",
                &self.kitchen_printer_channel,
                &self.kitchen_printer_mac,
            ),
            (
                "counter",
                &self.counter_printer_channel,
                &self.counter_printer_mac,
            ),
        ] {
            if channel == "cloudprnt" && mac.is_empty() {
                problems.push(format!(
                    "{station}_printer_channel is \"cloudprnt\" but {station}_printer_mac is empty; \
                     the printer could never be recognised"
                ));
            }
        }
        let kitchen_mac = normalise_mac(&self.kitchen_printer_mac);
        let counter_mac = normalise_mac(&self.counter_printer_mac);
        if !kitchen_mac.is_empty() && kitchen_mac == counter_mac {
            problems.push(
                "kitchen_printer_mac and counter_printer_mac are the same address; \
                 polls from it would all route to the kitchen"
                    .to_string(),
            );
        }
        if !problems.is_empty() {
            for problem in &problems {
                eprintln!("Invalid configuration: {problem}");
            }
            panic!("Invalid configuration");
        }
    }

    /// The bootstrap staff account's email from `STAFF_EMAIL`, when set and
    /// non-empty.
    pub fn staff_email(&self) -> Option<String> {
        non_empty_env("STAFF_EMAIL")
    }

    /// The bootstrap staff account's password from `STAFF_PASSWORD`, when
    /// set and non-empty.
    pub fn staff_password(&self) -> Option<String> {
        non_empty_env("STAFF_PASSWORD")
    }

    /// The bootstrap staff account's display name from `STAFF_DISPLAY_NAME`,
    /// defaulting to Manager when unset.
    ///
    /// The `staff` table requires a display name, which the spec's
    /// email/password pair does not provide.
    pub fn staff_display_name(&self) -> String {
        non_empty_env("STAFF_DISPLAY_NAME").unwrap_or_else(|| "Manager".to_string())
    }
}

/// Reads an environment variable, treating an empty value as
/// unset, so a blank secret fails validation instead of becoming
/// an empty credential.
fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// The single shared config instance, loaded on first access.
///
/// # Panics
///
/// Panics when `config.toml` is missing or invalid: a misconfigured
/// deployment must not start silently.
pub static CONFIG: LazyLock<Config> = LazyLock::new(|| {
    // CONFIG_PATH wins when set: the deployed binary runs away from
    // the build workspace, where the compile-time path would not exist.
    let config_path = std::env::var_os("CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
            let workspace_root = manifest_dir.parent().unwrap_or(manifest_dir);
            workspace_root.join("config.toml")
        });

    eprintln!("Loading configuration file: {}", config_path.display());

    let text = fs::read_to_string(&config_path).unwrap_or_else(|e| {
        eprintln!(
            "Failed to read configuration file {}: {}",
            config_path.display(),
            e
        );
        panic!("Unable to continue without configuration");
    });

    let config: Config = toml::from_str(&text).unwrap_or_else(|e| {
        eprintln!(
            "Failed to parse configuration file {}: {}",
            config_path.display(),
            e
        );
        panic!("Invalid configuration");
    });

    let mut config = config;
    config.cloudprnt_username = non_empty_env("CLOUDPRNT_USERNAME");
    config.cloudprnt_credential = non_empty_env("CLOUDPRNT_PASSWORD");
    config.square_access_token = non_empty_env("SQUARE_ACCESS_TOKEN");
    config.square_location_id = non_empty_env("SQUARE_LOCATION_ID");
    config.square_device_id = non_empty_env("SQUARE_DEVICE_ID");
    config.square_webhook_signature_key = non_empty_env("SQUARE_WEBHOOK_SIGNATURE_KEY");
    config.square_environment = non_empty_env("SQUARE_ENVIRONMENT");
    config.square_api_base = non_empty_env("SQUARE_API_BASE");
    config.square_webhook_url = non_empty_env("SQUARE_WEBHOOK_URL");
    config.trust_proxy_headers = std::env::var("TRUST_PROXY_HEADERS").as_deref() == Ok("1");
    if std::env::var("TRUST_CF_CONNECTING_IP").as_deref() == Ok("1") {
        config.trust_cf_connecting_ip = true;
    }
    config.square_payments_approved =
        std::env::var("SQUARE_PAYMENTS_APPROVED").as_deref() == Ok("1");
    config.validate();
    eprintln!("Loaded configuration from {}", config_path.display());
    config
});

/// Parses a TTL setting: a positive integer with one unit
/// suffix — `s` seconds, `m` minutes, `h` hours, `d` days
/// ("30m", "8h", "14d"). `None` for anything else, zero
/// included: a zero lifetime would expire every session on
/// sight, which reads as a typo, never an intent.
pub fn parse_ttl(value: &str) -> Option<std::time::Duration> {
    let (digits, unit_secs) = match value.as_bytes().last()? {
        b's' => (&value[..value.len() - 1], 1),
        b'm' => (&value[..value.len() - 1], 60),
        b'h' => (&value[..value.len() - 1], 3_600),
        b'd' => (&value[..value.len() - 1], 86_400),
        _ => return None,
    };
    let amount: u64 = digits.parse().ok()?;
    if amount == 0 {
        return None;
    }
    Some(std::time::Duration::from_secs(
        amount.checked_mul(unit_secs)?,
    ))
}

/// The production deploy gate (RP-03): the postures that
/// are fine on a dev box and dangerous on the public
/// internet, returned as validation problems. A production
/// config that has closed all three gets an empty list.
fn production_problems(
    staff_allowed_ips: &[String],
    cookie_secure: bool,
    public_base_url: &str,
) -> Vec<String> {
    let mut problems = Vec::new();
    // SEC-18: not only the literal wildcards. Any range wider
    // than /8 (IPv4) or /32 (IPv6) is refused, so splits such
    // as 0.0.0.0/1 + 128.0.0.0/1 cannot open the surface. The
    // only exceptions are the full wildcards 0.0.0.0/0 and
    // ::/0, which the owner may set as a deliberate posture.
    let broad: Vec<&str> = staff_allowed_ips
        .iter()
        .map(String::as_str)
        .filter(|entry| allowlist_entry_too_broad(entry))
        .collect();
    if !broad.is_empty() {
        problems.push(format!(
            "staff_allowed_ips has entries wider than /8 (IPv4) or /32 (IPv6) \
             while environment is \"production\": {}; scope the staff allowlist \
             to the shop's addresses, or set both 0.0.0.0/0 and ::/0 to open every address",
            broad.join(", ")
        ));
    }
    if !cookie_secure {
        problems.push(
            "cookie_secure is false while environment is \"production\"; \
             session cookies would travel without the Secure flag"
                .to_string(),
        );
    }
    if is_loopback_base_url(public_base_url) {
        problems.push(format!(
            "public_base_url is loopback ({public_base_url}) while environment \
             is \"production\"; addresses given to customers' phones would \
             point at the server itself"
        ));
    }
    problems
}

/// The production gate's path checks (release audit B6): a
/// relative path resolves against the build machine's
/// source tree, which does not exist on the shop's host, so
/// production names its log and upload directories
/// absolutely. (`ASSETS_DIR` is an environment value; the
/// server checks it at startup.)
fn path_production_problems(log_dir: &str, uploads_dir: Option<&str>) -> Vec<String> {
    let mut problems = Vec::new();
    if !std::path::Path::new(log_dir.trim()).is_absolute() {
        problems.push(format!(
            "log_dir is not an absolute path ({log_dir}) while environment is \
             \"production\"; name the host's log directory, e.g. /var/log/timuru"
        ));
    }
    match uploads_dir.map(str::trim).filter(|dir| !dir.is_empty()) {
        Some(dir) if std::path::Path::new(dir).is_absolute() => {}
        Some(dir) => problems.push(format!(
            "uploads_dir is not an absolute path ({dir}) while environment is \
             \"production\"; name the host's upload directory, e.g. /var/lib/timuru/uploads"
        )),
        None => problems.push(
            "uploads_dir is unset while environment is \"production\"; uploaded \
             photos would land inside the release bundle and be lost on the next \
             deploy"
                .to_string(),
        ),
    }
    problems
}

/// `db_max_connections` clamped to 2..=100.
fn clamp_pool_size(size: u32) -> u32 {
    size.clamp(2, 100)
}

/// `worker_stack_mib` clamped to 2..=64, as a byte-count base.
fn clamp_stack_mib(mib: u32) -> usize {
    usize::try_from(mib.clamp(2, 64)).unwrap_or(8)
}

/// Whether one allowlist entry covers more than a /8 (IPv4)
/// or a /32 (IPv6). A bare address is a single host. The only
/// exceptions are the full wildcards 0.0.0.0/0 and ::/0,
/// allowed as a deliberate owner posture (each opens its own
/// address family only); every other wider range stays
/// refused, so a split pair such as 0.0.0.0/1 + 128.0.0.0/1
/// cannot quietly add up to the same surface.
fn allowlist_entry_too_broad(entry: &str) -> bool {
    let Some((address, prefix)) = entry.trim().split_once('/') else {
        return false;
    };
    let Ok(prefix) = prefix.trim().parse::<u8>() else {
        return false;
    };
    match address.trim().parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(addr)) => prefix < 8 && !(prefix == 0 && addr.is_unspecified()),
        Ok(std::net::IpAddr::V6(addr)) => prefix < 32 && !(prefix == 0 && addr.is_unspecified()),
        Err(_) => false,
    }
}

/// The production gate's Square checks (release audit B1):
/// Square stays off in production until the owner approves
/// it, and the API base override (tests and the stub only)
/// is never allowed there, approved or not, because the
/// access token would be sent to that host.
fn square_production_problems(
    square_configured: bool,
    approved: bool,
    api_base: Option<&str>,
) -> Vec<String> {
    let mut problems = Vec::new();
    if square_configured && !approved {
        problems.push(
            "Square is configured (SQUARE_ACCESS_TOKEN, SQUARE_LOCATION_ID or \
             SQUARE_DEVICE_ID) while environment is \"production\", but Square \
             payments are not approved for production (SQUARE_PAYMENTS_APPROVED)"
                .to_string(),
        );
    }
    if let Some(base) = api_base {
        problems.push(format!(
            "SQUARE_API_BASE is set ({base}) while environment is \"production\"; \
             the override is for tests and the stub only"
        ));
    }
    problems
}

/// Whether a base URL's host is this machine: a loopback
/// IP (127.0.0.0/8 or ::1) or "localhost".
fn is_loopback_base_url(url: &str) -> bool {
    let after_scheme = url.split("://").nth(1).unwrap_or(url);
    // A bracketed IPv6 host is read to its closing bracket
    // first: splitting on ':' would shred it.
    let host = if let Some(bracketed) = after_scheme.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or_default()
    } else {
        after_scheme
            .split(['/', ':', '?', '#'])
            .next()
            .unwrap_or_default()
    };
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::{
        PrinterChannel, PrinterFormat, clamp_pool_size, clamp_stack_mib, is_loopback_base_url,
        parse_ttl, path_production_problems, printer_string_problems, production_problems,
        square_production_problems, station_for_mac_in,
    };
    use std::time::Duration;

    #[test]
    fn parses_each_unit() {
        assert_eq!(parse_ttl("45s"), Some(Duration::from_secs(45)));
        assert_eq!(parse_ttl("30m"), Some(Duration::from_secs(1_800)));
        assert_eq!(parse_ttl("8h"), Some(Duration::from_secs(28_800)));
        assert_eq!(parse_ttl("14d"), Some(Duration::from_secs(1_209_600)));
    }

    #[test]
    fn rejects_anything_else() {
        assert_eq!(parse_ttl(""), None);
        assert_eq!(parse_ttl("14"), None);
        assert_eq!(parse_ttl("14x"), None);
        assert_eq!(parse_ttl("0m"), None);
        assert_eq!(parse_ttl("-5m"), None);
        assert_eq!(parse_ttl("1.5h"), None);
    }

    #[test]
    fn printer_format_resolves_starprnt_only_on_the_exact_string() {
        assert_eq!(
            PrinterFormat::from_config("starprnt"),
            PrinterFormat::StarPrnt
        );
        assert_eq!(PrinterFormat::from_config("escpos"), PrinterFormat::EscPos);
        // A typo or an empty value degrades to ESC/POS,
        // never to a startup failure.
        assert_eq!(PrinterFormat::from_config("star"), PrinterFormat::EscPos);
        assert_eq!(PrinterFormat::from_config(""), PrinterFormat::EscPos);
    }

    #[test]
    fn printer_channel_resolves_cloudprnt_only_on_the_exact_string() {
        assert_eq!(
            PrinterChannel::from_config("cloudprnt"),
            PrinterChannel::CloudPrnt
        );
        assert_eq!(PrinterChannel::from_config("tcp"), PrinterChannel::Tcp);
        // A typo or an empty value degrades to TCP push,
        // never to a startup failure.
        assert_eq!(PrinterChannel::from_config("cloud"), PrinterChannel::Tcp);
        assert_eq!(PrinterChannel::from_config(""), PrinterChannel::Tcp);
    }

    #[test]
    fn printer_strings_must_be_exact() {
        // The live spellings pass clean.
        assert!(printer_string_problems("escpos", "starprnt", "tcp", "cloudprnt").is_empty());
        // A typo in any one of the four is named, value included.
        let problems = printer_string_problems("star", "escpos", "tcp", "cloudprnt");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("kitchen_printer_format"));
        assert!(problems[0].contains("\"star\""));
        let problems = printer_string_problems("escpos", "escpos", "tcp", "cloud");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("counter_printer_channel"));
        assert!(problems[0].contains("\"cloud\""));
    }

    #[test]
    fn production_gate_flags_each_open_posture() {
        let open = vec!["0.0.0.0/1".to_string(), "::/1".to_string()];
        let scoped = vec!["203.0.113.7".to_string()];
        // An open posture trips all three checks.
        assert_eq!(
            production_problems(&open, false, "http://127.0.0.1:3200").len(),
            3
        );
        // A scoped production config passes clean.
        assert!(production_problems(&scoped, true, "https://shop.example.jp").is_empty());
        // Each posture trips on its own.
        assert_eq!(
            production_problems(&scoped, false, "https://shop.example.jp").len(),
            1
        );
        assert_eq!(
            production_problems(&scoped, true, "http://localhost:3200").len(),
            1
        );
        assert_eq!(
            production_problems(&open, true, "https://shop.example.jp").len(),
            1
        );
    }

    /// SF-25: split wildcards and any range wider than /8
    /// (v4) or /32 (v6) are refused and named; a shop range
    /// passes, and so do the full wildcards 0.0.0.0/0 and ::/0
    /// (SF-25b), the owner's deliberate exceptions.
    #[test]
    fn production_gate_refuses_broad_ranges() {
        let split = vec!["0.0.0.0/1".to_string(), "128.0.0.0/1".to_string()];
        let problems = production_problems(&split, true, "https://shop.example.jp");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("0.0.0.0/1") && problems[0].contains("128.0.0.0/1"));
        let broad_v4 = vec!["0.0.0.0/7".to_string()];
        assert_eq!(
            production_problems(&broad_v4, true, "https://shop.example.jp").len(),
            1
        );
        for v6 in ["2001:db8::/16", "::/1", "8000::/1"] {
            let problems = production_problems(&[v6.to_string()], true, "https://shop.example.jp");
            assert_eq!(problems.len(), 1, "{v6}");
            assert!(problems[0].contains(v6));
        }
        for open in ["0.0.0.0/0", "::/0"] {
            let alone = [open.to_string()];
            assert!(production_problems(&alone, true, "https://shop.example.jp").is_empty());
        }
        let ok = vec![
            "203.0.113.0/24".to_string(),
            "10.0.0.0/8".to_string(),
            "0.0.0.0/0".to_string(),
            "::/0".to_string(),
            "2001:db8::/48".to_string(),
            "198.51.100.7".to_string(),
        ];
        assert!(production_problems(&ok, true, "https://shop.example.jp").is_empty());
    }

    /// SF-26: Square needs approval in production; the API
    /// base override is refused there in every case.
    #[test]
    fn production_gate_square_rules() {
        assert_eq!(square_production_problems(true, false, None).len(), 1);
        assert!(square_production_problems(true, true, None).is_empty());
        assert!(square_production_problems(false, false, None).is_empty());
        assert_eq!(
            square_production_problems(true, true, Some("http://127.0.0.1:9")).len(),
            1
        );
        assert_eq!(
            square_production_problems(false, false, Some("http://x")).len(),
            1
        );
    }

    /// OR-06 (WORKBOOK_OPERABLE_RELEASE): production names
    /// its log and upload directories absolutely.
    #[test]
    fn production_gate_paths() {
        let problems = path_production_problems("logs", None);
        assert_eq!(problems.len(), 2);
        assert!(problems[0].contains("log_dir"));
        assert!(problems[1].contains("uploads_dir"));
        assert_eq!(
            path_production_problems("/var/log/timuru", Some("uploads")).len(),
            1
        );
        assert!(path_production_problems("/var/log/timuru", Some("/var/lib/timuru/up")).is_empty());
        assert_eq!(
            path_production_problems("/var/log/timuru", Some("  ")).len(),
            1
        );
    }

    /// OR-02: the stack is clamped to 2..=64 MiB.
    #[test]
    fn worker_stack_clamps() {
        assert_eq!(clamp_stack_mib(8), 8);
        assert_eq!(clamp_stack_mib(0), 2);
        assert_eq!(clamp_stack_mib(1), 2);
        assert_eq!(clamp_stack_mib(999), 64);
        assert_eq!(clamp_pool_size(15), 15);
        assert_eq!(clamp_pool_size(0), 2);
        assert_eq!(clamp_pool_size(1000), 100);
    }

    #[test]
    fn loopback_base_url_detection() {
        assert!(is_loopback_base_url("http://127.0.0.1:3200"));
        assert!(is_loopback_base_url("http://localhost"));
        assert!(is_loopback_base_url("http://[::1]:3200"));
        assert!(!is_loopback_base_url("https://shop.example.jp"));
        assert!(!is_loopback_base_url("http://192.168.1.10:3200"));
    }

    #[test]
    fn mac_matching_ignores_spelling_and_never_matches_empty() {
        let kitchen = "00:11:62:0D:82:98";
        let counter = "00-11-62-0d-82-99";
        // The printer's lowercase colon spelling matches
        // the config's mixed-case one, and vice versa.
        assert_eq!(
            station_for_mac_in(kitchen, counter, "00:11:62:0d:82:98"),
            Some("kitchen")
        );
        assert_eq!(
            station_for_mac_in(kitchen, counter, "0011620D8299"),
            Some("counter")
        );
        // An unconfigured address belongs to no station.
        assert_eq!(
            station_for_mac_in(kitchen, counter, "00:11:62:0d:82:97"),
            None
        );
        // An empty configured MAC never matches, and an
        // empty presented MAC matches nothing.
        assert_eq!(station_for_mac_in("", "", "00:11:62:0d:82:98"), None);
        assert_eq!(station_for_mac_in(kitchen, counter, ""), None);
    }
}
