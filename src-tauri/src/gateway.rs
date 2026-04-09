use serde::{Deserialize, Serialize};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const OPENCLAW_GATEWAY_PORT: u16 = 18789;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayStatus {
    pub state: String,
    pub port: u16,
    pub pid: Option<u32>,
    pub error: Option<String>,
}

impl Default for GatewayStatus {
    fn default() -> Self {
        Self {
            state: "stopped".to_string(),
            port: OPENCLAW_GATEWAY_PORT,
            pid: None,
            error: None,
        }
    }
}

pub struct GatewayManager {
    process: Option<Child>,
    status: GatewayStatus,
    running: Arc<AtomicBool>,
}

impl GatewayManager {
    pub fn new() -> Self {
        Self {
            process: None,
            status: GatewayStatus::default(),
            running: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn get_status(&self) -> GatewayStatus {
        self.status.clone()
    }

    pub fn start(&mut self) -> Result<(), String> {
        if self.running.load(Ordering::SeqCst) {
            return Ok(());
        }

        // Try to run openclaw from PATH or common locations
        let openclaw = std::env::var("OPENCLAW_CLI")
            .unwrap_or_else(|_| "openclaw".to_string());

        let child = Command::new(&openclaw)
            .args(["gateway", "serve", "--port", &self.status.port.to_string()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to start OpenClaw Gateway: {}", e))?;

        let pid = child.id();
        self.process = Some(child);
        self.running.store(true, Ordering::SeqCst);
        self.status = GatewayStatus {
            state: "running".to_string(),
            port: self.status.port,
            pid: Some(pid),
            error: None,
        };

        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), String> {
        if let Some(mut child) = self.process.take() {
            let _ = child.kill();
            self.running.store(false, Ordering::SeqCst);
        }
        self.status = GatewayStatus::default();
        Ok(())
    }

    pub fn restart(&mut self) -> Result<(), String> {
        self.stop()?;
        self.start()
    }

    pub fn reload(&self) -> Result<(), String> {
        if let Some(pid) = self.status.pid {
            #[cfg(unix)]
            {
                use std::process::Command;
                let _ = Command::new("kill")
                    .arg("-USR1")
                    .arg(pid.to_string())
                    .spawn();
                Ok(())
            }
            #[cfg(windows)]
            {
                // Windows doesn't have USR1, usually we restart or use another mechanism
                Err("Reload not supported on Windows, please restart".to_string())
            }
        } else {
            Err("Gateway not running".to_string())
        }
    }

    pub async fn rpc(&self, method: &str, params: serde_json::Value, _timeout_ms: u64) -> Result<serde_json::Value, String> {
        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{}/rpc", self.status.port);
        let body = serde_json::json!({
            "type": "req",
            "method": method,
            "params": params
        });

        let response = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let json: serde_json::Value = response.json().await.map_err(|e| e.to_string())?;
        Ok(json)
    }

    pub async fn check_health(&self) -> serde_json::Value {
        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{}/health", self.status.port);
        match client.get(&url).send().await {
            Ok(res) => {
                let status = res.status();
                serde_json::json!({
                    "ok": status.is_success(),
                    "status": status.as_u16()
                })
            }
            Err(e) => {
                serde_json::json!({
                    "ok": false,
                    "error": e.to_string()
                })
            }
        }
    }
}
