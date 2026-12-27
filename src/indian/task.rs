use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, RwLock};
use std::time::Duration;

use anyhow::Result;
use poise::serenity_prelude as serenity;
use tracing::{error, info, warn};

use crate::data::Data;
use crate::db::queries;
use crate::telegram::client::{TelegramClient, TelegramPostItem};
use super::client::{is_northeast_text, normalize_title_key, strip_title_emojis, IndianClient, INDIAN_SEARCHES};
use super::models::IndianVideo;

/// In-memory LRU / FIFO set of recently posted `channel_id:video_id` / `channel_id:clean_title` keys
static RECENT_POSTED: LazyLock<RwLock<HashSet<String>>> =
    LazyLock::new(|| RwLock::new(HashSet::new()));

/// Tracks Discord channels whose recent message history has already been hydrated after startup
static HYDRATED_CHANNELS: LazyLock<RwLock<HashSet<u64>>> =
    LazyLock::new(|| RwLock::new(HashSet::new()));

/// Ensures startup auto-discovery & state-channel hydration run at least once per process
static STARTUP_HYDRATED: AtomicBool = AtomicBool::new(false);
static DISCOVERED_STATE_CH: LazyLock<RwLock<Option<u64>>> = LazyLock::new(|| RwLock::new(None));
/// Tracks the deepest page reached so ticks don't waste time re-scanning dozens of already-posted pages
static RESUME_PAGE: AtomicUsize = AtomicUsize::new(2);
static LAST_PAGE_RESET_BUCKET: AtomicU64 = AtomicU64::new(0);

/// Separate in-memory deduplication set for Telegram channel posts
static RECENT_TELEGRAM_POSTED: LazyLock<RwLock<HashSet<String>>> =
    LazyLock::new(|| RwLock::new(HashSet::new()));

/// Cache of unplayable/missing-MP4 video IDs so ticks don't re-fetch broken pages repeatedly
static UNPLAYABLE_VIDEO_CACHE: LazyLock<RwLock<HashSet<String>>> =
    LazyLock::new(|| RwLock::new(HashSet::new()));

/// Rolling 24h guard for server-relayed Telegram uploads (protects Render's 5 GB/month limit when no Cloudflare Worker is set)
static DAILY_RELAY_DAY: AtomicU64 = AtomicU64::new(0);
static DAILY_RELAY_BYTES: AtomicU64 = AtomicU64::new(0);
const MAX_DAILY_RELAY_BYTES: u64 = 120 * 1024 * 1024;
const MAX_RELAY_CLIP_BYTES: usize = 16 * 1024 * 1024;

fn relay_budget_available() -> bool {
    let today = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400;
    let prev_day = DAILY_RELAY_DAY.load(Ordering::Relaxed);
    if prev_day != today {
        DAILY_RELAY_DAY.store(today, Ordering::Relaxed);
        DAILY_RELAY_BYTES.store(0, Ordering::Relaxed);
    }
    DAILY_RELAY_BYTES.load(Ordering::Relaxed) < MAX_DAILY_RELAY_BYTES
}

fn record_relay_bytes(len: usize) {
    DAILY_RELAY_BYTES.fetch_add(len as u64, Ordering::Relaxed);
}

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
        if !STARTUP_HYDRATED.swap(true, Ordering::SeqCst) {
            hydrate_startup_state(&data, &http).await;
        }

        let has_discord_target = queries::get_all_guild_configs(&data.db)
            .await
            .map(|c| c.iter().any(|g| g.indian_channel_id.is_some()))
            .unwrap_or(false);

        if !has_discord_target && !data.config.telegram_enabled() {
            info!("🇮🇳 Skipping Indian tick: no Discord indian_channel_id configured and Telegram disabled (missing TELEGRAM_BOT_TOKEN / TELEGRAM_CHANNEL_ID)");
            tokio::time::sleep(Duration::from_secs(10 * 60)).await;
            continue;
        }

        // Periodically reset deep cursor every 6 hours to catch newly seen slots across pages 2..=120
        let now_bucket = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            / (6 * 3600);
        if LAST_PAGE_RESET_BUCKET.swap(now_bucket, Ordering::Relaxed) != now_bucket {
            RESUME_PAGE.store(2, Ordering::Relaxed);
        }

        // 1. Always check page 1 first across fresh top categories for newest uploads
        let mut posted_any = false;
        for offset in 0..10 {
            let query = INDIAN_SEARCHES[(tick_idx + offset) % INDIAN_SEARCHES.len()];
            match tick_with_query(&data, &http, &client, query, 1, false).await {
                Ok(n) if n > 0 => {
                    info!("🇮🇳 Posted {} Indian MMS video(s) for query '{}' (page 1)", n, query);
                    posted_any = true;
                    break;
                }
                Ok(_) => {}
                Err(e) => error!("Indian MMS task error for query '{}': {:#}", query, e),
            }
        }

        // 2. If page 1 is already seen, jump directly to deep cursor RESUME_PAGE..=120 (wrapping 2..start)
        if !posted_any {
            let start_p = (RESUME_PAGE.load(Ordering::Relaxed) as u32).clamp(2, 120);
            let page_order = (start_p..=120).chain(2..start_p);
            for page in page_order {
                for offset in 0..8 {
                    let query = INDIAN_SEARCHES[(tick_idx + offset) % INDIAN_SEARCHES.len()];
                    match tick_with_query(&data, &http, &client, query, page, false).await {
                        Ok(n) if n > 0 => {
                            info!("🇮🇳 Posted {} Indian MMS video(s) for query '{}' (page {})", n, query, page);
                            RESUME_PAGE.store(page as usize, Ordering::Relaxed);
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
        }

        if !posted_any {
            warn!("🇮🇳 Indian tick finished with 0 unseen playable videos across pages 1..=120 (tick {})", tick_idx);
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
    let cache_key = video.id.trim().to_lowercase();
    if let Ok(bad) = UNPLAYABLE_VIDEO_CACHE.read() {
        if bad.contains(&cache_key) {
            return None;
        }
    }

    let mark_unplayable = |key: &str| {
        if let Ok(mut bad) = UNPLAYABLE_VIDEO_CACHE.write() {
            if bad.len() > 2000 {
                bad.clear();
            }
            bad.insert(key.to_string());
        }
    };

    let mp4_url = if let Some(mp4) = &video.direct_mp4 {
        if mp4.starts_with("http") {
            mp4.clone()
        } else {
            mark_unplayable(&cache_key);
            return None;
        }
    } else {
        match client.get_mp4_url(&video.url).await {
            Ok(mp4) if mp4.starts_with("http") && (mp4.contains(".mp4") || mp4.contains(".m3u8")) => mp4,
            _ => {
                warn!("Skipping unverified/non-video Indian entry: {} ({})", video.title, video.url);
                mark_unplayable(&cache_key);
                return None;
            }
        }
    };

    match client.check_mp4_quality(&mp4_url).await {
        Ok(true) => Some(mp4_url),
        _ => {
            warn!("Skipping unplayable/dead Indian entry (< 100KB or 404): {} ({})", video.title, mp4_url);
            mark_unplayable(&cache_key);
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

fn normalize_mp4_keys(mp4_url: &str) -> (String, String) {
    let norm_url = mp4_url
        .split('?')
        .next()
        .unwrap_or(mp4_url)
        .trim()
        .to_lowercase();
    let filename = norm_url
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    (norm_url, filename)
}

async fn is_telegram_already_seen(
    db: &sqlx::SqlitePool,
    item_id: &str,
    norm_title: &str,
    clean_title: &str,
) -> Option<bool> {
    if let Ok(recent) = RECENT_TELEGRAM_POSTED.read() {
        if recent.contains(item_id)
            || (!norm_title.is_empty() && recent.contains(&format!("t:{}", norm_title)))
            || (!clean_title.is_empty() && recent.contains(clean_title))
        {
            return Some(true);
        }
    }
    match queries::is_telegram_seen(db, item_id).await {
        Ok(true) => return Some(true),
        Err(e) => {
            error!("DB error checking seen_telegram: {}", e);
            return None;
        }
        _ => {}
    }
    if !norm_title.is_empty() {
        match queries::is_telegram_seen(db, &format!("title:{}", norm_title)).await {
            Ok(true) => return Some(true),
            Err(e) => {
                error!("DB error checking seen_telegram title: {}", e);
                return None;
            }
            _ => {}
        }
    }
    Some(false)
}

async fn is_discord_already_seen(
    db: &sqlx::SqlitePool,
    guild_id: &str,
    ch_id: u64,
    item_id: &str,
    norm_title: &str,
    clean_title: &str,
) -> Option<bool> {
    let ch_id_key = format!("{}:{}", ch_id, item_id);
    let ch_title_key = format!("{}:{}", ch_id, clean_title);
    let ch_norm_key = format!("{}:t:{}", ch_id, norm_title);

    if let Ok(recent) = RECENT_POSTED.read() {
        if recent.contains(&ch_id_key)
            || (!clean_title.is_empty() && recent.contains(&ch_title_key))
            || (!norm_title.is_empty() && recent.contains(&ch_norm_key))
        {
            return Some(true);
        }
    }

    match queries::is_indian_seen(db, guild_id, item_id).await {
        Ok(true) => return Some(true),
        Err(e) => {
            error!("DB error checking seen_indian: {}", e);
            return None;
        }
        _ => {}
    }
    if !norm_title.is_empty() {
        match queries::is_indian_seen(db, guild_id, &format!("title:{}", norm_title)).await {
            Ok(true) => return Some(true),
            Err(e) => {
                error!("DB error checking seen_indian title: {}", e);
                return None;
            }
            _ => {}
        }
    }
    Some(false)
}

async fn post_to_telegram(
    data: &Data,
    http: &Arc<serenity::Http>,
    client: &IndianClient,
    videos: &[IndianVideo],
    force: bool,
) -> usize {
    let Some(tg_client) = TelegramClient::from_config(&data.config) else {
        return 0;
    };

    let mut posted_tg = 0usize;
    let mut newly_posted_keys: Vec<String> = Vec::new();
    for video in videos {
        if posted_tg >= 2 {
            break;
        }

        let item_id = video.id.trim().to_lowercase();
        let clean_title = strip_title_emojis(&video.title).to_lowercase();
        let norm_title = normalize_title_key(&video.title);

        if !force {
            match is_telegram_already_seen(&data.db, &item_id, &norm_title, &clean_title).await {
                Some(true) | None => continue,
                Some(false) => {}
            }
        }

        let Some(resolved_mp4) = resolve_verified_mp4(client, video).await else {
            continue;
        };

        let (mp4_norm, mp4_file) = normalize_mp4_keys(&resolved_mp4);
        if !force {
            let mut mp4_seen = false;
            if let Ok(recent) = RECENT_TELEGRAM_POSTED.read() {
                if (!mp4_norm.is_empty() && recent.contains(&format!("m:{}", mp4_norm)))
                    || (!mp4_file.is_empty() && recent.contains(&format!("f:{}", mp4_file)))
                {
                    mp4_seen = true;
                }
            }
            if !mp4_seen && !mp4_file.is_empty() {
                if let Ok(true) = queries::is_telegram_seen(&data.db, &format!("mp4:{}", mp4_file)).await {
                    mp4_seen = true;
                }
            }
            if mp4_seen {
                // Record ID/title too so we skip before resolving next time
                if let Ok(mut recent) = RECENT_TELEGRAM_POSTED.write() {
                    recent.insert(item_id.clone());
                    if !norm_title.is_empty() {
                        recent.insert(format!("t:{}", norm_title));
                    }
                }
                let _ = queries::mark_telegram_seen(&data.db, &video.id).await;
                continue;
            }
        }

        let (tag_name, views_str, play_url) = build_video_metadata(data, video);

        // Prefer zero-Render-bandwidth URL delivery when using proxy, Render stream, or open-CDN sites (kamababa29/kamababa.cam).
        // Server-relayed uploads are capped at 10 MB/clip and 120 MB/day so Render's 5 GB/month limit is never drained.
        let can_try_url_first = !resolved_mp4.contains("fsiblog")
            || !data.config.telegram_media_proxy_url.is_empty()
            || data.config.telegram_use_render_stream;

        let mut preloaded = if !can_try_url_first
            && !resolved_mp4.contains(".m3u8")
            && relay_budget_available()
        {
            match client
                .download_bytes_under_limit(&resolved_mp4, MAX_RELAY_CLIP_BYTES)
                .await
            {
                Ok(Some(bytes)) => {
                    record_relay_bytes(bytes.len());
                    Some(bytes)
                }
                _ => None,
            }
        } else {
            None
        };

        let mut send_res = {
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
            tg_client.post_item(&tg_item).await
        };

        // If URL delivery failed (e.g., CDN rejected TelegramBot UA), fallback to <= 10 MB relay only within daily budget
        if send_res.is_err()
            && preloaded.is_none()
            && !resolved_mp4.contains(".m3u8")
            && relay_budget_available()
        {
            if let Ok(Some(bytes)) = client
                .download_bytes_under_limit(&resolved_mp4, MAX_RELAY_CLIP_BYTES)
                .await
            {
                record_relay_bytes(bytes.len());
                preloaded = Some(bytes);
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
                send_res = tg_client.post_item(&tg_item).await;
            }
        }

        match send_res {
            Ok(()) => {
                if let Ok(mut recent) = RECENT_TELEGRAM_POSTED.write() {
                    if recent.len() > 10_000 {
                        recent.clear();
                    }
                    recent.insert(item_id);
                    if !clean_title.is_empty() {
                        recent.insert(clean_title);
                    }
                    if !norm_title.is_empty() {
                        recent.insert(format!("t:{}", norm_title));
                    }
                    if !mp4_norm.is_empty() {
                        recent.insert(format!("m:{}", mp4_norm));
                    }
                    if !mp4_file.is_empty() {
                        recent.insert(format!("f:{}", mp4_file));
                    }
                }
                if let Err(e) = queries::mark_telegram_seen(&data.db, &video.id).await {
                    error!("DB error marking seen_telegram: {}", e);
                }
                newly_posted_keys.push(video.id.trim().to_lowercase());
                if !norm_title.is_empty() {
                    let tkey = format!("title:{}", norm_title);
                    let _ = queries::mark_telegram_seen(&data.db, &tkey).await;
                    newly_posted_keys.push(tkey);
                }
                if !mp4_file.is_empty() {
                    let mkey = format!("mp4:{}", mp4_file);
                    let _ = queries::mark_telegram_seen(&data.db, &mkey).await;
                    newly_posted_keys.push(mkey);
                }
                posted_tg += 1;
            }
            Err(e) => {
                let err_msg = format!("{:#}", e);
                error!("Failed to post playable video {} to Telegram: {}", video.id, err_msg);
                if err_msg.contains("photo-only fallback disabled") {
                    if let Ok(mut recent) = RECENT_TELEGRAM_POSTED.write() {
                        recent.insert(item_id);
                    }
                }
            }
        }
    }

    if !newly_posted_keys.is_empty() {
        persist_telegram_state_keys(http, &newly_posted_keys).await;
    }

    posted_tg
}

async fn record_hydrated_id(
    data: &Data,
    guild_id: &str,
    ch_id: u64,
    vid_id: &str,
) {
    let lower = vid_id.trim().to_lowercase();
    if lower.is_empty() {
        return;
    }
    if let Ok(mut recent) = RECENT_POSTED.write() {
        recent.insert(format!("{}:{}", ch_id, lower));
    }
    if let Ok(mut tg_recent) = RECENT_TELEGRAM_POSTED.write() {
        tg_recent.insert(lower.clone());
    }
    let _ = queries::mark_indian_seen(&data.db, guild_id, vid_id).await;
    let _ = queries::mark_telegram_seen(&data.db, vid_id).await;
}

/// Hydrate Discord (`RECENT_POSTED`, `seen_indian`) and Telegram (`RECENT_TELEGRAM_POSTED`, `seen_telegram`)
/// from up to 500 recent messages in a Discord Indian channel.
/// Protects both Discord and Telegram against duplicate re-posts when Render restarts and wipes ephemeral SQLite.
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

    let mut hydrated_count = 0usize;
    let mut before_id: Option<serenity::MessageId> = None;

    for _batch in 0..10 {
        let mut req = serenity::GetMessages::new().limit(100);
        if let Some(id) = before_id {
            req = req.before(id);
        }
        let Ok(messages) = channel.messages(http, req).await else {
            break;
        };
        if messages.is_empty() {
            break;
        }
        before_id = messages.last().map(|m| m.id);
        let fetched_len = messages.len();

        for msg in messages {
            if !msg.author.bot {
                continue;
            }
            for att in &msg.attachments {
                let lower_name = att.filename.to_lowercase();
                if lower_name.ends_with(".mp4") {
                    let stem = lower_name.trim_end_matches(".mp4").trim();
                    if !stem.is_empty() {
                        record_hydrated_id(data, guild_id, ch_id, stem).await;
                    }
                }
            }
            for embed in msg.embeds {
                if let Some(title) = embed.title {
                    let clean = strip_title_emojis(&title).to_lowercase();
                    let norm = normalize_title_key(&title);
                    if !clean.is_empty() || !norm.is_empty() {
                        if let Ok(mut recent) = RECENT_POSTED.write() {
                            if !clean.is_empty() {
                                recent.insert(format!("{}:{}", ch_id, clean));
                            }
                            if !norm.is_empty() {
                                recent.insert(format!("{}:t:{}", ch_id, norm));
                            }
                        }
                        if let Ok(mut tg_recent) = RECENT_TELEGRAM_POSTED.write() {
                            if !clean.is_empty() {
                                tg_recent.insert(clean);
                            }
                            if !norm.is_empty() {
                                tg_recent.insert(format!("t:{}", norm));
                            }
                        }
                        if !norm.is_empty() {
                            let tkey = format!("title:{}", norm);
                            let _ = queries::mark_indian_seen(&data.db, guild_id, &tkey).await;
                            let _ = queries::mark_telegram_seen(&data.db, &tkey).await;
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
                            let url_slug = orig_url
                                .trim_end_matches('/')
                                .rsplit('/')
                                .next()
                                .filter(|s| !s.is_empty())
                                .map(|s| s.to_string());

                            if orig_url.contains("kamababa29.com") {
                                if let Some(slug) = url_slug {
                                    let kb_id = format!("kb29_{}", slug);
                                    record_hydrated_id(data, guild_id, ch_id, &kb_id).await;
                                }
                            } else if orig_url.contains("kamababa.cam") {
                                if let Some(slug) = url_slug {
                                    let kb_id = format!("kb_{}", slug);
                                    record_hydrated_id(data, guild_id, ch_id, &kb_id).await;
                                }
                            } else {
                                let fsi_slug = if orig_url.contains("fsiblog") {
                                    url_slug
                                } else {
                                    crate::web::extract_fsiblog_id(&orig_url)
                                };
                                if let Some(slug) = fsi_slug {
                                    let fsi_id = if slug.starts_with("fsi_") {
                                        slug
                                    } else {
                                        format!("fsi_{}", slug)
                                    };
                                    record_hydrated_id(data, guild_id, ch_id, &fsi_id).await;
                                } else if let Some(dp_id) = crate::web::extract_desiporn_id(&orig_url) {
                                    let full = format!("dp_{}", dp_id);
                                    record_hydrated_id(data, guild_id, ch_id, &full).await;
                                }
                            }
                        }
                    }
                }
            }
        }

        if fetched_len < 100 {
            break;
        }
    }

    if hydrated_count > 0 {
        info!(
            "🇮🇳 Hydrated {} recent Indian video entries (Discord + Telegram) from channel {}",
            hydrated_count, ch_id
        );
    }

    if let Ok(mut done) = HYDRATED_CHANNELS.write() {
        done.insert(ch_id);
    }
}

/// On startup, auto-discover any Indian Discord channels (even if ephemeral SQLite reset wiped guild_config)
/// and load any persistent Telegram seen-state messages (`TELEGRAM_STATE_CHANNEL_ID` or `#telegram-state`).
async fn hydrate_startup_state(data: &Data, http: &Arc<serenity::Http>) {
    // 1. Discover Discord state channel (`TELEGRAM_STATE_CHANNEL_ID`, channel URL, or `#telegram-state` / `#bot-state`)
    let raw_state_env = data.config.telegram_state_channel_id.trim();
    let mut state_ch_id: Option<u64> = raw_state_env
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .and_then(|s| s.trim().parse::<u64>().ok());
    if !raw_state_env.is_empty() && state_ch_id.is_none() {
        warn!("⚠️ Invalid TELEGRAM_STATE_CHANNEL_ID format: '{}'", raw_state_env);
    }

    let db_configs = queries::get_all_guild_configs(&data.db).await.unwrap_or_default();
    let has_configured_indian = db_configs.iter().any(|c| c.indian_channel_id.is_some());

    if let Ok(guilds) = http.get_guilds(None, None).await {
        for g in guilds {
            let Ok(channels) = g.id.channels(http).await else {
                continue;
            };
            let guild_str = g.id.get().to_string();
            for (ch_id, ch) in channels {
                let name = ch.name.to_lowercase();
                if state_ch_id.is_none() && (name == "telegram-state" || name == "bot-state") {
                    state_ch_id = Some(ch_id.get());
                }
                if !has_configured_indian
                    && (name.contains("indian") || name.contains("desi") || name.contains("mms"))
                {
                    if let Ok(msgs) = ch_id.messages(http, serenity::GetMessages::new().limit(10)).await {
                        let is_indian_ch = msgs.iter().any(|m| {
                            m.author.bot
                                && m.embeds.iter().any(|e| {
                                    e.url.as_deref().unwrap_or("").contains("source=indian")
                                })
                        });
                        if is_indian_ch {
                            let ch_str = ch_id.get().to_string();
                            let _ = queries::set_indian_channel(&data.db, &guild_str, Some(&ch_str)).await;
                            hydrate_channel_seen_history(data, http, ch_id, &guild_str).await;
                        }
                    }
                }
            }
        }
    }

    if let Some(sid) = state_ch_id {
        if let Ok(mut w) = DISCOVERED_STATE_CH.write() {
            *w = Some(sid);
        }
        let ch = serenity::ChannelId::new(sid);
        let mut before_id: Option<serenity::MessageId> = None;
        let mut loaded = 0usize;
        for _ in 0..25 {
            let mut req = serenity::GetMessages::new().limit(100);
            if let Some(id) = before_id {
                req = req.before(id);
            }
            let msgs = match ch.messages(http, req).await {
                Ok(m) => m,
                Err(e) => {
                    warn!("⚠️ Failed reading Telegram state channel {}: {}", sid, e);
                    break;
                }
            };
            if msgs.is_empty() {
                break;
            }
            before_id = msgs.last().map(|m| m.id);
            let fetched = msgs.len();
            for m in msgs {
                if !m.author.bot || !m.content.starts_with("TG_SEEN:") {
                    continue;
                }
                let payload = m.content.trim_start_matches("TG_SEEN:");
                for raw_key in payload.split('\n').flat_map(|l| l.split(',')) {
                    let key = raw_key.trim();
                    if key.is_empty() {
                        continue;
                    }
                    if let Ok(mut tg) = RECENT_TELEGRAM_POSTED.write() {
                        tg.insert(key.to_lowercase());
                        if let Some(stripped) = key.strip_prefix("title:") {
                            tg.insert(format!("t:{}", stripped));
                        } else if let Some(stripped) = key.strip_prefix("mp4:") {
                            tg.insert(format!("f:{}", stripped));
                        }
                    }
                    let _ = queries::mark_telegram_seen(&data.db, key).await;
                    loaded += 1;
                }
            }
            if fetched < 100 {
                break;
            }
        }
        info!("📱 Telegram state channel {} active (hydrated {} persistent seen key(s))", sid, loaded);
    } else {
        info!("📱 No TELEGRAM_STATE_CHANNEL_ID or #telegram-state Discord channel found; Telegram dedup uses local SQLite only");
    }
}

async fn persist_telegram_state_keys(http: &Arc<serenity::Http>, keys: &[String]) {
    let ch_opt = DISCOVERED_STATE_CH.read().ok().and_then(|r| *r);
    let Some(ch_id) = ch_opt else {
        return;
    };
    let clean: Vec<&str> = keys
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if clean.is_empty() {
        return;
    }
    let body = format!("TG_SEEN:{}", clean.join(","));
    if body.len() <= 1900 {
        if let Err(e) = serenity::ChannelId::new(ch_id).say(http, body).await {
            warn!("⚠️ Failed saving seen state to Discord channel {}: {}", ch_id, e);
        }
    }
}

async fn post_videos(
    data: &Data,
    http: &Arc<serenity::Http>,
    client: &IndianClient,
    videos: &[IndianVideo],
    force: bool,
) -> Result<usize> {
    if !force && !STARTUP_HYDRATED.swap(true, Ordering::SeqCst) {
        hydrate_startup_state(data, http).await;
    }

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

    // Hydrate BOTH Discord and Telegram seen history from Discord BEFORE posting anywhere!
    if !force {
        for cfg in &relevant {
            if let Some(ch_str) = &cfg.indian_channel_id {
                if let Ok(ch_u64) = ch_str.parse::<u64>() {
                    hydrate_channel_seen_history(
                        data,
                        http,
                        serenity::ChannelId::new(ch_u64),
                        &cfg.guild_id,
                    )
                    .await;
                }
            }
        }
    }

    // Post once per video to Telegram (independent of Discord guild count)
    let tg_total = post_to_telegram(data, http, client, videos, force).await;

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

        let mut posted_this_tick = 0usize;

        // Keep newest-first order (sorted by date_key descending in fetch_indian_videos)
        for video in videos {
            // Limit to 2 per tick per guild to conserve bandwidth
            if posted_this_tick >= 2 {
                break;
            }

            let item_id = video.id.trim().to_lowercase();
            let clean_title = strip_title_emojis(&video.title).to_lowercase();
            let norm_title = normalize_title_key(&video.title);
            let ch_id_key = format!("{}:{}", channel_id_u64, item_id);
            let ch_title_key = format!("{}:{}", channel_id_u64, clean_title);
            let ch_norm_key = format!("{}:t:{}", channel_id_u64, norm_title);

            if !force {
                match is_discord_already_seen(
                    &data.db,
                    &cfg.guild_id,
                    channel_id_u64,
                    &item_id,
                    &norm_title,
                    &clean_title,
                )
                .await
                {
                    Some(true) | None => continue,
                    Some(false) => {}
                }
            }

            // Anti-clickbait verification: ensure a real playable MP4 URL exists BEFORE posting
            let Some(resolved_mp4) = resolve_verified_mp4(client, video).await else {
                continue;
            };

            let (mp4_norm, mp4_file) = normalize_mp4_keys(&resolved_mp4);
            let ch_mp4_key = format!("{}:m:{}", channel_id_u64, mp4_norm);
            let ch_mp4file_key = format!("{}:f:{}", channel_id_u64, mp4_file);

            if !force {
                let mut mp4_seen = false;
                if let Ok(recent) = RECENT_POSTED.read() {
                    if (!mp4_norm.is_empty() && recent.contains(&ch_mp4_key))
                        || (!mp4_file.is_empty() && recent.contains(&ch_mp4file_key))
                    {
                        mp4_seen = true;
                    }
                }
                if !mp4_seen && !mp4_file.is_empty() {
                    if let Ok(true) =
                        queries::is_indian_seen(&data.db, &cfg.guild_id, &format!("mp4:{}", mp4_file)).await
                    {
                        mp4_seen = true;
                    }
                }
                if mp4_seen {
                    if let Ok(mut recent) = RECENT_POSTED.write() {
                        recent.insert(ch_id_key.clone());
                        if !norm_title.is_empty() {
                            recent.insert(ch_norm_key.clone());
                        }
                    }
                    let _ = queries::mark_indian_seen(&data.db, &cfg.guild_id, &video.id).await;
                    continue;
                }
            }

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

            // Only download & attach raw MP4 bytes on Discord if DISCORD_UPLOAD_MP4_ATTACHMENTS=true;
            // default false saves gigabytes/month of Render outbound bandwidth.
            let maybe_bytes = if data.config.discord_upload_mp4_attachments && !resolved_mp4.contains(".m3u8") {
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
            } else if !resolved_mp4.contains("fsiblog") && !resolved_mp4.contains(".m3u8") {
                // Open CDN links (kamababa29/kamababa.cam) play natively in Discord with 0 MB Render egress
                let msg = serenity::CreateMessage::new()
                    .content(&resolved_mp4)
                    .embed(embed.clone());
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
                        if recent.len() > 10_000 {
                            recent.clear();
                        }
                        recent.insert(ch_id_key);
                        if !clean_title.is_empty() {
                            recent.insert(ch_title_key);
                        }
                        if !norm_title.is_empty() {
                            recent.insert(ch_norm_key);
                        }
                        if !mp4_norm.is_empty() {
                            recent.insert(ch_mp4_key);
                        }
                        if !mp4_file.is_empty() {
                            recent.insert(ch_mp4file_key);
                        }
                    }
                    // Mark as seen in SQLite database (ID, canonical title, and MP4 filename)
                    if let Err(e) = queries::mark_indian_seen(&data.db, &cfg.guild_id, &video.id).await {
                        error!("DB error marking indian seen: {}", e);
                    }
                    if !norm_title.is_empty() {
                        let _ = queries::mark_indian_seen(
                            &data.db,
                            &cfg.guild_id,
                            &format!("title:{}", norm_title),
                        )
                        .await;
                    }
                    if !mp4_file.is_empty() {
                        let _ = queries::mark_indian_seen(
                            &data.db,
                            &cfg.guild_id,
                            &format!("mp4:{}", mp4_file),
                        )
                        .await;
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
