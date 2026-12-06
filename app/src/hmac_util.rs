//! HMAC-SHA-256 and hex helpers: one implementation for every
//! feature that signs with a server secret or stores a digest
//! as hex (staff session fingerprints, table tokens).

use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// Computes HMAC-SHA-256 over the concatenated parts.
pub fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

/// Computes HMAC-SHA-256 over the concatenated parts, hex encoded.
pub fn hmac_sha256_hex(key: &[u8], parts: &[&[u8]]) -> String {
    hex_encode(&hmac_sha256(key, parts))
}

/// Encodes bytes as lowercase hex.
pub fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc4231_test_case_1() {
        // The canonical HMAC-SHA-256 known answer: key of twenty
        // 0x0b bytes over "Hi There".
        let key = [0x0b_u8; 20];
        assert_eq!(
            hmac_sha256_hex(&key, &[b"Hi There"]),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn hex_is_lowercase_and_padded() {
        assert_eq!(hex_encode(&[0x00, 0x0f, 0xab]), "000fab");
    }

    #[test]
    fn parts_concatenate_in_order() {
        let joined = hmac_sha256_hex(b"k", &[b"email", b":", b"123456"]);
        let whole = hmac_sha256_hex(b"k", &[b"email:123456"]);
        assert_eq!(joined, whole);
    }
}
