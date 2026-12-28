use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use anyhow::{Context, Result, anyhow};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::models::{
    DanmakuPage, Episode, HotSearch, Page, PlaybackResult, Recommend, Series, SeriesSummary,
    ShortRanking,
};

#[derive(Debug, Serialize)]
struct RpcRequest {
    id: u64,
    method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct RpcError {
    code: String,
    message: String,
}

#[derive(Debug, Deserialize)]
struct RpcResponse {
    id: u64,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<RpcError>,
}

type PendingMap = Arc<Mutex<HashMap<u64, mpsc::Sender<Result<Value>>>>>;

struct BridgeProcess {
    child: Child,
    stdin: ChildStdin,
    pending: PendingMap,
}

impl Drop for BridgeProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 线程安全的 openhongguo Go Bridge 客户端（JSON-RPC over stdio）
#[derive(Clone)]
pub struct OhgBridge {
    inner: Arc<Mutex<Option<BridgeProcess>>>,
    next_id: Arc<AtomicU64>,
}

impl OhgBridge {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
            next_id: Arc::new(AtomicU64::new(1)),
        }
    }

    fn locate_bridge_binary() -> Option<PathBuf> {
        if let Ok(env_path) = std::env::var("OHG_BRIDGE_BIN") {
            let p = PathBuf::from(env_path);
            if p.is_file() {
                return Some(p);
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let candidate = dir.join("ohg-bridge");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        for rel in [
            "bridge/ohg-bridge",
            "bin/ohg-bridge",
            "target/ohg-bridge",
            "./ohg-bridge",
        ] {
            let p = PathBuf::from(rel);
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }

    fn spawn_process() -> Result<BridgeProcess> {
        let mut cmd = if let Some(bin) = Self::locate_bridge_binary() {
            Command::new(bin)
        } else {
            // 开发模式回退：直接通过 `go run ./bridge` 启动
            let mut c = Command::new("go");
            c.arg("run").arg(".").current_dir("bridge");
            c
        };

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        let mut child = cmd.spawn().context(
            "无法启动 ohg-bridge（请先运行 `make bridge` 编译 Go Bridge，或确保 PATH 中存在 go）",
        )?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("无法获取 bridge stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("无法获取 bridge stdout"))?;

        let pending: PendingMap = Arc::new(Mutex::new(HashMap::new()));
        let reader_pending = Arc::clone(&pending);

        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<RpcResponse>(&line) {
                    Ok(resp) => {
                        let tx = reader_pending.lock().ok().and_then(|mut m| m.remove(&resp.id));
                        if let Some(tx) = tx {
                            let outcome = if let Some(err) = resp.error {
                                Err(anyhow!("[{}] {}", err.code, err.message))
                            } else {
                                Ok(resp.result.unwrap_or(Value::Null))
                            };
                            let _ = tx.send(outcome);
                        }
                    }
                    Err(e) => {
                        eprintln!("ohg-bridge invalid json response: {e}");
                    }
                }
            }
            if let Ok(mut map) = reader_pending.lock() {
                for (_, tx) in map.drain() {
                    let _ = tx.send(Err(anyhow!("ohg-bridge 进程意外退出")));
                }
            }
        });

        Ok(BridgeProcess {
            child,
            stdin,
            pending,
        })
    }

    pub fn call<T: DeserializeOwned>(&self, method: &str, params: Option<Value>) -> Result<T> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = RpcRequest {
            id,
            method: method.to_string(),
            params,
        };
        let payload = serde_json::to_string(&req)?;
        let (tx, rx) = mpsc::channel();

        {
            let mut guard = self.inner.lock().map_err(|_| anyhow!("bridge lock poisoned"))?;
            if guard.is_none() {
                *guard = Some(Self::spawn_process()?);
            }
            let proc = guard.as_mut().unwrap();
            proc.pending
                .lock()
                .map_err(|_| anyhow!("pending lock poisoned"))?
                .insert(id, tx);

            if let Err(e) = writeln!(proc.stdin, "{payload}").and_then(|_| proc.stdin.flush()) {
                proc.pending.lock().ok().map(|mut m| m.remove(&id));
                *guard = None;
                return Err(anyhow!("向 ohg-bridge 发送请求失败: {e}"));
            }
        }

        let value = rx
            .recv()
            .map_err(|_| anyhow!("等待 ohg-bridge 响应失败"))??;
        serde_json::from_value(value).context("解析 openhongguo 返回数据失败")
    }

    pub fn discover(&self, channel: &str, cursor: &str) -> Result<Page<SeriesSummary>> {
        self.call(
            "discover",
            Some(json!({ "channel": channel, "cursor": cursor })),
        )
    }

    pub fn search(&self, query: &str, cursor: &str, filters: &[String]) -> Result<Page<SeriesSummary>> {
        self.call(
            "search",
            Some(json!({
                "query": query,
                "cursor": cursor,
                "filters": filters,
            })),
        )
    }

    pub fn hot_search(&self) -> Result<HotSearch> {
        self.call("hot_search", None)
    }

    pub fn short_rank(&self, content: &str, board: &str, cursor: &str) -> Result<ShortRanking> {
        self.call(
            "short_rank",
            Some(json!({
                "content": content,
                "board": board,
                "cursor": cursor,
            })),
        )
    }

    pub fn get_series(&self, series_id: &str) -> Result<Series> {
        self.call("get_series", Some(json!({ "series_id": series_id })))
    }

    pub fn list_episodes(&self, series_id: &str, cursor: &str) -> Result<Page<Episode>> {
        self.call(
            "list_episodes",
            Some(json!({
                "series_id": series_id,
                "cursor": cursor,
                "page_size": 100,
            })),
        )
    }

    pub fn list_danmaku(
        &self,
        series_id: &str,
        episode_id: &str,
        start_ms: i64,
    ) -> Result<DanmakuPage> {
        self.call(
            "list_danmaku",
            Some(json!({
                "series_id": series_id,
                "episode_id": episode_id,
                "start_ms": start_ms,
                "page_size": 90,
            })),
        )
    }

    pub fn series_recommend(&self, series_id: &str) -> Result<Recommend> {
        self.call("series_recommend", Some(json!({ "series_id": series_id })))
    }

    pub fn resolve_playback(&self, episode_id: &str) -> Result<PlaybackResult> {
        self.call("resolve_playback", Some(json!({ "episode_id": episode_id })))
    }

    pub fn reset_device(&self) -> Result<()> {
        let _: Value = self.call("reset_device", None)?;
        Ok(())
    }
}
