use anyhow::{Context, Result};
use reqwest::multipart::{Form, Part};
use serde_json::json;
use tracing::{info, warn};

use crate::config::AppConfig;

/// Payload describing a single video item to publish to a Telegram channel.
pub struct TelegramPostItem<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub tag: &'a str,
    pub date_str: &'a str,
    pub views_str: &'a str,
    pub thumb_url: &'a str,
    pub mp4_url: &'a str,
    pub play_url: &'a str,
    /// Optional already-downloaded MP4 bytes (e.g. <= 8 MB clip) to avoid double-fetching.
    pub preloaded_bytes: Option<&'a [u8]>,
}

/// Lightweight HTTP client for Telegram Bot API (`sendVideo`, `sendPhoto`, `sendMessage`).
pub struct TelegramClient {
    http: reqwest::Client,
    bot_token: String,
    channel_id: String,
    media_proxy_url: String,
    public_url: String,
    use_render_stream: bool,
}

impl TelegramClient {
    /// Build a Telegram client from `AppConfig`. Returns `None` if token or channel ID is unset.
    pub fn from_config(config: &AppConfig) -> Option<Self> {
        if !config.telegram_enabled() {
            return None;
        }
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(90))
            .build()
            .ok()?;

        Some(Self {
            http,
            bot_token: config.telegram_bot_token.clone(),
            channel_id: config.telegram_channel_id.clone(),
            media_proxy_url: config.telegram_media_proxy_url.clone(),
            public_url: config.public_url.clone(),
            use_render_stream: config.telegram_use_render_stream,
        })
    }

    /// Post a video to the configured Telegram channel.
    /// Prioritizes zero-Render-bandwidth URL / Cloudflare Worker delivery, falls back to
    /// multipart upload for small preloaded clips, and finally thumbnail + Web Player button.
    pub async fn post_item(&self, item: &TelegramPostItem<'_>) -> Result<()> {
        let caption = build_caption(item);

        // 1. Try sending full playable video via zero-Render-bandwidth proxy or open CDN URL
        if !item.mp4_url.is_empty() && !item.mp4_url.contains(".m3u8") {
            if !self.media_proxy_url.is_empty() {
                let proxied = build_proxy_url(&self.media_proxy_url, item.mp4_url);
                match self.send_video_by_url(&proxied, &caption, item.play_url).await {
                    Ok(()) => {
                        info!("📱 Telegram: posted full video {} via media proxy", item.id);
                        return Ok(());
                    }
                    Err(e) => {
                        warn!("Telegram proxy sendVideo failed for {}: {:#}", item.id, e);
                    }
                }
            } else if !item.mp4_url.contains("fsiblog") {
                match self.send_video_by_url(item.mp4_url, &caption, item.play_url).await {
                    Ok(()) => {
                        info!("📱 Telegram: posted full video {} via direct CDN URL", item.id);
                        return Ok(());
                    }
                    Err(e) => {
                        warn!("Telegram direct sendVideo failed for {}: {:#}", item.id, e);
                    }
                }
            }
        }

        // 2. If small clip bytes are already in memory (<= 8 MB), upload multipart directly
        if let Some(bytes) = item.preloaded_bytes {
            if !bytes.is_empty() && bytes.len() <= 49 * 1024 * 1024 {
                let filename = format!("{}.mp4", sanitize_filename(item.id));
                match self
                    .send_video_multipart(bytes.to_vec(), &filename, &caption, item.play_url)
                    .await
                {
                    Ok(()) => {
                        info!(
                            "📱 Telegram: uploaded full video {} ({:.1} MB)",
                            item.id,
                            bytes.len() as f64 / (1024.0 * 1024.0)
                        );
                        return Ok(());
                    }
                    Err(e) => {
                        warn!("Telegram multipart upload failed for {}: {:#}", item.id, e);
                    }
                }
            }
        }

        // 3. Optional Render stream fallback (only when explicitly enabled via TELEGRAM_USE_RENDER_STREAM=true)
        if self.use_render_stream && !item.mp4_url.is_empty() && !item.mp4_url.contains(".m3u8") {
            let stream_url = format!(
                "{}/stream/video.mp4?url={}",
                self.public_url,
                crate::web::encode_hex(item.mp4_url)
            );
            match self.send_video_by_url(&stream_url, &caption, item.play_url).await {
                Ok(()) => {
                    info!("📱 Telegram: posted full video {} via Render stream", item.id);
                    return Ok(());
                }
                Err(e) => {
                    warn!("Telegram Render stream sendVideo failed for {}: {:#}", item.id, e);
                }
            }
        }

        // 4. Fallback: send high-res thumbnail photo with Watch Stream inline button
        if !item.thumb_url.is_empty() {
            if let Ok(()) = self.send_photo(item.thumb_url, &caption, item.play_url).await {
                info!("📱 Telegram: posted preview + stream link for {}", item.id);
                return Ok(());
            }
        }

        // 5. Final fallback: text message with Watch Stream inline button
        self.send_message(&caption, item.play_url).await?;
        info!("📱 Telegram: posted message + stream link for {}", item.id);
        Ok(())
    }

    async fn send_video_by_url(&self, video_url: &str, caption: &str, play_url: &str) -> Result<()> {
        let endpoint = format!("https://api.telegram.org/bot{}/sendVideo", self.bot_token);
        let payload = json!({
            "chat_id": self.channel_id,
            "video": video_url,
            "caption": caption,
            "parse_mode": "HTML",
            "supports_streaming": true,
            "reply_markup": build_inline_keyboard(play_url),
        });

        let resp = self.http.post(&endpoint).json(&payload).send().await?;
        check_telegram_response(resp).await
    }

    async fn send_video_multipart(
        &self,
        bytes: Vec<u8>,
        filename: &str,
        caption: &str,
        play_url: &str,
    ) -> Result<()> {
        let endpoint = format!("https://api.telegram.org/bot{}/sendVideo", self.bot_token);
        let part = Part::bytes(bytes)
            .file_name(filename.to_string())
            .mime_str("video/mp4")?;
        let markup = build_inline_keyboard(play_url).to_string();

        let form = Form::new()
            .text("chat_id", self.channel_id.clone())
            .text("caption", caption.to_string())
            .text("parse_mode", "HTML".to_string())
            .text("supports_streaming", "true".to_string())
            .text("reply_markup", markup)
            .part("video", part);

        let resp = self.http.post(&endpoint).multipart(form).send().await?;
        check_telegram_response(resp).await
    }

    async fn send_photo(&self, photo_url: &str, caption: &str, play_url: &str) -> Result<()> {
        let endpoint = format!("https://api.telegram.org/bot{}/sendPhoto", self.bot_token);
        let payload = json!({
            "chat_id": self.channel_id,
            "photo": photo_url,
            "caption": caption,
            "parse_mode": "HTML",
            "reply_markup": build_inline_keyboard(play_url),
        });

        let resp = self.http.post(&endpoint).json(&payload).send().await?;
        check_telegram_response(resp).await
    }

    async fn send_message(&self, text: &str, play_url: &str) -> Result<()> {
        let endpoint = format!("https://api.telegram.org/bot{}/sendMessage", self.bot_token);
        let payload = json!({
            "chat_id": self.channel_id,
            "text": text,
            "parse_mode": "HTML",
            "disable_web_page_preview": false,
            "reply_markup": build_inline_keyboard(play_url),
        });

        let resp = self.http.post(&endpoint).json(&payload).send().await?;
        check_telegram_response(resp).await
    }
}

async fn check_telegram_response(resp: reqwest::Response) -> Result<()> {
    let status = resp.status();
    let body = resp.text().await.context("Failed reading Telegram API response")?;
    if !status.is_success() {
        anyhow::bail!("Telegram API HTTP {}: {}", status, body);
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
        if val.get("ok").and_then(|v| v.as_bool()) == Some(false) {
            let desc = val
                .get("description")
                .and_then(|d| d.as_str())
                .unwrap_or("Unknown error");
            anyhow::bail!("Telegram API error: {}", desc);
        }
    }
    Ok(())
}

fn build_inline_keyboard(play_url: &str) -> serde_json::Value {
    json!({
        "inline_keyboard": [
            [
                { "text": "▶️ Watch Stream Mirror", "url": play_url }
            ]
        ]
    })
}

fn build_caption(item: &TelegramPostItem<'_>) -> String {
    let mut caption = format!("<b>{}</b>\n\n{}", escape_html(item.title), escape_html(item.tag));
    if !item.date_str.is_empty() {
        caption.push_str(&format!(" • 📅 {}", escape_html(item.date_str)));
    }
    if !item.views_str.is_empty() && item.views_str != "N/A" {
        caption.push_str(&format!(" • 👁️ {}", escape_html(item.views_str)));
    }
    // Telegram captions cap at 1024 chars
    if caption.len() > 1000 {
        let bound = caption.floor_char_boundary(997);
        caption.truncate(bound);
        caption.push_str("...");
    }
    caption
}

/// Construct Cloudflare Worker proxy URL for Referer-protected streams.
pub fn build_proxy_url(proxy_base: &str, target_url: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(target_url.as_bytes()).collect();
    let base = proxy_base.trim();
    if base.ends_with('=') || base.contains("?url=") {
        format!("{}{}", base, encoded)
    } else if base.contains('?') {
        format!("{}&url={}", base, encoded)
    } else {
        format!("{}/?url={}", base.trim_end_matches('/'), encoded)
    }
}

/// Escape special HTML characters for Telegram `parse_mode: "HTML"`.
pub fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    if cleaned.is_empty() {
        "video".to_string()
    } else {
        cleaned.chars().take(48).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_html() {
        assert_eq!(escape_html("A & B <test>"), "A &amp; B &lt;test&gt;");
    }

    #[test]
    fn test_build_proxy_url() {
        assert_eq!(
            build_proxy_url("https://my.workers.dev/?url=", "https://cdn.fsiblogmms.com/a.mp4"),
            "https://my.workers.dev/?url=https%3A%2F%2Fcdn.fsiblogmms.com%2Fa.mp4"
        );
        assert_eq!(
            build_proxy_url("https://my.workers.dev", "https://cdn.fsiblogmms.com/a.mp4"),
            "https://my.workers.dev/?url=https%3A%2F%2Fcdn.fsiblogmms.com%2Fa.mp4"
        );
    }
}
