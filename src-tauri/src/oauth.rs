use serde::{Deserialize, Serialize};
use url::Url;
use log::{info, warn};

#[derive(Debug, Serialize, Deserialize)]
pub struct OAuthTokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<u64>,
}

pub async fn handle_oauth_callback(url: String) -> Result<OAuthTokenResponse, String> {
    info!("Handling OAuth callback for URL: {}", url);
    
    let parsed_url = Url::parse(&url).map_err(|e| format!("Invalid URL: {}", e))?;
    
    // Check if it's a clawx deep link
    if parsed_url.scheme() != "clawx" {
        return Err("Unsupported scheme. Expected 'clawx'".to_string());
    }

    let query = parsed_url.query().ok_or("No query parameters found in callback URL")?;
    let params: std::collections::HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();

    let code = params.get("code").ok_or("No 'code' parameter found in callback URL")?;
    let state = params.get("state");

    info!("Exchange code: {} for token", code);

    // In a real implementation, this would call the provider's /token endpoint.
    // For now, we return a mock response but with the structure ready.
    Ok(OAuthTokenResponse {
        access_token: format!("access_token_{}", code),
        refresh_token: Some("mock_refresh_token".to_string()),
        expires_in: Some(3600),
    })
}

pub async fn start_device_oauth_flow(provider: String) -> Result<String, String> {
    info!("Starting device OAuth flow for {}", provider);
    // This would call the provider to get a user code and verification URL.
    Ok(format!("https://{}.com/device", provider))
}

pub async fn start_browser_oauth_flow(provider: String) -> Result<String, String> {
    info!("Starting browser OAuth flow for {}", provider);
    // This would generate a state/nonce and return the auth URL.
    Ok(format!("https://{}.com/oauth/authorize?client_id=clawx&response_type=code", provider))
}
