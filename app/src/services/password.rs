//! Password hashing, verification and policy.
//!
//! Hashing and verification live in exactly one place: the
//! bootstrap and the staff login hash and verify through here,
//! and cannot drift apart. Password rules live with their
//! flows (the bootstrap's length-only floor is in
//! [`crate::services::staff_auth`]).
//!
//! Argon2id is deliberately CPU-heavy, so the async wrappers run
//! it on the blocking thread pool: on a Tokio worker it would
//! stall every other request sharing that worker.

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};

use crate::error::AppError;

/// Hashes a password with Argon2id on the blocking thread pool.
pub async fn hash_password_async(password: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|_| {
            AppError::Conflict(crate::staff_text::current().msg_password_failed.to_string())
        })?
}

/// Verifies a password against a stored hash on the blocking
/// thread pool, for the same reason as [`hash_password_async`].
/// A hashing-side failure verifies as false: login must refuse,
/// never panic or pass, when the stored value is unusable.
pub async fn verify_password_async(password: String, stored_hash: String) -> bool {
    tokio::task::spawn_blocking(move || verify_password(&password, &stored_hash))
        .await
        .unwrap_or(false)
}

/// Hashes a password with Argon2id and a fresh random salt.
pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    argon2()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| {
            AppError::Conflict(crate::staff_text::current().msg_password_failed.to_string())
        })
}

/// The Argon2id hasher with its cost parameters PINNED
/// (S6): memory 19,456 KiB, 2 iterations, 1 lane — the
/// values the library defaults to today, named in code
/// so a crate upgrade can never silently change the cost
/// of new hashes. Verification reads the parameters from
/// each stored PHC string, so existing hashes keep
/// verifying whatever these constants become.
fn argon2() -> Argon2<'static> {
    let params =
        argon2::Params::new(19_456, 2, 1, None).expect("the pinned Argon2 parameters are valid");
    Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params)
}

/// Verifies a password against a stored Argon2id hash.
pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    match PasswordHash::new(stored_hash) {
        Ok(parsed) => argon2()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

/// A real Argon2id hash of a throwaway password, computed once.
/// Login verifies against it when the email is unknown, so
/// unknown and known accounts cost the same time to refuse and
/// the response time never reveals that an account is missing.
pub fn dummy_hash() -> &'static str {
    use std::sync::LazyLock;
    static DUMMY: LazyLock<String> =
        LazyLock::new(|| hash_password("timing-equalization-dummy").unwrap_or_default());
    &DUMMY
}

#[cfg(test)]
mod tests {
    use super::{hash_password, verify_password};

    #[test]
    fn hash_round_trip() {
        let hash = hash_password("abc12345").unwrap();
        assert!(verify_password("abc12345", &hash));
        assert!(!verify_password("abc12346", &hash));
        assert!(!verify_password("abc12345", "not-a-hash"));
    }
}
