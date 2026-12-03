use std::collections::HashSet;
use std::sync::{Arc, LazyLock, RwLock};
use std::time::Duration;

use anyhow::Result;
use poise::serenity_prelude as serenity;
use tracing::{error, info, warn};

use crate::data::Data;
use crate::db::queries;
use crate::telegram::client::{TelegramClient, TelegramPostItem};
use super::client::{is_northeast_text, strip_title_emojis, IndianClient, INDIAN_SEARCHES};
use super::models::IndianVideo;

/// In-memory LRU / FIFO set of recently posted `channel_id:video_id` / `channel_id:clean_title` keys
static RECENT_POSTED: LazyLock<RwLock<HashSet<String>>> =
    LazyLock::new(|| RwLock::new(HashSet::new()));

/// Tracks Discord channels whose recent message history has already been hydrated after startup
static HYDRATED_CHANNELS: LazyLock<RwLock<HashSet<u64>>> =
    LazyLock::new(|| RwLock::new(HashSet::new()));

/// Separate in-memory deduplication set for Telegram channel posts
static RECENT_TELEGRAM_POSTED: LazyLock<RwLock<HashSet<String>>> =
    LazyLock::new(|| RwLock::new(HashSet::new()));

/// Single tick exposed for `/admin force-refresh` and `/post`.
/// Always checks page 1 first (newest 2026 uploads), stepping through pages 1..=5 only if already posted.
pub async fn run_once(data: &Data, http: &Arc<serenity::Http>, force: bool) -> Result<usize> {
    let client = IndianClient::new()?;
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let start_query_idx = ((now_secs / 600) as usize) % INDIAN_SEARCHES.len();

    for page in 1..=8 {
        for q_offset in 0..INDIAN_SEARCHES.len() {
            let query = INDIAN_SEARCHES[(start_query_idx + q_offset) % INDIAN_SEARCHES.len()];
            let videos = match client.fetch_indian_videos(query, 10, page).await {
                Ok(v) if !v.is_empty() => v,
                _ => continue,
            };
            let posted = post_videos(data, http, &client, &videos, force).await?;
            if posted > 0 {
                return Ok(posted);
            }
        }
    }

    Ok(0)
}

/// Single tick for a specific query and page.
pub async fn run_with_query(
    data: &Data,
    http: &Arc<serenity::Http>,
    query: &str,
    page: u32,
    force: bool,
) -> Result<usize> {
    let client = IndianClient::new()?;
    tick_with_query(data, http, &client, query, page, force).await
}

/// Background task — posts up to 2 videos every 10 minutes.
pub async fn run(data: Data, http: Arc<serenity::Http>) {
    info!("🇮🇳 Indian Viral MMS task started (2 videos every 10 min)");

    let client = match IndianClient::new() {
        Ok(c) => c,
        Err(e) => {
            error!("Failed to create IndianClient: {:#}", e);
            return;
        }
    };

    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Deterministic start offset based on 10-min intervals since epoch to prevent restart resets
    let mut tick_idx: usize = ((now_secs / 600) % 100) as usize;

    loop {
        // Always prioritize newest page (1), advancing to 2..=8 only if page 1 items were already seen
        let mut posted_any = false;
        for page in 1..=8 {
            for offset in 0..4 {
                let query = INDIAN_SEARCHES[(tick_idx + offset) % INDIAN_SEARCHES.len()];
                match tick_with_query(&data, &http, &client, query, page, false).await {
                    Ok(n) if n > 0 => {
                        info!("🇮🇳 Posted {} Indian MMS video(s) for query '{}' (page {})", n, query, page);
                        posted_any = true;
                        break;
                    }
                    Ok(_) => {}
                    Err(e) => error!("Indian MMS task error for query '{}': {:#}", query, e),
                }
            }
            if posted_any {
                break;
            }
        }

        tick_idx = tick_idx.wrapping_add(1);

        if let Err(e) = queries::prune_old_seen_indian(&data.db, 90).await {
            warn!("Could not prune seen_indian: {}", e);
        }
        if let Err(e) = queries::prune_old_seen_telegram(&data.db, 90).await {
            warn!("Could not prune seen_telegram: {}", e);
        }

        tokio::time::sleep(Duration::from_secs(10 * 60)).await;
    }
}

async fn tick(data: &Data, http: &Arc<serenity::Http>, force: bool) -> Result<usize> {
    let client = IndianClient::new()?;
    for &query in INDIAN_SEARCHES.iter().take(4) {
        let videos = match client.fetch_indian_videos(query, 10, 1).await {
            Ok(v) if !v.is_empty() => v,
            _ => continue,
        };
        let posted = post_videos(data, http, &client, &videos, force).await?;
        if posted > 0 {
            return Ok(posted);
        }
    }
    Ok(0)
}

async fn tick_with_query(
    data: &Data,
    http: &Arc<serenity::Http>,
    client: &IndianClient,
    query: &str,
    page: u32,
    force: bool,
) -> Result<usize> {
    let videos = client.fetch_indian_videos(query, 8, page).await?;
    post_videos(data, http, client, &videos, force).await
}

async fn resolve_verified_mp4(client: &IndianClient, video: &IndianVideo) -> Option<String> {
    let mp4_url = if let Some(mp4) = &video.direct_mp4 {
        if mp4.starts_with("http") {
            mp4.clone()
        } else {
            return None;
        }
    } else {
        match client.get_mp4_url(&video.url).await {
            Ok(mp4) if mp4.starts_with("http") && (mp4.contains(".mp4") || mp4.contains(".m3u8")) => mp4,
            _ => {
                warn!("Skipping unverified/non-video Indian entry: {} ({})", video.title, video.url);
                return None;
            }
        }
    };

    match client.check_mp4_quality(&mp4_url).await {
        Ok(true) => Some(mp4_url),
        _ => {
            warn!("Skipping low-quality/small (< 2MB) Indian entry: {} ({})", video.title, mp4_url);
            None
        }
    }
}

fn build_video_metadata(data: &Data, video: &IndianVideo) -> (&'static str, String, String) {
    let views_str = match &video.views {
        serde_json::Value::Number(n) => format_views(n.as_u64().unwrap_or(0)),
        serde_json::Value::String(s) => {
            if s.ends_with('K') || s.ends_with('M') || s.ends_with('B') || s.ends_with('%') {
                s.clone()
            } else if let Ok(n) = s.parse::<u64>() {
                format_views(n)
            } else if !s.is_empty() {
                s.clone()
            } else {
                "N/A".to_string()
            }
        }
        _ => "N/A".to_string(),
    };

    let lower_title = video.title.to_lowercase();
    let tag_name = if video.title.contains("🏔️") || is_northeast_text(&lower_title, &video.url) {
        "🏔️ North-East MMS"
    } else if video.title.contains("🎓")
        || lower_title.contains("college")
        || lower_title.contains("campus")
        || lower_title.contains("hostel")
    {
        "🎓 College MMS"
    } else if video.title.contains("📱")
        || lower_title.contains("baddie")
        || lower_title.contains("snapchat")
        || lower_title.contains("chamet")
        || lower_title.contains("video call")
        || lower_title.contains("disappearing")
        || lower_title.contains("instagram")
    {
        "📱 Gen-Z / Selfie MMS"
    } else {
        "💑 Girlfriend MMS"
    };

    let play_url = format!(
        "{}/play?url={}&source=indian&title={}",
        data.config.public_url,
        crate::web::encode_hex(&video.url),
        url::form_urlencoded::byte_serialize(video.title.as_bytes()).collect::<String>()
    );

    (tag_name, views_str, play_url)
}

async fn post_to_telegram(
    data: &Data,
    client: &IndianClient,
    videos: &[IndianVideo],
    force: bool,
) -> usize {
    let Some(tg_client) = TelegramClient::from_config(&data.config) else {
        return 0;
    };

    let mut posted_tg = 0usize;
    for video in videos {
        if posted_tg >= 2 {
            break;
        }

        let item_id = video.id.trim().to_lowercase();
        let clean_title = strip_title_emojis(&video.title).to_lowercase();

        if !force {
            if let Ok(recent) = RECENT_TELEGRAM_POSTED.read() {
                if recent.contains(&item_id) || recent.contains(&clean_title) {
                    continue;
                }
            }
            match queries::is_telegram_seen(&data.db, &video.id).await {
                Ok(true) => continue,
                Err(e) => {
                    error!("DB error checking seen_telegram: {}", e);
                    continue;
                }
                _ => {}
            }
        }

        let Some(resolved_mp4) = resolve_verified_mp4(client, video).await else {
            continue;
        };

        let (tag_name, views_str, play_url) = build_video_metadata(data, video);

        // Only pre-download <= 8MB bytes when no Cloudflare Worker proxy / Render stream is set
        let preloaded = if data.config.telegram_media_proxy_url.is_empty()
            && !data.config.telegram_use_render_stream
            && !resolved_mp4.contains(".m3u8")
        {
            client
                .download_bytes_under_limit(&resolved_mp4, 8 * 1024 * 1024)
                .await
                .ok()
                .flatten()
        } else {
            None
        };

        let tg_item = TelegramPostItem {
            id: &video.id,
            title: &video.title,
            tag: tag_name,
            date_str: &video.date_str,
            views_str: &views_str,
            thumb_url: &video.default_thumb,
            mp4_url: &resolved_mp4,
            play_url: &play_url,
            preloaded_bytes: preloaded.as_deref(),
        };

        match tg_client.post_item(&tg_item).await {
            Ok(()) => {
                if let Ok(mut recent) = RECENT_TELEGRAM_POSTED.write() {
                    recent.insert(item_id);
                    recent.insert(clean_title);
                    if recent.len() > 1000 {
                        recent.clear();
                    }
                }
                if let Err(e) = queries::mark_telegram_seen(&data.db, &video.id).await {
                    error!("DB error marking seen_telegram: {}", e);
                }
                posted_tg += 1;
            }
            Err(e) => {
                error!("Failed to post video {} to Telegram: {:#}", video.id, e);
            }
        }
    }

    posted_tg
}

/// Hydrate `RECENT_POSTED` and `seen_indian` from the last 50 messages in a Discord channel.
/// Protects against duplicate re-posts when Render restarts and wipes ephemeral SQLite.
async fn hydrate_channel_seen_history(
    data: &Data,
    http: &Arc<serenity::Http>,
    channel: serenity::ChannelId,
    guild_id: &str,
) {
    let ch_id = channel.get();
    if let Ok(done) = HYDRATED_CHANNELS.read() {
        if done.contains(&ch_id) {
            return;
        }
    }

    if let Ok(messages) = channel.messages(http, serenity::GetMessages::new().limit(50)).await {
        let mut hydrated_count = 0usize;
        for msg in messages {
            if !msg.author.bot {
                continue;
            }
            for embed in msg.embeds {
                if let Some(title) = embed.title {
                    let clean = strip_title_emojis(&title).to_lowercase();
                    if !clean.is_empty() {
                        if let Ok(mut recent) = RECENT_POSTED.write() {
                            recent.insert(format!("{}:{}", ch_id, clean));
                        }
                        hydrated_count += 1;
                    }
                }
                if let Some(embed_url) = embed.url {
                    if let Some(hex_part) = embed_url
                        .split("url=")
                        .nth(1)
                        .and_then(|s| s.split('&').next())
                    {
                        if let Ok(orig_url) = crate::web::decode_hex(hex_part) {
                            if let Some(slug) = crate::web::extract_fsiblog_id(&orig_url) {
                                let fsi_id = format!("fsi_{}", slug);
                                if let Ok(mut recent) = RECENT_POSTED.write() {
                                    recent.insert(format!("{}:{}", ch_id, fsi_id.to_lowercase()));
                                }
                                let _ = queries::mark_indian_seen(&data.db, guild_id, &fsi_id).await;
                            }
                        }
                    }
                }
            }
        }
        if hydrated_count > 0 {
            info!(
                "🇮🇳 Hydrated {} recent Indian video entries from Discord history for channel {}",
                hydrated_count, ch_id
            );
        }
    }

    if let Ok(mut done) = HYDRATED_CHANNELS.write() {
        done.insert(ch_id);
    }
}

async fn post_videos(
    data: &Data,
    http: &Arc<serenity::Http>,
    client: &IndianClient,
    videos: &[IndianVideo],
    force: bool,
) -> Result<usize> {
    // Post once per video to Telegram (independent of Discord guild count)
    let tg_total = post_to_telegram(data, client, videos, force).await;

    let configs = queries::get_all_guild_configs(&data.db).await?;

    // Deduplicate target channels so a channel is NEVER posted to twice in the same tick across guilds
    let mut seen_channels = HashSet::new();
    let relevant: Vec<_> = configs
        .into_iter()
        .filter(|c| {
            if let Some(ch) = &c.indian_channel_id {
                seen_channels.insert(ch.clone())
            } else {
                false
            }
        })
        .collect();

    if relevant.is_empty() {
        return Ok(tg_total);
    }

    let mut total = tg_total;

    for cfg in relevant {
        let channel_id_str = cfg.indian_channel_id.as_ref().unwrap();
        let channel_id_u64: u64 = match channel_id_str.parse() {
            Ok(id) => id,
            Err(_) => {
                warn!("Invalid indian_channel_id for guild {}", cfg.guild_id);
                continue;
            }
        };
        let channel = serenity::ChannelId::new(channel_id_u64);

        if !force {
            hydrate_channel_seen_history(data, http, channel, &cfg.guild_id).await;
        }

        let mut posted_this_tick = 0usize;

        // Keep newest-first order (sorted by date_key descending in fetch_indian_videos)
        for video in videos {
            // Limit to 2 per tick per guild to conserve bandwidth
            if posted_this_tick >= 2 {
                break;
            }

            let item_id = video.id.trim().to_lowercase();
            let clean_title = strip_title_emojis(&video.title).to_lowercase();
            let ch_id_key = format!("{}:{}", channel_id_u64, item_id);
            let ch_title_key = format!("{}:{}", channel_id_u64, clean_title);

            if !force {
                // 1. Fast In-Memory Deduplication: check if already posted recently in this channel
                if let Ok(recent) = RECENT_POSTED.read() {
                    if recent.contains(&ch_id_key) || recent.contains(&ch_title_key) {
                        continue;
                    }
                }

                // 2. Database Deduplication: check seen_indian table
                match queries::is_indian_seen(&data.db, &cfg.guild_id, &video.id).await {
                    Ok(true) => continue,
                    Err(e) => {
                        error!("DB error checking seen_indian: {}", e);
                        continue;
                    }
                    _ => {}
                }
            }

            // Anti-clickbait verification: ensure a real playable MP4 URL exists BEFORE posting
            let Some(resolved_mp4) = resolve_verified_mp4(client, video).await else {
                continue;
            };

            let (tag_name, views_str, play_url) = build_video_metadata(data, video);

            let date_part = if !video.date_str.is_empty() {
                format!("📅 {} • ", video.date_str)
            } else {
                String::new()
            };

            let footer = format!(
                "{} • {}👁️ {}",
                tag_name, date_part, views_str
            );

            let mut embed = serenity::CreateEmbed::new()
                .title(&video.title)
                .url(&play_url)
                .description(format!("🌐 **[▶️ Watch in Web Stream Player]({})**", play_url))
                .color(0xFF9933) // Saffron / Indian Orange
                .footer(serenity::CreateEmbedFooter::new(footer));

            if !video.default_thumb.is_empty() {
                embed = embed.image(&video.default_thumb);
            }

            // Attempt to download MP4 ONLY if Content-Length <= 8MB (saves Render bandwidth!)
            let maybe_bytes = if !resolved_mp4.contains(".m3u8") {
                client
                    .download_bytes_under_limit(&resolved_mp4, 8 * 1024 * 1024)
                    .await
                    .ok()
                    .flatten()
            } else {
                None
            };

            let send_result = if let Some(bytes) = maybe_bytes {
                let filename = format!("{}.mp4", video.id);
                let attachment = serenity::CreateAttachment::bytes(bytes, filename);
                let msg = serenity::CreateMessage::new()
                    .embed(embed.clone())
                    .add_file(attachment);
                channel.send_message(http, msg).await
            } else {
                let msg = serenity::CreateMessage::new()
                    .embed(embed.clone());
                channel.send_message(http, msg).await
            };

            // If attachment upload failed, ONLY fallback to embed if error is explicitly 413 Payload Too Large.
            // On timeouts or network disconnects, do NOT send a second message as Discord may have already posted the attachment!
            let final_result = match send_result {
                Ok(m) => Ok(m),
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("413") || err_str.contains("Payload Too Large") || err_str.contains("Entity Too Large") {
                        warn!("Attachment upload exceeded size limit for video {}, falling back to embed: {:#}", video.id, e);
                        let msg = serenity::CreateMessage::new()
                            .embed(embed);
                        channel.send_message(http, msg).await
                    } else {
                        Err(e)
                    }
                }
            };

            match final_result {
                Ok(_) => {
                    info!("🇮🇳 Posted Indian MMS video {} to guild {}", video.id, cfg.guild_id);
                    // Record in in-memory set immediately to prevent duplicate sends across ticks and threads
                    if let Ok(mut recent) = RECENT_POSTED.write() {
                        if recent.len() > 2000 {
                            recent.clear();
                        }
                        recent.insert(ch_id_key);
                        recent.insert(ch_title_key);
                    }
                    // Mark as seen in SQLite database
                    if let Err(e) = queries::mark_indian_seen(&data.db, &cfg.guild_id, &video.id).await {
                        error!("DB error marking indian seen: {}", e);
                    }
                    total += 1;
                    posted_this_tick += 1;
                }
                Err(e) => {
                    error!("Failed to post Indian MMS video to channel {}: {}", channel_id_str, e);
                }
            }
        }
    }

    Ok(total)
}

fn format_views(v: u64) -> String {
    if v >= 1_000_000 {
        format!("{:.1}M", v as f64 / 1_000_000.0)
    } else if v >= 1_000 {
        format!("{:.1}K", v as f64 / 1_000.0)
    } else {
        v.to_string()
    }
}
