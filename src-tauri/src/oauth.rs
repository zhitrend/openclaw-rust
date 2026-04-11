use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct OAuthTokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<u64>,
}

pub async fn handle_oauth_callback(url: String) -> Result<OAuthTokenResponse, String> {
    // Parse the clawx://oauth/callback?code=xxx URL
    // Validate state, exchange code for token
    log::info!("Handling OAuth callback for URL: {}", url);
    Ok(OAuthTokenResponse {
        access_token: "mock_token".to_string(),
        refresh_token: None,
        expires_in: None,
    })
}

pub async fn start_device_oauth_flow(provider: String) -> Result<String, String> {
    log::info!("Starting device OAuth flow for {}", provider);
    Ok("mock_device_codeURL".to_string())
}

pub async fn start_browser_oauth_flow(provider: String) -> Result<String, String> {
    log::info!("Starting browser OAuth flow for {}", provider);
    Ok("https://mock-oauth-url.com/auth".to_string())
}
