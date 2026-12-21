use anyhow::{Context as _, Result};
use std::env;

/// Top-level application configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// Discord bot token.
    pub discord_token: String,
    /// Discord application / client ID.
    pub discord_client_id: u64,
    /// SQLite connection string.
    pub database_url: String,
    /// Reddit API User-Agent header value.
    pub reddit_user_agent: String,
    /// Tracing log level filter (e.g. "info", "debug").
    pub log_level: String,
    /// Public base URL of the bot server for rendering web-stream links.
    pub public_url: String,
    /// Google Gemini API key — used for DMC: Peak of Combat screenshot analysis.
    /// Optional: feature is silently disabled when absent.
    pub gemini_api_key: String,
    /// Optional Telegram Bot Token (from @BotFather) for auto-posting videos to a Telegram channel.
    pub telegram_bot_token: String,
    /// Optional Telegram Channel ID or @username (e.g. `@mychannel` or `-1001234567890`).
    pub telegram_channel_id: String,
    /// Optional Cloudflare Worker media proxy URL (e.g. `https://proxy.workers.dev/?url=`)
    /// so Telegram can download Referer-protected MP4s directly with 0 MB Render bandwidth.
    pub telegram_media_proxy_url: String,
    /// Allow routing Telegram video fetches through Render's `/stream/video.mp4` when no Cloudflare Worker
    /// proxy is configured (`false` by default to protect Render's 5 GB monthly bandwidth limit).
    pub telegram_use_render_stream: bool,
    /// Allow downloading & uploading raw MP4 attachments directly to Discord (`false` by default
    /// to protect Render's 5 GB monthly bandwidth limit).
    pub discord_upload_mp4_attachments: bool,
    /// Optional Discord channel ID used as a free persistent seen-history store for Telegram
    /// across ephemeral Render deploys (`TELEGRAM_STATE_CHANNEL_ID` / `STATE_CHANNEL_ID`).
    pub telegram_state_channel_id: String,
}

impl AppConfig {
    /// Returns true when both `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHANNEL_ID` are configured.
    pub fn telegram_enabled(&self) -> bool {
        !self.telegram_bot_token.is_empty() && !self.telegram_channel_id.is_empty()
    }

    /// Load config from environment, returning a descriptive error for any
    /// missing required variable.
    pub fn from_env() -> Result<Self> {
        let clean_env = |key: &str| -> String {
            env::var(key)
                .unwrap_or_default()
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string()
        };
        let first_env = |keys: &[&str]| -> String {
            keys.iter()
                .map(|k| clean_env(k))
                .find(|v| !v.is_empty())
                .unwrap_or_default()
        };
        let raw_tg_channel = first_env(&["TELEGRAM_CHANNEL_ID", "TELEGRAM_CHAT_ID", "TG_CHANNEL_ID"]);
        let telegram_channel_id = normalize_telegram_channel_id(&raw_tg_channel);

        Ok(Self {
            discord_token: env::var("DISCORD_TOKEN")
                .context("Missing required env var DISCORD_TOKEN")?
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string(),
            discord_client_id: env::var("DISCORD_CLIENT_ID")
                .context("Missing required env var DISCORD_CLIENT_ID")?
                .parse::<u64>()
                .context("DISCORD_CLIENT_ID must be a valid u64")?,
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "sqlite://data/bot.db".to_string()),
            reddit_user_agent: env::var("REDDIT_USER_AGENT")
                .unwrap_or_else(|_| "discord-meme-bot/1.0".to_string()),
            log_level: env::var("LOG_LEVEL").unwrap_or_else(|_| "info".to_string()),
            public_url: {
                let render_url = env::var("RENDER_EXTERNAL_URL")
                    .or_else(|_| env::var("RENDER_EXTERNAL_HOSTNAME").map(|h| format!("https://{}", h)));
                let pub_url = env::var("PUBLIC_URL").ok();

                match (render_url, pub_url) {
                    // On Render, RENDER_EXTERNAL_URL is always accurate to the currently running service.
                    // Only use PUBLIC_URL if it's a custom domain (i.e. does not end in onrender.com)
                    (Ok(_r_url), Some(p_url)) if !p_url.contains("onrender.com") && p_url.starts_with("http") => p_url,
                    (Ok(r_url), _) => r_url,
                    // If not on Render, use PUBLIC_URL as long as it's not the old suspended domain
                    (Err(_), Some(p_url)) if !p_url.contains("oz1r") && p_url.starts_with("http") => p_url,
                    _ => env::var("RAILWAY_STATIC_URL")
                        .map(|u| format!("https://{}", u))
                        .unwrap_or_else(|_| "https://dc-bot-3-l631.onrender.com".to_string()),
                }
            }
            .trim_end_matches('/')
            .to_string(),
            gemini_api_key: clean_env("GEMINI_API_KEY"),
            telegram_bot_token: first_env(&["TELEGRAM_BOT_TOKEN", "TG_BOT_TOKEN", "TELEGRAM_TOKEN"]),
            telegram_channel_id,
            telegram_media_proxy_url: clean_env("TELEGRAM_MEDIA_PROXY_URL"),
            telegram_use_render_stream: env::var("TELEGRAM_USE_RENDER_STREAM")
                .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
                .unwrap_or(false),
            discord_upload_mp4_attachments: env::var("DISCORD_UPLOAD_MP4_ATTACHMENTS")
                .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
                .unwrap_or(false),
            telegram_state_channel_id: first_env(&["TELEGRAM_STATE_CHANNEL_ID", "STATE_CHANNEL_ID"]),
        })
    }
}

/// Normalize Telegram channel identifiers so links like `https://t.me/c/5613838445`,
/// bare positive numeric IDs (`5613838445`), or `https://t.me/channelname` work cleanly.
pub fn normalize_telegram_channel_id(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    if let Some(after_c) = s.split("t.me/c/").nth(1) {
        let digits: String = after_c.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return format!("-100{}", digits);
        }
    }
    if let Some(after_tme) = s.split("t.me/").nth(1) {
        let handle = after_tme.split('/').next().unwrap_or("").trim().trim_start_matches('@');
        if !handle.is_empty() && !handle.starts_with('+') {
            return format!("@{}", handle);
        }
    }
    if s.chars().all(|c| c.is_ascii_digit()) && s.len() >= 8 {
        return format!("-100{}", s);
    }
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_telegram_channel_id() {
        assert_eq!(normalize_telegram_channel_id("-1005613838445"), "-1005613838445");
        assert_eq!(normalize_telegram_channel_id("https://t.me/c/5613838445"), "-1005613838445");
        assert_eq!(normalize_telegram_channel_id("https://t.me/c/5613838445/42"), "-1005613838445");
        assert_eq!(normalize_telegram_channel_id("5613838445"), "-1005613838445");
        assert_eq!(normalize_telegram_channel_id("@mychannel"), "@mychannel");
        assert_eq!(normalize_telegram_channel_id("https://t.me/mychannel"), "@mychannel");
    }
}
