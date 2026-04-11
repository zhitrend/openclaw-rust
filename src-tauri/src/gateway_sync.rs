use std::time::Duration;
use tokio::time::sleep;

pub async fn start_config_sync() {
    log::info!("Starting config sync interval");
    loop {
        sleep(Duration::from_secs(60)).await;
        // In a full implementation, we would diff `openclaw.json` with the running gateway
        // and notify `clawhub`.
    }
}
