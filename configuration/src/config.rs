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

/// Which half of the application this process runs (the
/// Session 7 role split, for running more than one process
/// against one database): everything, HTTP only, or
/// background tasks only. Background tasks are written to
/// be safe under several processes regardless (atomic
/// claims, advisory locks); the role exists so a deployment
/// can scale the halves independently, not to make them
/// correct.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppRole {
    /// HTTP and background tasks: the single-server setup.
    #[default]
    All,
    /// HTTP only: no background task starts in this process.
    Web,
    /// Background tasks only: no HTTP listener is bound.
    Worker,
}

impl AppRole {
    /// Whether this process serves HTTP.
    pub fn serves_http(&self) -> bool {
        matches!(self, Self::All | Self::Web)
    }

    /// Whether this process runs the background tasks.
    pub fn runs_tasks(&self) -> bool {
        matches!(self, Self::All | Self::Worker)
    }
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
    /// Which half of the application this process runs; see
    /// [`AppRole`]. Absent means `all` — one process doing
    /// everything, as before the split existed.
    #[serde(default)]
    pub app_role: AppRole,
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
    /// Kitchen printer host (ESC/POS over raw TCP).
    #[serde(default = "default_printer_host")]
    pub kitchen_printer_host: String,
    /// Counter (receipt) printer host.
    #[serde(default = "default_printer_host")]
    pub counter_printer_host: String,
    /// Raw TCP port both printers listen on.
    #[serde(default = "default_printer_port")]
    pub printer_port: u16,
    /// KOMOJU secret key (Session 5, payments). A secret: it
    /// comes from the KOMOJU_SECRET_KEY environment variable
    /// at load, never from config.toml.
    #[serde(skip)]
    pub komoju_secret_key: Option<String>,
    /// KOMOJU public key (KOMOJU_PUBLIC_KEY).
    #[serde(skip)]
    pub komoju_public_key: Option<String>,
    /// KOMOJU webhook signing secret (KOMOJU_WEBHOOK_SECRET).
    #[serde(skip)]
    pub komoju_webhook_secret: Option<String>,
    /// KOMOJU API base URL override (tests / staging); the
    /// production default applies when absent.
    #[serde(default)]
    pub komoju_api_base_url: Option<String>,
    /// The public base URL of this app (no trailing slash),
    /// used to build payment return URLs. In the shop this is
    /// the LAN address phones reach; in dev, localhost.
    #[serde(default = "default_public_base_url")]
    pub public_base_url: String,
    /// Port the HTTP server listens on.
    pub port: u16,
    /// Database connection settings, without any password.
    pub database: Database,
    /// Directory for log files, relative to the workspace root when not absolute.
    #[serde(default = "default_log_dir")]
    pub log_dir: String,
    /// Days of rotated log files to keep in `log_dir`
    /// (Pass 3, OBS-1); older files are deleted by the
    /// server's retention pass. Zero keeps everything.
    #[serde(default = "default_log_retention_days")]
    pub log_retention_days: u32,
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
    /// shape as `staff_allowed_ips`). Loopback peers are
    /// always trusted — cloudflared runs on the same host in
    /// the tunnel setup — so this list only names proxies on
    /// OTHER hosts. Empty by default: a `CF-Connecting-IP`
    /// header from anywhere else is ignored, because on the
    /// in-shop LAN any client could otherwise forge it and
    /// walk past the allowlist (audit S1).
    #[serde(default)]
    pub trusted_proxy_ips: Vec<String>,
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
    "レストラン".to_string()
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

    /// The expired-session cleanup interval as a
    /// duration, parsed from `session_cleanup_interval`.
    /// Same load-time validation guarantee as the
    /// session lifetimes.
    /// The TCP endpoint for a print target ("kitchen" or
    /// "counter"): (host, port) from the printer fields.
    /// Whether the KOMOJU keys for hosted payments are all
    /// present (Session 5). Absent keys disable the prepay
    /// choice and the payment endpoints answer 404-ish
    /// refusals rather than half-working flows.
    pub fn komoju_configured(&self) -> bool {
        self.komoju_secret_key.is_some() && self.komoju_webhook_secret.is_some()
    }

    /// The KOMOJU API base URL (no trailing slash).
    pub fn komoju_api_base_url(&self) -> String {
        self.komoju_api_base_url
            .clone()
            .unwrap_or_else(|| "https://komoju.com".to_string())
    }

    pub fn printer_endpoint(&self, target: &str) -> (String, u16) {
        let host = if target == "counter" {
            self.counter_printer_host.clone()
        } else {
            self.kitchen_printer_host.clone()
        };
        (host, self.printer_port)
    }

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
    config.komoju_secret_key = non_empty_env("KOMOJU_SECRET_KEY");
    config.komoju_public_key = non_empty_env("KOMOJU_PUBLIC_KEY");
    config.komoju_webhook_secret = non_empty_env("KOMOJU_WEBHOOK_SECRET");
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

#[cfg(test)]
mod tests {
    use super::parse_ttl;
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
}
