//! Optional console login for non-loopback installs.
//!
//! When `BLVM_UI_PASSWORD` is set (non-empty), every `/api/*` route except `/api/health` and
//! `/api/auth/*` requires either a valid `HttpOnly; SameSite=Strict` session cookie issued by
//! `POST /api/auth/login` or an `Authorization: Bearer <password>` header. When the variable is
//! unset, auth is disabled so loopback and reverse-proxy-authenticated setups keep working.

use hyper::HeaderMap;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

pub const COOKIE_NAME: &str = "blvm_ui_session";
pub const SESSION_TTL_SECS: u64 = 7 * 24 * 60 * 60;

#[derive(Debug, Clone)]
pub struct AuthConfig {
    /// SHA-256 digest of the configured password (`None` = auth disabled).
    password_hash: Option<[u8; 32]>,
    /// 32-byte key used to sign session cookies.
    signing_key: [u8; 32],
}

impl AuthConfig {
    pub fn disabled() -> Self {
        Self {
            password_hash: None,
            signing_key: [0u8; 32],
        }
    }

    pub fn from_password(password: &str, secret_salt: &[u8]) -> Self {
        let password_hash = Some(sha256_bytes(password.as_bytes()));
        let mut h = Sha256::new();
        h.update(b"blvm-ui-session-v1:");
        h.update(password.as_bytes());
        h.update(b":");
        h.update(secret_salt);
        let signing_key: [u8; 32] = h.finalize().into();
        Self {
            password_hash,
            signing_key,
        }
    }

    /// Process-wide configuration from `BLVM_UI_PASSWORD` (and optional `BLVM_UI_SESSION_SECRET`).
    pub fn from_env() -> Self {
        let password = std::env::var("BLVM_UI_PASSWORD")
            .ok()
            .filter(|v| !v.is_empty());
        let Some(pw) = password else {
            return Self::disabled();
        };
        let salt = std::env::var("BLVM_UI_SESSION_SECRET")
            .ok()
            .filter(|v| !v.is_empty())
            .map(|s| s.into_bytes())
            .unwrap_or_else(boot_entropy);
        Self::from_password(&pw, &salt)
    }

    pub fn enabled(&self) -> bool {
        self.password_hash.is_some()
    }

    pub fn verify_password(&self, candidate: &str) -> bool {
        let Some(expected) = self.password_hash else {
            return true;
        };
        let got = sha256_bytes(candidate.as_bytes());
        ct_eq(&expected, &got)
    }

    pub fn issue_token(&self, now_unix: u64) -> String {
        let exp = now_unix.saturating_add(SESSION_TTL_SECS);
        let exp_s = exp.to_string();
        let mac = hmac_sha256(&self.signing_key, exp_s.as_bytes());
        format!("{exp_s}.{}", hex_encode(&mac))
    }

    pub fn verify_token(&self, token: &str, now_unix: u64) -> bool {
        if !self.enabled() {
            return true;
        }
        let Some((exp_s, mac_hex)) = token.split_once('.') else {
            return false;
        };
        let Ok(exp) = exp_s.parse::<u64>() else {
            return false;
        };
        if exp <= now_unix {
            return false;
        }
        let Some(got_mac) = hex_decode_32(mac_hex) else {
            return false;
        };
        let expected_mac = hmac_sha256(&self.signing_key, exp_s.as_bytes());
        ct_eq(&expected_mac, &got_mac)
    }

    pub fn is_authorized(&self, headers: &HeaderMap, now_unix: u64) -> bool {
        if !self.enabled() {
            return true;
        }
        if let Some(auth) = headers
            .get(hyper::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
        {
            if let Some(bearer) = auth
                .strip_prefix("Bearer ")
                .or_else(|| auth.strip_prefix("bearer "))
            {
                if self.verify_password(bearer.trim()) {
                    return true;
                }
            }
        }
        if let Some(token) = extract_cookie(headers, COOKIE_NAME) {
            if self.verify_token(token, now_unix) {
                return true;
            }
        }
        false
    }

    pub fn set_cookie_header(&self, now_unix: u64, secure: bool) -> String {
        let token = self.issue_token(now_unix);
        let sec = if secure { "; Secure" } else { "" };
        format!("{COOKIE_NAME}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={SESSION_TTL_SECS}{sec}")
    }

    pub fn clear_cookie_header(secure: bool) -> String {
        let sec = if secure { "; Secure" } else { "" };
        format!("{COOKIE_NAME}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0{sec}")
    }
}

pub fn process_auth() -> &'static AuthConfig {
    static AUTH: std::sync::OnceLock<AuthConfig> = std::sync::OnceLock::new();
    AUTH.get_or_init(AuthConfig::from_env)
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn request_is_https(headers: &HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.split(',')
                .next()
                .is_some_and(|p| p.trim().eq_ignore_ascii_case("https"))
        })
}

pub fn lan_auth_warning(listen: std::net::SocketAddr, auth_enabled: bool) -> Option<String> {
    if listen.ip().is_loopback() || auth_enabled {
        return None;
    }
    Some(format!(
        "Console listens on {listen} without BLVM_UI_PASSWORD. Anyone who can reach this port with an allowed Host can control the node; put it behind an authenticating reverse proxy (such as Umbrel) or set BLVM_UI_PASSWORD."
    ))
}

fn extract_cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    for val in headers.get_all(hyper::header::COOKIE) {
        let Ok(s) = val.to_str() else { continue };
        for part in s.split(';') {
            let Some((k, v)) = part.trim().split_once('=') else {
                continue;
            };
            if k.trim() == name {
                return Some(v.trim());
            }
        }
    }
    None
}

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().into()
}

fn hmac_sha256(key: &[u8; 32], msg: &[u8]) -> [u8; 32] {
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..32 {
        ipad[i] ^= key[i];
        opad[i] ^= key[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner_hash: [u8; 32] = inner.finalize().into();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn ct_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

fn hex_decode_32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    let bytes = s.as_bytes();
    for i in 0..32 {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn boot_entropy() -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            let mut buf = vec![0u8; 32];
            if f.read_exact(&mut buf).is_ok() {
                return buf;
            }
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut h = Sha256::new();
    h.update(nanos.to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    h.finalize().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_allows_everything() {
        let cfg = AuthConfig::disabled();
        assert!(!cfg.enabled());
        assert!(cfg.is_authorized(&HeaderMap::new(), 1_000));
    }

    #[test]
    fn password_and_signed_cookie_round_trip() {
        let cfg = AuthConfig::from_password("s3cret-pass", b"salt-1");
        assert!(cfg.enabled());
        assert!(cfg.verify_password("s3cret-pass"));
        assert!(!cfg.verify_password("wrong"));
        assert!(!cfg.is_authorized(&HeaderMap::new(), 1_000));

        let tok = cfg.issue_token(1_000);
        assert!(cfg.verify_token(&tok, 1_000));
        assert!(cfg.verify_token(&tok, 1_000 + SESSION_TTL_SECS - 1));
        assert!(!cfg.verify_token(&tok, 1_000 + SESSION_TTL_SECS));

        // Tampering with expiry or signature is rejected.
        let mut tampered = tok.clone();
        tampered.replace_range(0..1, "9");
        assert!(!cfg.verify_token(&tampered, 1_000));

        // Cookie header authorizes; bearer authorizes.
        let mut h = HeaderMap::new();
        h.insert(
            hyper::header::COOKIE,
            format!("other=1; {COOKIE_NAME}={tok}").parse().unwrap(),
        );
        assert!(cfg.is_authorized(&h, 1_000));

        let mut hb = HeaderMap::new();
        hb.insert(hyper::header::AUTHORIZATION, "Bearer s3cret-pass".parse().unwrap());
        assert!(cfg.is_authorized(&hb, 1_000));
    }

    #[test]
    fn lan_warning_fires_only_when_exposed_without_password() {
        let lo: std::net::SocketAddr = "127.0.0.1:3849".parse().unwrap();
        let any: std::net::SocketAddr = "0.0.0.0:3849".parse().unwrap();
        assert!(lan_auth_warning(lo, false).is_none());
        assert!(lan_auth_warning(any, true).is_none());
        assert!(lan_auth_warning(any, false).is_some());
    }
}
