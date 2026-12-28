//! Database setup for the restaurant order system.
//!
//! Builds the shared pool (config plus the `DB_PASSWORD` environment
//! variable) and applies pending migrations at startup.

use sqlx::ConnectOptions;
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};

use crate::config::CONFIG;

/// Longest wait for a pooled connection before the caller fails.
///
/// sqlx bounds the whole acquisition — free-connection wait, idle
/// ping, new connection — by this one deadline. One request stacks
/// several acquisitions (session load, queries, session save), so
/// this per-acquire bound caps page latency when the database is
/// stopped or unreachable: at 2 s the deepest chain fails in about
/// 10 s instead of hanging past 45 s on sqlx's 30 s default.
const ACQUIRE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

/// Builds the pool options every pool in this app uses.
///
/// One helper, so a future second pool cannot drift to different
/// bounds; today [`init_pool`] creates the only pool and both
/// session layers clone it. 15 connections serve page queries, the
/// session store and search transactions together by default;
/// `db_max_connections` in the config changes it (release
/// audit B6).
fn pool_options() -> PgPoolOptions {
    PgPoolOptions::new()
        .max_connections(CONFIG.db_pool_size())
        .acquire_timeout(ACQUIRE_TIMEOUT)
}

/// What startup does with migrations the database lacks
/// (release audit B6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationPolicy {
    /// Apply them (dev boot, and `server --provision`).
    Apply,
    /// Refuse to start, naming them (production boot): in
    /// production migrations run only through the deploy
    /// script, after a proven backup.
    RefusePending,
}

impl MigrationPolicy {
    /// The policy for an ordinary start: production refuses
    /// pending migrations, dev applies them.
    #[must_use]
    pub fn for_environment() -> Self {
        if CONFIG.is_production() {
            Self::RefusePending
        } else {
            Self::Apply
        }
    }
}

/// The pool plus the migrations this start applied.
pub struct PoolInit {
    /// The runtime-role pool every request uses.
    pub pool: PgPool,
    /// "version description" of each migration applied now.
    pub applied: Vec<String>,
}

/// Creates the connection pool, handling migrations by the
/// environment's policy ([`MigrationPolicy::for_environment`]).
///
/// # Errors
///
/// Returns [`sqlx::Error`] when the database cannot be reached, a
/// migration fails, or (production) a migration is pending;
/// startup stops rather than serve against a missing or outdated
/// schema.
pub async fn init_pool() -> Result<PgPool, sqlx::Error> {
    Ok(init_pool_with(MigrationPolicy::for_environment())
        .await?
        .pool)
}

/// Creates the connection pool under an explicit migration
/// policy.
///
/// # Errors
///
/// As [`init_pool`]; under [`MigrationPolicy::RefusePending`] a
/// pending migration is a configuration error naming each one.
pub async fn init_pool_with(policy: MigrationPolicy) -> Result<PoolInit, sqlx::Error> {
    let db = &CONFIG.database;
    // Fail fast, no fallback: a missing DB_PASSWORD stops startup
    // here rather than panicking later. (The server binary's startup
    // validation is the first line of defence.)
    let password = std::env::var("DB_PASSWORD").map_err(|_| {
        sqlx::Error::Configuration(
            std::io::Error::other("DB_PASSWORD must be set (see README / run.sh)").into(),
        )
    })?;

    let app_password = std::env::var("APP_DB_PASSWORD").map_err(|_| {
        sqlx::Error::Configuration(
            std::io::Error::other("APP_DB_PASSWORD must be set (see README / run.sh)").into(),
        )
    })?;

    // Migrations live at the workspace root so every crate
    // shares one history. They run as the owner (`db.user`):
    // schema changes are the one moment the powerful
    // connection is needed.
    // The owner pool never logs statements (app review L12):
    // the runtime role's password travels in `ALTER ROLE`, and
    // RUST_LOG=sqlx=debug must not write it to the log.
    let owner_pool = pool_options()
        .connect_with(
            connect_options(&db.user, &password).log_statements(tracing::log::LevelFilter::Off),
        )
        .await?;
    // The session store's table must exist BEFORE migrations
    // run: migration 20261101000053 indexes it, yet no
    // migration up to that point creates it — it was the
    // store's own runtime DDL until the role split retired
    // PostgresStore::migrate. Running the same DDL here (it
    // is also recorded as migration 20261101000055) keeps a
    // completely fresh database bootable; on an initialised
    // database both statements are no-ops.
    exec(
        &owner_pool,
        "CREATE SCHEMA IF NOT EXISTS tower_sessions".to_string(),
    )
    .await?;
    exec(
        &owner_pool,
        "CREATE TABLE IF NOT EXISTS tower_sessions.session \
         (id text PRIMARY KEY NOT NULL, data bytea NOT NULL, \
         expiry_date timestamptz NOT NULL)"
            .to_string(),
    )
    .await?;
    let migrator = migrator();
    let pending = pending_migrations(&owner_pool, &migrator).await?;
    if policy == MigrationPolicy::RefusePending && !pending.is_empty() {
        owner_pool.close().await;
        return Err(sqlx::Error::Configuration(
            std::io::Error::other(format!(
                "{} migration(s) pending while environment is \"production\": {}. \
                 Production never migrates at boot: run scripts/deploy.sh, which takes \
                 a proven backup and then runs `server --provision`",
                pending.len(),
                pending.join(", ")
            ))
            .into(),
        ));
    }
    migrator.run(&owner_pool).await?;
    ensure_runtime_role(&owner_pool, &db.app_user, &app_password).await?;
    owner_pool.close().await;

    // Serving runs as the runtime role: least privilege, so a
    // compromised app cannot rewrite the append-only ledgers
    // or the schema (security audit H1, the DB role split).
    let pool = pool_options()
        .connect_with(connect_options(&db.app_user, &app_password))
        .await?;
    Ok(PoolInit {
        pool,
        applied: pending,
    })
}

/// Migration 61 granted rights to one fixed role name, which a
/// server with another `app_user` does not have (OR-18). Its
/// grants never took effect: `ensure_runtime_role` revokes and
/// re-grants everything after the migrations.
const FIXED_ROLE_GRANTS: i64 = 20_261_114_000_061;

/// The embedded migrations, with [`FIXED_ROLE_GRANTS`] run as a
/// no-op. The file, and so the checksum every existing database
/// has recorded, stays as it was (OR-19); a new database records
/// the same one.
fn migrator() -> sqlx::migrate::Migrator {
    let mut migrator = sqlx::migrate!("../migrations");
    for migration in migrator.migrations.to_mut() {
        if migration.version == FIXED_ROLE_GRANTS {
            migration.sql = "SELECT 1".into();
        }
    }
    migrator
}

/// The installation's staff-account and branch counts, for
/// the `server --provision` summary.
///
/// # Errors
///
/// Returns [`sqlx::Error`] when the database cannot be read.
pub async fn installation_counts(pool: &PgPool) -> Result<(i64, i64), sqlx::Error> {
    sqlx::query_as("SELECT (SELECT count(*) FROM staff), (SELECT count(*) FROM branches)")
        .fetch_one(pool)
        .await
}

/// The embedded migrations the database has not applied
/// successfully, as "version description", oldest first. A
/// database without the migrations table lacks all of them.
async fn pending_migrations(
    owner_pool: &PgPool,
    migrator: &sqlx::migrate::Migrator,
) -> Result<Vec<String>, sqlx::Error> {
    let has_table: bool =
        sqlx::query_scalar("SELECT to_regclass('public._sqlx_migrations') IS NOT NULL")
            .fetch_one(owner_pool)
            .await?;
    let applied: Vec<i64> = if has_table {
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success")
            .fetch_all(owner_pool)
            .await?
    } else {
        Vec::new()
    };
    Ok(migrator
        .iter()
        .filter(|m| !m.migration_type.is_down_migration())
        .filter(|m| !applied.contains(&m.version))
        .map(|m| format!("{} {}", m.version, m.description))
        .collect())
}

/// Builds the connect options for one database user.
fn connect_options(user: &str, password: &str) -> PgConnectOptions {
    let db = &CONFIG.database;
    PgConnectOptions::new()
        .host(&db.host)
        .port(db.port)
        .username(user)
        .password(password)
        .database(&db.name)
        // "require" on RDS, "disable" for the local container.
        .ssl_mode(if CONFIG.db_ssl_mode == "require" {
            PgSslMode::Require
        } else {
            PgSslMode::Disable
        })
}

/// The append-only ledgers: the runtime role may read and
/// append, never rewrite or delete (the money ledgers joined
/// the audit log in app review M4: the code never updates or
/// deletes them). Everything else is a
/// business table with full DML. The staff audit log (Session 1)
/// is this project's first ledger; the list names it before its
/// table exists so the grant class is decided in one place.
const APPEND_ONLY_TABLES: [&str; 8] = [
    "staff_audit_logs",
    "refunds",
    "refund_items",
    "register_closings",
    "stock_movements",
    "cash_movements",
    "formal_receipts",
    "table_access_events",
];

/// Business tables the code reads, adds to and updates but never
/// deletes from (KR-1: a visit's phone rows are kept; a removal is
/// an update). Rows still go with their visit by the foreign key's
/// cascade, which runs as the table owner.
const NO_DELETE_TABLES: [&str; 1] = ["table_session_phones"];

/// Executes one DDL statement on the owner's connection.
async fn exec(
    db: impl sqlx::PgExecutor<'_>,
    sql: String,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
    sqlx::query(&sql).execute(db).await
}

/// Provisions the runtime role and (re)applies its grants.
///
/// Runs on the owner pool at every startup, after migrations,
/// so grants can never drift from this list: a table created
/// by a future migration receives its class of grants at the
/// same boot that creates it. The password is (re)set from
/// `APP_DB_PASSWORD` so rotating the env value is enough.
///
/// # Errors
///
/// Returns [`sqlx::Error`] when the role name is not a plain
/// identifier, equals the owner, or a statement fails.
async fn ensure_runtime_role(
    pool: &PgPool,
    app_user: &str,
    app_password: &str,
) -> Result<(), sqlx::Error> {
    let invalid = |msg: &str| sqlx::Error::Configuration(std::io::Error::other(msg).into());
    if app_user.is_empty()
        || !app_user
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(invalid(
            "database app_user must be a plain [a-z0-9_] identifier",
        ));
    }
    if app_user == CONFIG.database.user {
        return Err(invalid("database app_user must differ from the owner user"));
    }
    // One transaction (app review M4): another running
    // instance never sees the role between the REVOKE and the
    // GRANTs, and a failed GRANT leaves the old grants intact.
    let mut tx = pool.begin().await?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_roles WHERE rolname = $1)")
            .bind(app_user)
            .fetch_one(&mut *tx)
            .await?;
    if !exists {
        exec(&mut *tx, format!("CREATE ROLE \"{app_user}\" LOGIN")).await?;
    }
    // The password arrives from the operator's environment;
    // single quotes are doubled, the SQL literal escaping.
    let escaped = app_password.replace('\'', "''");
    exec(
        &mut *tx,
        format!("ALTER ROLE \"{app_user}\" WITH LOGIN PASSWORD '{escaped}'"),
    )
    .await?;
    exec(
        &mut *tx,
        format!(
            "GRANT CONNECT ON DATABASE \"{}\" TO \"{app_user}\"",
            CONFIG.database.name
        ),
    )
    .await?;
    for schema in ["public", "tower_sessions"] {
        exec(
            &mut *tx,
            format!("GRANT USAGE ON SCHEMA {schema} TO \"{app_user}\""),
        )
        .await?;
        exec(
            &mut *tx,
            format!("REVOKE ALL PRIVILEGES ON ALL TABLES IN SCHEMA {schema} FROM \"{app_user}\""),
        )
        .await?;
    }
    exec(
        &mut *tx,
        format!("REVOKE ALL PRIVILEGES ON ALL SEQUENCES IN SCHEMA public FROM \"{app_user}\""),
    )
    .await?;
    let tables: Vec<String> =
        sqlx::query_scalar("SELECT tablename FROM pg_tables WHERE schemaname = 'public'")
            .fetch_all(&mut *tx)
            .await?;
    for table in &tables {
        let privileges = if APPEND_ONLY_TABLES.contains(&table.as_str()) {
            "SELECT, INSERT"
        } else if NO_DELETE_TABLES.contains(&table.as_str()) {
            "SELECT, INSERT, UPDATE"
        } else {
            "SELECT, INSERT, UPDATE, DELETE"
        };
        exec(
            &mut *tx,
            format!("GRANT {privileges} ON TABLE public.\"{table}\" TO \"{app_user}\""),
        )
        .await?;
    }
    // The session store's table is a business table: sessions
    // are created, read, updated and expiry-deleted.
    exec(
        &mut *tx,
        format!(
            "GRANT SELECT, INSERT, UPDATE, DELETE ON TABLE tower_sessions.session TO \"{app_user}\""
        ),
    )
    .await?;
    exec(
        &mut *tx,
        format!("GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO \"{app_user}\""),
    )
    .await?;
    // Tables a future migration creates between boots receive
    // the business-table grants by default; this function
    // re-classifies the ledgers exactly on the next boot.
    exec(&mut *tx, format!(
        "ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO \"{app_user}\""
    ))
    .await?;
    exec(&mut *tx, format!(
        "ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT USAGE, SELECT ON SEQUENCES TO \"{app_user}\""
    ))
    .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// OR-18: a migration cannot know the installation's role
    /// names, so none that runs may grant to one.
    #[test]
    fn no_migration_that_runs_grants_to_a_role() {
        for migration in migrator().iter() {
            let code: String = migration
                .sql
                .lines()
                .map(|line| line.split("--").next().unwrap_or_default())
                .collect::<Vec<_>>()
                .join(" ")
                .to_uppercase();
            let mut words = code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            assert!(
                !words.any(|w| matches!(w, "GRANT" | "REVOKE" | "RESTAURANT_APP")),
                "migration {} grants to a fixed role; grants belong in ensure_runtime_role",
                migration.version
            );
        }
    }

    /// OR-19: the checksum existing databases recorded for
    /// migration 61. Editing that file would stop them booting.
    #[test]
    fn migration_61_keeps_its_recorded_checksum() {
        let migrator = migrator();
        let migration = migrator
            .iter()
            .find(|m| m.version == FIXED_ROLE_GRANTS)
            .expect("migration 61 is embedded");
        let hex: String = migration
            .checksum
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            hex,
            "4cd6bd90bc56faccedc61c430d03b67fd165e98f5e0015b6b307833b0fac2c06\
             6a9b58a49e1d71004be7df357bf9c761"
        );
    }
}
