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

/// Epic rejecting the token (error JSON, 400/401) means "log in again";
/// only transport problems count as network errors.
pub(crate) fn map_err(e: EpicAPIError) -> EpicError {
    match e {
        EpicAPIError::InvalidCredentials | EpicAPIError::APIError(_) => EpicError::LoginFailed,
        EpicAPIError::HttpError { status, .. } if status.as_u16() == 400 || status.as_u16() == 401 => EpicError::LoginFailed,
        EpicAPIError::NetworkError(_) => EpicError::Network("ingen forbindelse til Epic".into()),
        EpicAPIError::HttpError { status, .. } => EpicError::Network(format!("Epic svarede {status}")),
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
        match egs.try_login().await {
            Ok(true) => Ok(Session { egs }),
            Ok(false) => Err(EpicError::LoginFailed),
            Err(e) => Err(map_err(e)),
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
}
