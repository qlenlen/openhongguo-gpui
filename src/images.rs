use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

/// 本地封面缓存目录（用于把远程封面图下载到本地路径后交给 GPUI `img(PathBuf)` 渲染）
pub fn cache_dir() -> PathBuf {
    let mut dir = dirs::cache_dir().unwrap_or_else(std::env::temp_dir);
    dir.push("openhongguo-gpui");
    dir.push("covers");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn cached_path_for(url: &str) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    let key = hasher.finish();
    cache_dir().join(format!("{key:016x}.img"))
}

/// 同步下载封面图到本地缓存文件（应在后台线程池中调用）
pub fn fetch_cover_to_cache(url: &str) -> Option<PathBuf> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    let path = cached_path_for(url);
    if path.is_file() && fs::metadata(&path).map(|m| m.len() > 128).unwrap_or(false) {
        return Some(path);
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(12))
        .build();

    let resp = agent
        .get(url)
        .set("User-Agent", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")
        .call()
        .ok()?;

    let mut bytes = Vec::new();
    resp.into_reader()
        .take(5 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;

    if bytes.len() < 128 {
        return None;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, &bytes).ok()?;
    fs::rename(&tmp, &path).ok()?;
    Some(path)
}
