//! OAuth 2.1 for MCP clients such as claude.ai connectors (Phase 15 brief,
//! decisions 6 to 12): anonymous client registration, authorization codes
//! with PKCE, and grants holding the current access and refresh token.
//!
//! Like sessions, this is authentication state: no events, not exported,
//! and only SHA-256 hashes of codes and tokens are stored.

mod clients;
mod grants;

use chrono::TimeDelta;
use serde::Serialize;
use thiserror::Error;

use crate::error::AppError;

pub use grants::TokenSet;

/// The only scope: the read-only MCP tools.
pub const OAUTH_SCOPE: &str = "mcp";
/// Registrations kept at most (they are anonymous).
pub const MAX_CLIENTS: i64 = 100;
/// A registration without a connection, unused for this long, is deleted
/// when another arrives (a client registers and connects within minutes).
pub const UNUSED_CLIENT_AGE: TimeDelta = TimeDelta::hours(1);
pub const CODE_LIFETIME: TimeDelta = TimeDelta::minutes(5);
pub const ACCESS_LIFETIME: TimeDelta = TimeDelta::hours(1);
/// Counted from the refresh token's last use.
pub const REFRESH_LIFETIME: TimeDelta = TimeDelta::days(60);
const MAX_REDIRECT_URIS: usize = 10;
const MAX_NAME_CHARS: usize = 100;

/// A failure with its RFC 6749 / RFC 7591 error code.
#[derive(Debug, Error)]
pub enum OAuthError {
    #[error("{0}")]
    InvalidRequest(String),
    #[error("unknown client")]
    InvalidClient,
    #[error("{0}")]
    InvalidGrant(String),
    #[error("{0}")]
    InvalidRedirectUri(String),
    #[error("{0}")]
    InvalidClientMetadata(String),
    #[error("only the scope \"mcp\" exists")]
    InvalidScope,
    #[error("too many registered clients; try again tomorrow")]
    TooManyClients,
    #[error(transparent)]
    App(#[from] AppError),
}

impl From<sqlx::Error> for OAuthError {
    fn from(error: sqlx::Error) -> Self {
        Self::App(error.into())
    }
}

impl OAuthError {
    /// The `error` field of the response.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidRequest(_) => "invalid_request",
            Self::InvalidClient => "invalid_client",
            Self::InvalidGrant(_) => "invalid_grant",
            Self::InvalidRedirectUri(_) => "invalid_redirect_uri",
            Self::InvalidClientMetadata(_) => "invalid_client_metadata",
            Self::InvalidScope => "invalid_scope",
            Self::TooManyClients => "temporarily_unavailable",
            Self::App(_) => "server_error",
        }
    }
}

/// A registration request (RFC 7591), reduced to what Saldo uses.
#[derive(Debug, Clone, Default)]
pub struct NewClient {
    pub name: Option<String>,
    pub redirect_uris: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct ClientView {
    pub client_id: String,
    pub name: String,
    pub redirect_uris: Vec<String>,
    pub created_at: String,
}

/// The query of an authorization request.
#[derive(Debug, Clone, Default)]
pub struct AuthorizeRequest {
    pub response_type: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub code_challenge: String,
    pub code_challenge_method: String,
    pub scope: Option<String>,
}

/// One connected app of the caller (`GET /oauth/grants`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct GrantView {
    pub id: String,
    pub client_name: String,
    pub scope: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

/// `https` with a host, or `http` on a loopback host (desktop clients); no
/// fragment.
pub fn check_redirect_uri(text: &str) -> Result<(), OAuthError> {
    let bad = |why: &str| OAuthError::InvalidRedirectUri(format!("{text:?}: {why}"));
    let url = url::Url::parse(text).map_err(|_| bad("not a URL"))?;
    if url.fragment().is_some() {
        return Err(bad("must not have a fragment"));
    }
    let host = url.host_str().unwrap_or_default();
    match url.scheme() {
        "https" if !host.is_empty() => Ok(()),
        "http" if matches!(host, "localhost" | "127.0.0.1" | "[::1]") => Ok(()),
        _ => Err(bad("must be https, or http on localhost")),
    }
}

/// The scope asked for, if it is one Saldo has (empty means `mcp`).
fn check_scope(scope: Option<&str>) -> Result<String, OAuthError> {
    let asked: Vec<&str> = scope.unwrap_or_default().split_whitespace().collect();
    if asked.iter().all(|s| *s == OAUTH_SCOPE) {
        Ok(OAUTH_SCOPE.to_string())
    } else {
        Err(OAuthError::InvalidScope)
    }
}

/// A PKCE S256 challenge: 43 base64url characters.
fn is_challenge(text: &str) -> bool {
    text.len() == 43
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// RFC 7636: a verifier is 43 to 128 unreserved characters.
fn is_verifier(text: &str) -> bool {
    (43..=128).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
}

/// RFC 7636: base64url(SHA-256(verifier)) without padding.
fn challenge_of(verifier: &str) -> String {
    use base64ct::{Base64UrlUnpadded, Encoding};
    use sha2::{Digest, Sha256};
    Base64UrlUnpadded::encode_string(&Sha256::digest(verifier.as_bytes()))
}

fn client_name(name: Option<&str>) -> Result<String, OAuthError> {
    let name = name
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or("MCP client");
    // Bidirectional controls could make the name read as something else.
    let tricky = |c: char| {
        c.is_control()
            || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
    };
    if name.chars().count() > MAX_NAME_CHARS || name.chars().any(tricky) {
        return Err(OAuthError::InvalidClientMetadata(
            "client_name must be at most 100 plain characters".into(),
        ));
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_uris_are_https_or_loopback() {
        assert!(check_redirect_uri("https://claude.ai/api/mcp/auth_callback").is_ok());
        assert!(check_redirect_uri("http://localhost:33418/callback").is_ok());
        assert!(check_redirect_uri("http://127.0.0.1/cb").is_ok());
        for bad in [
            "http://evil.example/cb",
            "https://claude.ai/cb#x",
            "javascript:alert(1)",
            "myapp://cb",
            "/relative",
        ] {
            assert!(check_redirect_uri(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_the_mcp_scope_exists() {
        assert_eq!(check_scope(None).unwrap(), "mcp");
        assert_eq!(check_scope(Some("mcp")).unwrap(), "mcp");
        assert!(check_scope(Some("mcp admin")).is_err());
    }

    #[test]
    fn pkce_matches_the_rfc_example() {
        // RFC 7636, appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = challenge_of(verifier);
        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert!(is_challenge(&challenge));
        assert!(!is_challenge("short"));
        assert!(is_verifier(&"a".repeat(43)));
        assert!(!is_verifier(&"a".repeat(42)));
        assert!(!is_verifier(&"a".repeat(129)));
        assert!(!is_verifier(&format!("{}!", "a".repeat(43))));
    }

    #[test]
    fn client_names_are_short_and_plain() {
        assert_eq!(client_name(None).unwrap(), "MCP client");
        assert_eq!(client_name(Some(" Claude ")).unwrap(), "Claude");
        assert!(client_name(Some(&"x".repeat(101))).is_err());
        assert!(client_name(Some("a\nb")).is_err());
        assert!(client_name(Some("Claude\u{202E}ia.edualc")).is_err());
    }
}
