//! Epic login session on top of egs-api. Never logs codes or tokens.

use crate::EpicError;
use egs_api::api::error::EpicAPIError;
use egs_api::api::types::account::UserData;
use egs_api::EpicGames;

/// Epic login page that ends on a JSON page holding `authorizationCode`.
pub const LOGIN_URL: &str = "https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode";

pub struct Session {
    pub(crate) egs: EpicGames,
}

/// Epic error codes that mean the login itself was rejected.
const REJECTED_CODES: &[&str] = &["invalid_grant", "invalid_token", "invalid_refresh_token", "auth_token", "authorization_code"];

/// Only a rejected token (400/401, or an auth error code) means "log in
/// again". Throttling, outages and transport problems are network errors:
/// the stored login is kept (F2 spec anti-goal "no logging out without cause").
pub(crate) fn map_err(e: EpicAPIError) -> EpicError {
    match e {
        EpicAPIError::InvalidCredentials => EpicError::LoginFailed,
        EpicAPIError::APIError(code) if REJECTED_CODES.iter().any(|c| code.contains(c)) => EpicError::LoginFailed,
        EpicAPIError::APIError(_) => EpicError::Network("Epic is not responding right now".into()),
        EpicAPIError::HttpError { status, .. } if status.as_u16() == 400 || status.as_u16() == 401 => EpicError::LoginFailed,
        EpicAPIError::NetworkError(_) => EpicError::Network("ingen forbindelse til Epic".into()),
        EpicAPIError::HttpError { status, .. } => EpicError::Network(format!("Epic answered {status}")),
        _ => EpicError::Network("uventet svar fra Epic".into()),
    }
}

impl Session {
    pub async fn from_code(code: &str) -> Result<Session, EpicError> {
        let mut egs = EpicGames::new();
        match egs.try_auth_code(None, Some(code.to_string())).await {
            Ok(true) => Ok(Session { egs }),
            Ok(false) => Err(EpicError::LoginFailed),
            Err(e) => Err(map_err(e)),
        }
    }

    pub async fn restore(saved_json: &str) -> Result<Session, EpicError> {
        let data: UserData = serde_json::from_str(saved_json).map_err(|_| EpicError::LoginFailed)?;
        let mut egs = EpicGames::new();
        egs.set_user_details(data);
        // egs-api's client has no timeout; never let a stalled call hang the app.
        match crate::with_timeout(async { egs.try_login().await.map_err(map_err) }).await? {
            true => Ok(Session { egs }),
            false => Err(EpicError::LoginFailed),
        }
    }

    /// Serialized `UserData` (contains tokens: store only in the OS keyring).
    pub fn saved_json(&self) -> String {
        serde_json::to_string(&self.egs.user_details()).unwrap_or_default()
    }

    pub fn display_name(&self) -> Option<String> {
        self.egs.user_details().display_name
    }

    pub fn account_id(&self) -> Option<String> {
        self.egs.user_details().account_id
    }
}

/// The Epic redirect page as JSON, or a bare 32-hex code.
pub fn extract_code(page_text: &str) -> Option<String> {
    let text = page_text.trim();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        return v.get("authorizationCode")?.as_str().filter(|s| !s.is_empty()).map(str::to_string);
    }
    let bare = text.trim_matches('"');
    (bare.len() == 32 && bare.chars().all(|c| c.is_ascii_hexdigit())).then(|| bare.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_token_is_login_failed_not_network() {
        assert!(matches!(map_err(EpicAPIError::APIError("errors.com.epicgames.account.auth_token.invalid_refresh_token".into())), EpicError::LoginFailed));
        assert!(matches!(map_err(EpicAPIError::HttpError { status: reqwest::StatusCode::BAD_REQUEST, body: String::new() }), EpicError::LoginFailed));
        assert!(matches!(map_err(EpicAPIError::HttpError { status: reqwest::StatusCode::UNAUTHORIZED, body: String::new() }), EpicError::LoginFailed));
        assert!(matches!(map_err(EpicAPIError::Server), EpicError::Network(_)));
    }

    #[test]
    fn throttling_and_outage_json_are_network_not_logout() {
        assert!(matches!(map_err(EpicAPIError::APIError("errors.com.epicgames.common.throttled".into())), EpicError::Network(_)));
        assert!(matches!(map_err(EpicAPIError::APIError("errors.com.epicgames.common.server_error".into())), EpicError::Network(_)));
        assert!(matches!(map_err(EpicAPIError::HttpError { status: reqwest::StatusCode::TOO_MANY_REQUESTS, body: String::new() }), EpicError::Network(_)));
        assert!(matches!(map_err(EpicAPIError::APIError("errors.com.epicgames.account.oauth.invalid_grant".into())), EpicError::LoginFailed));
        assert!(matches!(map_err(EpicAPIError::APIError("errors.com.epicgames.common.oauth.invalid_token".into())), EpicError::LoginFailed));
    }
}
