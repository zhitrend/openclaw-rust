use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use std::process::Stdio;

const OPENCLAW_GATEWAY_PORT: u16 = 18789;
const MAX_RESTART_ATTEMPTS: u32 = 5;
const INITIAL_BACKOFF_MS: u64 = 1000;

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
    process: Arc<Mutex<Option<Child>>>,
    status: Arc<Mutex<GatewayStatus>>,
    running: Arc<AtomicBool>,
    token: Arc<Mutex<Option<String>>>,
    restart_count: Arc<Mutex<u32>>,
}

impl GatewayManager {
    pub fn new() -> Self {
        Self {
            process: Arc::new(Mutex::new(None)),
            status: Arc::new(Mutex::new(GatewayStatus::default())),
            running: Arc::new(AtomicBool::new(false)),
            token: Arc::new(Mutex::new(None)),
            restart_count: Arc::new(Mutex::new(0)),
        }
    }

    pub async fn get_status(&self) -> GatewayStatus {
        let status = self.status.lock().await;
        status.clone()
    }

    pub async fn start(&self, token: Option<String>) -> Result<(), String> {
        if self.running.load(Ordering::SeqCst) {
            return Ok(());
        }

        *self.token.lock().await = token;
        *self.restart_count.lock().await = 0;
        self.running.store(true, Ordering::SeqCst);

        let process_clone = self.process.clone();
        let status_clone = self.status.clone();
        let running_clone = self.running.clone();
        let token_clone = self.token.clone();
        let restart_count_clone = self.restart_count.clone();

        tokio::spawn(async move {
            Self::supervise(
                process_clone,
                status_clone,
                running_clone,
                token_clone,
                restart_count_clone,
            )
            .await;
        });

        Ok(())
    }

    async fn supervise(
        process: Arc<Mutex<Option<Child>>>,
        status: Arc<Mutex<GatewayStatus>>,
        running: Arc<AtomicBool>,
        token: Arc<Mutex<Option<String>>>,
        restart_count: Arc<Mutex<u32>>,
    ) {
        while running.load(Ordering::SeqCst) {
            let current_token = token.lock().await.clone();
            let mut current_status = status.lock().await.clone();

            let openclaw = std::env::var("OPENCLAW_CLI").unwrap_or_else(|_| "openclaw".to_string());
            let mut cmd = Command::new(&openclaw);
            cmd.args(["gateway", "serve", "--port", &current_status.port.to_string()]);

            if let Some(t) = current_token {
                cmd.args(["--token", &t]);
            }

            match cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
                Ok(mut child) => {
                    let pid = child.id();
                    *process.lock().await = Some(child);
                    
                    {
                        let mut st_lock = status.lock().await;
                        st_lock.state = "running".to_string();
                        st_lock.pid = pid;
                        st_lock.error = None;
                    }

                    *restart_count.lock().await = 0; // reset on successful spawn

                    let mut child_guard = process.lock().await;
                    if let Some(ref mut c) = *child_guard {
                        let _ = c.wait().await;
                    }
                    drop(child_guard);

                    // Child exited
                    *process.lock().await = None;

                    if !running.load(Ordering::SeqCst) {
                        break;
                    }

                    // Crash recovery / backoff
                    let mut rc = restart_count.lock().await;
                    *rc += 1;
                    if *rc > MAX_RESTART_ATTEMPTS {
                        let mut st_lock = status.lock().await;
                        st_lock.state = "failed".to_string();
                        st_lock.pid = None;
                        st_lock.error = Some("Max restart attempts exceeded".to_string());
                        running.store(false, Ordering::SeqCst);
                        break;
                    } else {
                        let backoff = INITIAL_BACKOFF_MS * (2_u64.pow(*rc - 1));
                        let mut st_lock = status.lock().await;
                        st_lock.state = "restarting".to_string();
                        st_lock.pid = None;
                        drop(st_lock);
                        tokio::time::sleep(Duration::from_millis(backoff)).await;
                    }
                }
                Err(e) => {
                    let mut st_lock = status.lock().await;
                    st_lock.state = "failed".to_string();
                    st_lock.pid = None;
                    st_lock.error = Some(format!("Failed to start process: {}", e));
                    running.store(false, Ordering::SeqCst);
                    break;
                }
            }
        }

        // Clean up status if we exit normally fully stopped
        if !running.load(Ordering::SeqCst) {
            let mut st_lock = status.lock().await;
            if st_lock.state != "failed" {
                st_lock.state = "stopped".to_string();
                st_lock.pid = None;
            }
        }
    }

    pub async fn stop(&self) -> Result<(), String> {
        self.running.store(false, Ordering::SeqCst);
        let mut child_opt = self.process.lock().await;
        if let Some(mut child) = child_opt.take() {
            let _ = child.kill().await;
        }
        
        let mut st_lock = self.status.lock().await;
        st_lock.state = "stopped".to_string();
        st_lock.pid = None;
        
        Ok(())
    }

    pub async fn restart(&self, token: Option<String>) -> Result<(), String> {
        self.stop().await?;
        self.start(token).await
    }

    pub async fn reload(&self) -> Result<(), String> {
        let status = self.status.lock().await;
        let pid_opt = status.pid;
        drop(status);
        
        if let Some(pid) = pid_opt {
            #[cfg(unix)]
            {
                let _ = Command::new("kill")
                    .arg("-USR1")
                    .arg(pid.to_string())
                    .spawn();
                Ok(())
            }
            #[cfg(windows)]
            {
                Err("Reload not supported on Windows, please restart".to_string())
            }
        } else {
            Err("Gateway not running".to_string())
        }
    }

    pub async fn rpc(&self, method: &str, params: serde_json::Value, _timeout_ms: u64) -> Result<serde_json::Value, String> {
        let client = reqwest::Client::new();
        let port = self.status.lock().await.port;
        let url = format!("http://127.0.0.1:{}/rpc", port);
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
        let port = self.status.lock().await.port;
        let url = format!("http://127.0.0.1:{}/health", port);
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
