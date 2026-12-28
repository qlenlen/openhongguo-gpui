use std::process::{Command, Stdio};

use anyhow::{Result, anyhow};

use crate::models::PlaybackResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerKind {
    Mpv,
    Ffplay,
    Iina,
    Vlc,
}

impl PlayerKind {
    pub fn label(self) -> &'static str {
        match self {
            PlayerKind::Mpv => "mpv",
            PlayerKind::Ffplay => "ffplay",
            PlayerKind::Iina => "IINA",
            PlayerKind::Vlc => "VLC",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "mpv" => Some(PlayerKind::Mpv),
            "ffplay" => Some(PlayerKind::Ffplay),
            "iina" => Some(PlayerKind::Iina),
            "vlc" => Some(PlayerKind::Vlc),
            _ => None,
        }
    }
}

fn command_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn detect_available_players() -> Vec<PlayerKind> {
    let mut found = Vec::new();
    if command_exists("mpv") {
        found.push(PlayerKind::Mpv);
    }
    if command_exists("ffplay") {
        found.push(PlayerKind::Ffplay);
    }
    if command_exists("iina") {
        found.push(PlayerKind::Iina);
    }
    if command_exists("vlc") {
        found.push(PlayerKind::Vlc);
    }
    found
}

/// 调用本地播放器播放解析后的分集流（自动适配普通流与 cenc-aes-ctr 加密流）
pub fn launch_playback(
    result: &PlaybackResult,
    title: &str,
    preferred_player: &str,
    preferred_quality: Option<&str>,
) -> Result<String> {
    let stream = result
        .playback
        .pick_stream(preferred_quality)
        .ok_or_else(|| anyhow!("当前分集没有可用的播放地址"))?;

    let key_hex = result
        .content_key
        .as_ref()
        .map(|k| k.key.trim())
        .filter(|k| !k.is_empty());

    let available = detect_available_players();
    let chosen = PlayerKind::from_name(preferred_player)
        .filter(|p| available.contains(p))
        .or_else(|| {
            if key_hex.is_some() {
                // 加密流优先使用支持 decryption_key 的 mpv 或 ffplay
                if available.contains(&PlayerKind::Mpv) {
                    Some(PlayerKind::Mpv)
                } else if available.contains(&PlayerKind::Ffplay) {
                    Some(PlayerKind::Ffplay)
                } else {
                    available.first().copied()
                }
            } else {
                available.first().copied()
            }
        })
        .ok_or_else(|| {
            anyhow!("未检测到可用播放器，请安装 mpv 或 ffmpeg/ffplay（macOS 可执行: brew install mpv ffmpeg）")
        })?;

    let mut cmd = match chosen {
        PlayerKind::Mpv => {
            let mut c = Command::new("mpv");
            c.arg(format!("--force-media-title={title}"));
            if let Some(hex) = key_hex {
                c.arg(format!("--demuxer-lavf-o=decryption_key={hex}"));
            }
            if !result.playback.audio_url.is_empty() {
                c.arg(format!("--audio-file={}", result.playback.audio_url));
            }
            c.arg(&stream.url);
            c
        }
        PlayerKind::Ffplay => {
            let mut c = Command::new("ffplay");
            c.arg("-autoexit")
                .arg("-window_title")
                .arg(title);
            if let Some(hex) = key_hex {
                c.arg("-decryption_key").arg(hex);
            }
            c.arg(&stream.url);
            c
        }
        PlayerKind::Iina => {
            if key_hex.is_some() {
                return Err(anyhow!(
                    "当前分集为加密流，IINA 暂不支持直接传入 CENC 密钥，请切换为 mpv 或 ffplay"
                ));
            }
            let mut c = Command::new("iina");
            c.arg("--no-stdin").arg(&stream.url);
            c
        }
        PlayerKind::Vlc => {
            if key_hex.is_some() {
                return Err(anyhow!(
                    "当前分集为加密流，VLC 暂不支持直接传入 CENC 密钥，请切换为 mpv 或 ffplay"
                ));
            }
            let mut c = Command::new("vlc");
            c.arg("--meta-title").arg(title).arg(&stream.url);
            c
        }
    };

    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;

    let def = if stream.definition.is_empty() {
        "默认画质"
    } else {
        &stream.definition
    };
    let drm_tag = if key_hex.is_some() { "（已自动注入解密密钥）" } else { "" };
    Ok(format!("已通过 {} 播放 [{}]{}", chosen.label(), def, drm_tag))
}
