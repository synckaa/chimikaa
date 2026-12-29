use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AuthSource {
    /// Token obtained from the normal Tidal device login.
    #[default]
    Device,
    /// Access + refresh tokens copied from Tidal's web player.
    Browser,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AuthData {
    pub token: String,
    pub refresh_token: String,
    pub expires_at: i64,
    pub user_id: String,
    pub country_code: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub source: AuthSource,
}

impl AuthData {
    pub fn is_complete(&self) -> bool {
        !self.token.is_empty() && !self.user_id.is_empty() && !self.country_code.is_empty()
    }
}
