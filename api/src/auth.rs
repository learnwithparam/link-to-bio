//! The owner's password check for the stats route.

use axum::http::{HeaderMap, header::AUTHORIZATION};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const MIN_PASSWORD_CHARS: usize = 32;

/// Holds only a digest, so the password cannot be printed. A fast hash is enough:
/// the digest is never stored, and the minimum length rules out guessing.
pub struct Owner(Option<[u8; 32]>);

impl Owner {
    pub fn new(password: Option<&str>) -> Self {
        Self(
            password
                .filter(|password| password.chars().count() >= MIN_PASSWORD_CHARS)
                .map(|password| Sha256::digest(password).into()),
        )
    }

    /// False when there is no usable password, so every request is refused.
    pub fn is_configured(&self) -> bool {
        self.0.is_some()
    }

    pub fn allows(&self, headers: &HeaderMap) -> bool {
        let (Some(expected), Some(password)) = (self.0, basic_password(headers)) else {
            return false;
        };
        // Equal-length digests, so the time taken does not depend on the password.
        let given: [u8; 32] = Sha256::digest(password).into();
        given.ct_eq(&expected).into()
    }
}

fn basic_password(headers: &HeaderMap) -> Option<Vec<u8>> {
    let (scheme, encoded) = headers.get(AUTHORIZATION)?.to_str().ok()?.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let decoded = STANDARD.decode(encoded.trim()).ok()?;
    let colon = decoded.iter().position(|&byte| byte == b':')?;
    Some(decoded[colon + 1..].to_vec())
}
