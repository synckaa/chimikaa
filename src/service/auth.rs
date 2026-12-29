use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::domain::{AuthData, AuthSource};
use crate::error::AppError;
use crate::service::storage::Storage;

const AUTH_URL: &str = "https://auth.tidal.com/v1/oauth2";
const API_URL: &str = "https://api.tidal.com/v1";

// Credentials used by tiddl's device login (public client).
const DEVICE_CLIENT_ID: &str = "4N3n6Q1x95LL5K7p";
const DEVICE_CLIENT_SECRET: &str = "oKOXfJW371cX6xaZ0PyhgGNBdNLlBZd4AKKYougMjik=";
const DEVICE_SCOPE: &str = "r_usr+w_usr+w_sub";

// Hi-Res playback profile from tiddl PR #427 ("Reuse one login for Hi-Res and
// Atmos playback"). Refresh tokens from the normal login can mint a Hi-Res
// token; playback requests for MAX send X-Tidal-Token with this client id.
const HIRES_CLIENT_ID: &str = "6BDSRdpK9hqEBTgU";
const HIRES_CLIENT_SECRET: &str = "xeuPmY7nbpZ9IIbLAcQ93shka1VNheUAqN6IcszjTG8=";
const PLAYBACK_SCOPE: &str = "r_usr+w_usr";

const REFRESH_MARGIN_SECONDS: i64 = 120;

pub fn now_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceAuthorization {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: String,
    pub expires_in: u64,
    pub interval: u64,
}

impl DeviceAuthorization {
    pub fn verification_link(&self) -> String {
        if self.verification_uri_complete.starts_with("http") {
            self.verification_uri_complete.clone()
        } else {
            format!("https://{}", self.verification_uri_complete)
        }
    }
}

#[derive(Debug)]
pub enum DevicePoll {
    Pending,
    Expired,
    Denied,
    Success(AuthData),
}

#[derive(Debug, Clone)]
pub struct ProfileToken {
    pub access_token: String,
    pub client_id: &'static str,
    pub expires_at: i64,
}

#[derive(Debug, Deserialize, Default)]
struct OAuthErrorBody {
    error: Option<String>,
    error_description: Option<String>,
    user_message: Option<String>,
}

impl OAuthErrorBody {
    fn describe(&self) -> String {
        let error = self.error.clone().unwrap_or_else(|| "unknown_error".into());
        let description = self
            .error_description
            .clone()
            .or_else(|| self.user_message.clone())
            .unwrap_or_default();
        if description.is_empty() {
            error
        } else {
            format!("{error}: {description}")
        }
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct TokenUser {
    #[serde(default, alias = "user_id")]
    user_id: Option<serde_json::Value>,
    #[serde(default)]
    country_code: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    full_name: Option<String>,
    #[serde(default)]
    first_name: Option<String>,
    #[serde(default)]
    nickname: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    expires_in: i64,
    #[serde(default)]
    user_id: Option<serde_json::Value>,
    #[serde(default)]
    user: Option<TokenUser>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionResponse {
    #[serde(default)]
    user_id: Option<serde_json::Value>,
    #[serde(default)]
    country_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwtClaims {
    pub expires_at: i64,
    pub user_id: Option<String>,
    pub country_code: Option<String>,
}

#[derive(Clone)]
pub struct AuthManager {
    inner: Arc<AuthInner>,
}

struct AuthInner {
    storage: Storage,
    client: reqwest::Client,
    data: RwLock<Option<AuthData>>,
    refresh_guard: Mutex<()>,
    hires_token: Mutex<Option<ProfileToken>>,
}

impl AuthManager {
    pub fn new(storage: Storage, client: reqwest::Client) -> Self {
        let data = storage.load_auth();
        Self {
            inner: Arc::new(AuthInner {
                storage,
                client,
                data: RwLock::new(data),
                refresh_guard: Mutex::new(()),
                hires_token: Mutex::new(None),
            }),
        }
    }

    pub fn snapshot(&self) -> Option<AuthData> {
        self.inner
            .data
            .read()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    pub fn is_logged_in(&self) -> bool {
        self.snapshot().is_some()
    }

    pub fn user_id(&self) -> Result<String, AppError> {
        self.snapshot()
            .filter(|auth| !auth.user_id.is_empty())
            .map(|auth| auth.user_id)
            .ok_or(AppError::NotLoggedIn)
    }

    pub fn country_code(&self) -> Result<String, AppError> {
        self.snapshot()
            .filter(|auth| !auth.country_code.is_empty())
            .map(|auth| auth.country_code)
            .ok_or(AppError::NotLoggedIn)
    }

    fn store_auth(&self, auth: &AuthData) -> Result<(), AppError> {
        self.inner.storage.save_auth(auth)?;
        *self
            .inner
            .data
            .write()
            .unwrap_or_else(|error| error.into_inner()) = Some(auth.clone());
        Ok(())
    }

    /// Returns a usable session token, refreshing it when it is about to expire.
    pub async fn valid_session(&self) -> Result<AuthData, AppError> {
        let Some(auth) = self.snapshot() else {
            return Err(AppError::NotLoggedIn);
        };
        if auth.expires_at - now_timestamp() > REFRESH_MARGIN_SECONDS {
            return Ok(auth);
        }
        self.refresh_session().await
    }

    /// Refreshes the main session token, deduplicating concurrent refreshes.
    pub async fn refresh_session(&self) -> Result<AuthData, AppError> {
        let _guard = self.inner.refresh_guard.lock().await;
        let Some(current) = self.snapshot() else {
            return Err(AppError::NotLoggedIn);
        };
        if current.expires_at - now_timestamp() > REFRESH_MARGIN_SECONDS {
            return Ok(current);
        }
        self.refresh_session_now(&current).await
    }

    /// Refresh after a request was rejected with 401. If another task already
    /// rotated the token, reuse the newer token instead of refreshing again.
    pub async fn refresh_after_unauthorized(&self, used_token: &str) -> Result<AuthData, AppError> {
        let _guard = self.inner.refresh_guard.lock().await;
        let Some(current) = self.snapshot() else {
            return Err(AppError::NotLoggedIn);
        };
        if current.token != used_token {
            return Ok(current);
        }
        self.refresh_session_now(&current).await
    }

    async fn refresh_session_now(&self, current: &AuthData) -> Result<AuthData, AppError> {
        if current.refresh_token.is_empty() {
            return Err(AppError::Auth("refresh token is missing".into()));
        }

        let response = self
            .inner
            .client
            .post(format!("{AUTH_URL}/token"))
            .basic_auth(DEVICE_CLIENT_ID, Some(DEVICE_CLIENT_SECRET))
            .form(&[
                ("client_id", DEVICE_CLIENT_ID),
                ("refresh_token", current.refresh_token.as_str()),
                ("grant_type", "refresh_token"),
                ("scope", DEVICE_SCOPE),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            let error: OAuthErrorBody = serde_json::from_str(&body).unwrap_or_default();
            return Err(AppError::Auth(format!(
                "refresh failed ({status}): {}",
                error.describe()
            )));
        }

        let token: TokenResponse = response
            .json()
            .await
            .map_err(|error| AppError::Auth(format!("invalid refresh response: {error}")))?;

        let mut next = current.clone();
        next.token = token.access_token;
        next.expires_at = now_timestamp() + token.expires_in;
        if let Some(refresh_token) = token.refresh_token.filter(|value| !value.is_empty()) {
            next.refresh_token = refresh_token;
        }
        self.store_auth(&next)?;
        Ok(next)
    }

    /// Returns a Hi-Res profile access token derived from the stored refresh token.
    pub async fn hires_token(&self, force: bool) -> Result<ProfileToken, AppError> {
        let mut cache = self.inner.hires_token.lock().await;
        let now = now_timestamp();
        if !force
            && let Some(token) = cache.as_ref()
            && token.expires_at - now > REFRESH_MARGIN_SECONDS
        {
            return Ok(token.clone());
        }

        let Some(auth) = self.snapshot() else {
            return Err(AppError::NotLoggedIn);
        };
        if auth.refresh_token.is_empty() {
            return Err(AppError::Auth("refresh token is missing".into()));
        }

        let response = self
            .inner
            .client
            .post(format!("{AUTH_URL}/token"))
            .form(&[
                ("client_id", HIRES_CLIENT_ID),
                ("client_secret", HIRES_CLIENT_SECRET),
                ("refresh_token", auth.refresh_token.as_str()),
                ("grant_type", "refresh_token"),
                ("scope", PLAYBACK_SCOPE),
            ])
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            let error: OAuthErrorBody = serde_json::from_str(&body).unwrap_or_default();
            return Err(AppError::Auth(format!(
                "hi-res token request failed ({status}): {}",
                error.describe()
            )));
        }

        let token: TokenResponse = response
            .json()
            .await
            .map_err(|error| AppError::Auth(format!("invalid hi-res token response: {error}")))?;

        if let Some(rotated) = token.refresh_token.filter(|value| !value.is_empty())
            && rotated != auth.refresh_token
        {
            let mut updated = auth.clone();
            updated.refresh_token = rotated;
            self.store_auth(&updated)?;
        }

        let profile_token = ProfileToken {
            access_token: token.access_token,
            client_id: HIRES_CLIENT_ID,
            expires_at: now + token.expires_in,
        };
        *cache = Some(profile_token.clone());
        Ok(profile_token)
    }

    pub async fn start_device_login(&self) -> Result<DeviceAuthorization, AppError> {
        let response = self
            .inner
            .client
            .post(format!("{AUTH_URL}/device_authorization"))
            .form(&[("client_id", DEVICE_CLIENT_ID), ("scope", DEVICE_SCOPE)])
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            let error: OAuthErrorBody = serde_json::from_str(&body).unwrap_or_default();
            return Err(AppError::Auth(format!(
                "device authorization failed ({status}): {}",
                error.describe()
            )));
        }

        response
            .json::<DeviceAuthorization>()
            .await
            .map_err(|error| AppError::Auth(format!("invalid device authorization: {error}")))
    }

    pub async fn poll_device_login(&self, device_code: &str) -> Result<DevicePoll, AppError> {
        let response = self
            .inner
            .client
            .post(format!("{AUTH_URL}/token"))
            .basic_auth(DEVICE_CLIENT_ID, Some(DEVICE_CLIENT_SECRET))
            .form(&[
                ("client_id", DEVICE_CLIENT_ID),
                ("device_code", device_code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("scope", DEVICE_SCOPE),
            ])
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if !status.is_success() {
            let error: OAuthErrorBody = serde_json::from_str(&body).unwrap_or_default();
            return match error.error.as_deref() {
                Some("authorization_pending") | Some("slow_down") => Ok(DevicePoll::Pending),
                Some("expired_token") => Ok(DevicePoll::Expired),
                Some("access_denied") => Ok(DevicePoll::Denied),
                _ => Err(AppError::Auth(format!(
                    "device login failed ({}): {}",
                    status.as_u16(),
                    error.describe()
                ))),
            };
        }

        let token: TokenResponse = serde_json::from_str(&body)
            .map_err(|error| AppError::Auth(format!("invalid device token response: {error}")))?;

        let user = token.user.unwrap_or_default();
        let user_id = value_to_string(user.user_id.as_ref().or(token.user_id.as_ref()))
            .ok_or_else(|| AppError::Auth("device login response has no user id".into()))?;
        let country_code = user
            .country_code
            .filter(|value| !value.is_empty())
            .ok_or_else(|| AppError::Auth("device login response has no country code".into()))?;

        let display_name = user
            .full_name
            .filter(|value| !value.is_empty())
            .or_else(|| user.nickname.filter(|value| !value.is_empty()))
            .or_else(|| user.first_name.filter(|value| !value.is_empty()));

        let auth = AuthData {
            token: token.access_token,
            refresh_token: token.refresh_token.ok_or_else(|| {
                AppError::Auth("device login response has no refresh token".into())
            })?,
            expires_at: now_timestamp() + token.expires_in,
            user_id,
            country_code,
            email: user.email.filter(|value| !value.is_empty()),
            display_name,
            source: AuthSource::Device,
        };
        self.store_auth(&auth)?;
        Ok(DevicePoll::Success(auth))
    }

    /// Import access + refresh tokens copied from Tidal's web player.
    pub async fn import_browser_tokens(
        &self,
        token: &str,
        refresh_token: &str,
    ) -> Result<AuthData, AppError> {
        let token = clean_token_input(token);
        let refresh_token = refresh_token.trim().to_owned();

        if token.is_empty() {
            return Err(AppError::InvalidInput("Access token is empty.".into()));
        }
        if refresh_token.is_empty() {
            return Err(AppError::InvalidInput("Refresh token is empty.".into()));
        }

        let claims = parse_jwt_claims(&token).map_err(AppError::InvalidInput)?;

        // Ask Tidal for the session so we know the token is valid and can fill
        // missing user/country values. The token is never verified locally.
        let session = self.fetch_session(&token).await?;
        let user_id = value_to_string(session.user_id.as_ref())
            .or(claims.user_id)
            .ok_or_else(|| {
                AppError::InvalidInput("Token doesn't contain a user id (userId / sub).".into())
            })?;
        let country_code = session
            .country_code
            .or(claims.country_code)
            .ok_or_else(|| {
                AppError::InvalidInput("Token doesn't contain a country code (cc).".into())
            })?;

        let auth = AuthData {
            token,
            refresh_token,
            expires_at: claims.expires_at,
            user_id,
            country_code,
            email: None,
            display_name: None,
            source: AuthSource::Browser,
        };
        self.store_auth(&auth)?;
        Ok(auth)
    }

    async fn fetch_session(&self, token: &str) -> Result<SessionResponse, AppError> {
        let response = self
            .inner
            .client
            .get(format!("{API_URL}/sessions"))
            .query(&[("deviceType", "BROWSER")])
            .bearer_auth(token)
            .header("Accept", "application/json")
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            if status == 401 || status == 403 {
                return Err(AppError::InvalidInput(
                    "The access token was rejected by Tidal. Copy a fresh token and try again."
                        .into(),
                ));
            }
            return Err(AppError::Auth(format!(
                "session check failed ({status}): {body}"
            )));
        }

        response
            .json::<SessionResponse>()
            .await
            .map_err(|error| AppError::Auth(format!("invalid session response: {error}")))
    }

    /// Clear local auth and tell Tidal to revoke the token (best effort).
    pub async fn logout(&self) -> Result<(), AppError> {
        let token = self.snapshot().map(|auth| auth.token);
        if let Some(token) = token.filter(|value| !value.is_empty()) {
            let request = self
                .inner
                .client
                .post(format!("{API_URL}/logout"))
                .bearer_auth(&token)
                .send();
            match tokio::time::timeout(std::time::Duration::from_secs(4), request).await {
                Ok(Ok(response)) => {
                    if !response.status().is_success() {
                        tracing::warn!("Tidal logout returned {}", response.status());
                    }
                }
                Ok(Err(error)) => tracing::warn!("Tidal logout request failed: {error}"),
                Err(_) => tracing::warn!("Tidal logout request timed out"),
            }
        }

        *self
            .inner
            .data
            .write()
            .unwrap_or_else(|error| error.into_inner()) = None;
        *self.inner.hires_token.lock().await = None;
        self.inner.storage.clear_auth()?;
        Ok(())
    }
}

fn clean_token_input(input: &str) -> String {
    let trimmed = input.trim();
    let without_prefix = trimmed
        .strip_prefix("Bearer ")
        .or_else(|| trimmed.strip_prefix("bearer "))
        .unwrap_or(trimmed);
    without_prefix
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect()
}

fn value_to_string(value: Option<&serde_json::Value>) -> Option<String> {
    match value? {
        serde_json::Value::String(text) if !text.is_empty() => Some(text.clone()),
        serde_json::Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// Decode (without verifying) a Tidal JWT payload.
pub fn parse_jwt_claims(token: &str) -> Result<JwtClaims, String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err("The access token is not a normal three-section JWT.".into());
    }

    let payload = parts[1].trim_end_matches('=');
    let decoded = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| "The JWT payload could not be decoded.".to_string())?;
    let data: serde_json::Value = serde_json::from_slice(&decoded)
        .map_err(|_| "The JWT payload is not valid JSON.".to_string())?;
    let Some(object) = data.as_object() else {
        return Err("The JWT payload is not a JSON object.".into());
    };

    let expires_at = match object.get("exp") {
        Some(serde_json::Value::Number(number)) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|value| value as i64))
            .ok_or_else(|| "The JWT exp claim is not a number.".to_string())?,
        Some(serde_json::Value::String(text)) => text
            .parse::<i64>()
            .map_err(|_| "The JWT exp claim is not a number.".to_string())?,
        _ => return Err("The JWT is missing its exp claim.".into()),
    };

    let user_id = ["userId", "user_id", "uid", "userid", "sub"]
        .iter()
        .find_map(|key| value_to_string(object.get(*key)));
    let country_code = ["cc", "countryCode", "country_code", "country"]
        .iter()
        .find_map(|key| value_to_string(object.get(*key)));

    Ok(JwtClaims {
        expires_at,
        user_id,
        country_code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jwt_with_payload(payload: &str) -> String {
        let encoded = URL_SAFE_NO_PAD.encode(payload.as_bytes());
        format!("header.{encoded}.signature")
    }

    #[test]
    fn decodes_jwt_claims() {
        let token = jwt_with_payload(r#"{"exp":1700000000,"userId":"123","countryCode":"ID"}"#);
        let claims = parse_jwt_claims(&token).unwrap();
        assert_eq!(claims.expires_at, 1_700_000_000);
        assert_eq!(claims.user_id.as_deref(), Some("123"));
        assert_eq!(claims.country_code.as_deref(), Some("ID"));
    }

    #[test]
    fn decodes_alternate_claim_names() {
        let token = jwt_with_payload(r#"{"exp":"1700000001","sub":42,"cc":"US"}"#);
        let claims = parse_jwt_claims(&token).unwrap();
        assert_eq!(claims.expires_at, 1_700_000_001);
        assert_eq!(claims.user_id.as_deref(), Some("42"));
        assert_eq!(claims.country_code.as_deref(), Some("US"));
    }

    #[test]
    fn rejects_invalid_tokens() {
        assert!(parse_jwt_claims("not-a-jwt").is_err());
        let bad = jwt_with_payload("not json");
        assert!(parse_jwt_claims(&bad).is_err());
        let no_exp = jwt_with_payload(r#"{"userId":"1","cc":"ID"}"#);
        assert!(parse_jwt_claims(&no_exp).is_err());
    }

    #[test]
    fn strips_bearer_prefix_and_whitespace() {
        assert_eq!(clean_token_input("Bearer abc.def.ghi"), "abc.def.ghi");
        assert_eq!(clean_token_input("  abc.def.ghi \n"), "abc.def.ghi");
    }
}
