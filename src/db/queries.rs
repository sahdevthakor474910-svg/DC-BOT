use anyhow::Result;
use sqlx::{Row, SqlitePool};

// ────────────────────────────────────────────────────────────────────────────
// Structs returned by queries
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GuildConfig {
    pub guild_id: String,
    pub meme_channel_id: Option<String>,
    pub posting_interval_secs: i64,
    pub brainrot_channel_id: Option<String>,
    pub shitposting_channel_id: Option<String>,
    pub instagram_channel_id: Option<String>,
    pub news_channel_id: Option<String>,
    pub free_games_channel_id: Option<String>,
    pub nsfw_channel_id: Option<String>,
    pub rule34_channel_id: Option<String>,
    pub porn_channel_id: Option<String>,
    pub hentai_channel_id: Option<String>,
    pub jav_channel_id: Option<String>,          // added via migration 004
    pub porn_video_channel_id: Option<String>,    // added via migration 005 (RedTube)
    pub okxxx_channel_id: Option<String>,         // added via migration 006 (ok.xxx)
    pub coc_channel_id: Option<String>,           // added via migration 008 (CoC)
    pub twitter_channel_id: Option<String>,       // added via migration 009 (X/Twitter)
    pub twitter_global_channel_id: Option<String>,// added via migration 010 (X Global)
    pub twitter_asia_channel_id: Option<String>,  // added via migration 010 (X Asia)
    pub dmc_channel_id: Option<String>,           // added via migration 011 (DMC)
    pub xnxx_channel_id: Option<String>,          // added via migration 012 (XNXX)
    pub javhd_channel_id: Option<String>,         // added via migration 013 (JAVHD)
    pub hanime_channel_id: Option<String>,        // added via migration 014 (Hanime)
    pub pornclips_channel_id: Option<String>,     // added via migration 015 (Porn Clips)
    pub indian_channel_id: Option<String>,        // added via migration 021 (Indian Viral MMS)
    pub auto_react_enabled: bool,
    pub gali_response_enabled: bool,              // added via migration 017 (Gali response)
    pub safe_mode_enabled: bool,                  // added via migration 018 (Safe mode)
    pub bot_response_enabled: bool,               // added via migration 019 (Bot response master toggle)
    pub sassy_mode_enabled: bool,                 // added via migration 020 (Sassy flirty mode)
}

impl Default for GuildConfig {
    fn default() -> Self {
        Self {
            guild_id: String::new(),
            meme_channel_id: None,
            posting_interval_secs: 60,
            brainrot_channel_id: None,
            shitposting_channel_id: None,
            instagram_channel_id: None,
            news_channel_id: None,
            free_games_channel_id: None,
            nsfw_channel_id: None,
            rule34_channel_id: None,
            porn_channel_id: None,
            hentai_channel_id: None,
            jav_channel_id: None,
            porn_video_channel_id: None,
            okxxx_channel_id: None,
            coc_channel_id: None,
            twitter_channel_id: None,
            twitter_global_channel_id: None,
            twitter_asia_channel_id: None,
            dmc_channel_id: None,
            xnxx_channel_id: None,
            javhd_channel_id: None,
            hanime_channel_id: None,
            pornclips_channel_id: None,
            indian_channel_id: None,
            auto_react_enabled: true,
            gali_response_enabled: true,
            safe_mode_enabled: false,
            bot_response_enabled: true,
            sassy_mode_enabled: false,
        }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Guild config
// ────────────────────────────────────────────────────────────────────────────

/// Ensure a row exists for the guild and return it.
pub async fn get_or_create_guild(db: &SqlitePool, guild_id: &str) -> Result<GuildConfig> {
    sqlx::query(
        "INSERT OR IGNORE INTO guild_config (guild_id, posting_interval_secs, auto_react_enabled, gali_response_enabled, safe_mode_enabled, bot_response_enabled, sassy_mode_enabled) VALUES (?, 60, 1, 1, 0, 1, 0)",
    )
    .bind(guild_id)
    .execute(db)
    .await?;

    let row = sqlx::query(
                "SELECT guild_id, meme_channel_id, posting_interval_secs, \
                brainrot_channel_id, shitposting_channel_id, instagram_channel_id, \
                news_channel_id, free_games_channel_id, nsfw_channel_id, rule34_channel_id, \
                porn_channel_id, hentai_channel_id, jav_channel_id, porn_video_channel_id, \
                okxxx_channel_id, coc_channel_id, twitter_channel_id, twitter_global_channel_id, \
                twitter_asia_channel_id, dmc_channel_id, xnxx_channel_id, javhd_channel_id, hanime_channel_id, pornclips_channel_id, indian_channel_id, auto_react_enabled, gali_response_enabled, safe_mode_enabled, bot_response_enabled, sassy_mode_enabled \
         FROM guild_config WHERE guild_id = ?",
    )
    .bind(guild_id)
    .fetch_one(db)
    .await?;

    Ok(GuildConfig {
        guild_id: row.get("guild_id"),
        meme_channel_id: row.get("meme_channel_id"),
        posting_interval_secs: row.get("posting_interval_secs"),
        brainrot_channel_id: row.get("brainrot_channel_id"),
        shitposting_channel_id: row.get("shitposting_channel_id"),
        instagram_channel_id: row.get("instagram_channel_id"),
        news_channel_id: row.get("news_channel_id"),
        free_games_channel_id: row.get("free_games_channel_id"),
        nsfw_channel_id: row.get("nsfw_channel_id"),
        rule34_channel_id: row.get("rule34_channel_id"),
        porn_channel_id: row.get("porn_channel_id"),
        hentai_channel_id: row.get("hentai_channel_id"),
        jav_channel_id: row.get("jav_channel_id"),
        porn_video_channel_id: row.get("porn_video_channel_id"),
        okxxx_channel_id: row.get("okxxx_channel_id"),
        coc_channel_id: row.get("coc_channel_id"),
        twitter_channel_id: row.get("twitter_channel_id"),
        twitter_global_channel_id: row.get("twitter_global_channel_id"),
        twitter_asia_channel_id: row.get("twitter_asia_channel_id"),
        dmc_channel_id: row.get("dmc_channel_id"),
        xnxx_channel_id: row.get("xnxx_channel_id"),
        javhd_channel_id: row.get("javhd_channel_id"),
        hanime_channel_id: row.get("hanime_channel_id"),
        pornclips_channel_id: row.get("pornclips_channel_id"),
        indian_channel_id: row.get("indian_channel_id"),
        auto_react_enabled: row.get::<i64, _>("auto_react_enabled") != 0,
        gali_response_enabled: row.get::<i64, _>("gali_response_enabled") != 0,
        safe_mode_enabled: row.get::<i64, _>("safe_mode_enabled") != 0,
        bot_response_enabled: row.get::<i64, _>("bot_response_enabled") != 0,
        sassy_mode_enabled: row.get::<i64, _>("sassy_mode_enabled") != 0,
    })
}

pub async fn set_coc_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, coc_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET coc_channel_id = excluded.coc_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_meme_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, meme_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET meme_channel_id = excluded.meme_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_brainrot_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, brainrot_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET brainrot_channel_id = excluded.brainrot_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_shitposting_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, shitposting_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET shitposting_channel_id = excluded.shitposting_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_instagram_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, instagram_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET instagram_channel_id = excluded.instagram_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_news_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, news_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET news_channel_id = excluded.news_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_free_games_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, free_games_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET free_games_channel_id = excluded.free_games_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_nsfw_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, nsfw_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET nsfw_channel_id = excluded.nsfw_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_rule34_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, rule34_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET rule34_channel_id = excluded.rule34_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_porn_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, porn_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET porn_channel_id = excluded.porn_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_hentai_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, hentai_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET hentai_channel_id = excluded.hentai_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_jav_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, jav_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET jav_channel_id = excluded.jav_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_auto_react_enabled(db: &SqlitePool, guild_id: &str, enabled: bool) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, auto_react_enabled) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET auto_react_enabled = excluded.auto_react_enabled",
    )
    .bind(guild_id)
    .bind(if enabled { 1 } else { 0 })
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_gali_response_enabled(db: &SqlitePool, guild_id: &str, enabled: bool) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, gali_response_enabled) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET gali_response_enabled = excluded.gali_response_enabled",
    )
    .bind(guild_id)
    .bind(if enabled { 1 } else { 0 })
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_safe_mode_enabled(db: &SqlitePool, guild_id: &str, enabled: bool) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, safe_mode_enabled) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET safe_mode_enabled = excluded.safe_mode_enabled",
    )
    .bind(guild_id)
    .bind(if enabled { 1 } else { 0 })
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_bot_response_enabled(db: &SqlitePool, guild_id: &str, enabled: bool) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, bot_response_enabled) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET bot_response_enabled = excluded.bot_response_enabled",
    )
    .bind(guild_id)
    .bind(if enabled { 1 } else { 0 })
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_sassy_mode_enabled(db: &SqlitePool, guild_id: &str, enabled: bool) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, sassy_mode_enabled) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET sassy_mode_enabled = excluded.sassy_mode_enabled",
    )
    .bind(guild_id)
    .bind(if enabled { 1 } else { 0 })
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_posting_interval(db: &SqlitePool, guild_id: &str, secs: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, posting_interval_secs) \
         VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET posting_interval_secs = excluded.posting_interval_secs",
    )
    .bind(guild_id)
    .bind(secs)
    .execute(db)
    .await?;
    Ok(())
}

/// Return all guild configs.
pub async fn get_all_guild_configs(db: &SqlitePool) -> Result<Vec<GuildConfig>> {
    let rows = sqlx::query(
        "SELECT guild_id, meme_channel_id, posting_interval_secs, \
                brainrot_channel_id, shitposting_channel_id, instagram_channel_id, \
                news_channel_id, free_games_channel_id, nsfw_channel_id, rule34_channel_id, \
                porn_channel_id, hentai_channel_id, jav_channel_id, porn_video_channel_id, \
                okxxx_channel_id, coc_channel_id, twitter_channel_id, twitter_global_channel_id, \
                twitter_asia_channel_id, dmc_channel_id, xnxx_channel_id, javhd_channel_id, hanime_channel_id, pornclips_channel_id, indian_channel_id, auto_react_enabled, gali_response_enabled, safe_mode_enabled, bot_response_enabled, sassy_mode_enabled \
         FROM guild_config",
    )
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| GuildConfig {
            guild_id: r.get("guild_id"),
            meme_channel_id: r.get("meme_channel_id"),
            posting_interval_secs: r.get("posting_interval_secs"),
            brainrot_channel_id: r.get("brainrot_channel_id"),
            shitposting_channel_id: r.get("shitposting_channel_id"),
            instagram_channel_id: r.get("instagram_channel_id"),
            news_channel_id: r.get("news_channel_id"),
            free_games_channel_id: r.get("free_games_channel_id"),
            nsfw_channel_id: r.get("nsfw_channel_id"),
            rule34_channel_id: r.get("rule34_channel_id"),
            porn_channel_id: r.get("porn_channel_id"),
            hentai_channel_id: r.get("hentai_channel_id"),
            jav_channel_id: r.get("jav_channel_id"),
            porn_video_channel_id: r.get("porn_video_channel_id"),
            okxxx_channel_id: r.get("okxxx_channel_id"),
            coc_channel_id: r.get("coc_channel_id"),
            twitter_channel_id: r.get("twitter_channel_id"),
            twitter_global_channel_id: r.get("twitter_global_channel_id"),
            twitter_asia_channel_id: r.get("twitter_asia_channel_id"),
            dmc_channel_id: r.get("dmc_channel_id"),
            xnxx_channel_id: r.get("xnxx_channel_id"),
            javhd_channel_id: r.get("javhd_channel_id"),
            hanime_channel_id: r.get("hanime_channel_id"),
            pornclips_channel_id: r.get("pornclips_channel_id"),
            indian_channel_id: r.get("indian_channel_id"),
            auto_react_enabled: r.get::<i64, _>("auto_react_enabled") != 0,
            gali_response_enabled: r.get::<i64, _>("gali_response_enabled") != 0,
            safe_mode_enabled: r.get::<i64, _>("safe_mode_enabled") != 0,
            bot_response_enabled: r.get::<i64, _>("bot_response_enabled") != 0,
            sassy_mode_enabled: r.get::<i64, _>("sassy_mode_enabled") != 0,
        })
        .collect())
}

// ────────────────────────────────────────────────────────────────────────────
// Reaction channels
// ────────────────────────────────────────────────────────────────────────────

pub async fn add_reaction_channel(
    db: &SqlitePool,
    guild_id: &str,
    channel_id: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO reaction_channels (guild_id, channel_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove_reaction_channel(
    db: &SqlitePool,
    guild_id: &str,
    channel_id: &str,
) -> Result<()> {
    sqlx::query("DELETE FROM reaction_channels WHERE guild_id = ? AND channel_id = ?")
        .bind(guild_id)
        .bind(channel_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get_reaction_channels(db: &SqlitePool, guild_id: &str) -> Result<Vec<String>> {
    let rows =
        sqlx::query("SELECT channel_id FROM reaction_channels WHERE guild_id = ?")
            .bind(guild_id)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|r| r.get("channel_id")).collect())
}

pub async fn is_reaction_channel(
    db: &SqlitePool,
    guild_id: &str,
    channel_id: &str,
) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM reaction_channels WHERE guild_id = ? AND channel_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(channel_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

// ────────────────────────────────────────────────────────────────────────────
// Reaction users
// ────────────────────────────────────────────────────────────────────────────

pub async fn add_reaction_user(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<()> {
    sqlx::query("INSERT OR IGNORE INTO reaction_users (guild_id, user_id) VALUES (?, ?)")
        .bind(guild_id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn remove_reaction_user(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<()> {
    sqlx::query("DELETE FROM reaction_users WHERE guild_id = ? AND user_id = ?")
        .bind(guild_id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get_reaction_users(db: &SqlitePool, guild_id: &str) -> Result<Vec<String>> {
    let rows = sqlx::query("SELECT user_id FROM reaction_users WHERE guild_id = ?")
        .bind(guild_id)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|r| r.get("user_id")).collect())
}

pub async fn is_reaction_user(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<bool> {
    let row =
        sqlx::query("SELECT 1 FROM reaction_users WHERE guild_id = ? AND user_id = ? LIMIT 1")
            .bind(guild_id)
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    Ok(row.is_some())
}

// ────────────────────────────────────────────────────────────────────────────
// Channel and User Custom Emojis (Overrides)
// ────────────────────────────────────────────────────────────────────────────

pub async fn add_channel_emoji(db: &SqlitePool, guild_id: &str, channel_id: &str, emoji: &str) -> Result<()> {
    sqlx::query("INSERT OR IGNORE INTO channel_emojis (guild_id, channel_id, emoji) VALUES (?, ?, ?)")
        .bind(guild_id)
        .bind(channel_id)
        .bind(emoji)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn remove_channel_emoji(db: &SqlitePool, guild_id: &str, channel_id: &str, emoji: &str) -> Result<()> {
    sqlx::query("DELETE FROM channel_emojis WHERE guild_id = ? AND channel_id = ? AND emoji = ?")
        .bind(guild_id)
        .bind(channel_id)
        .bind(emoji)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get_channel_emojis(db: &SqlitePool, guild_id: &str, channel_id: &str) -> Result<Vec<String>> {
    let rows = sqlx::query("SELECT emoji FROM channel_emojis WHERE guild_id = ? AND channel_id = ?")
        .bind(guild_id)
        .bind(channel_id)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|r| r.get("emoji")).collect())
}

pub async fn add_user_emoji(db: &SqlitePool, guild_id: &str, user_id: &str, emoji: &str) -> Result<()> {
    sqlx::query("INSERT OR IGNORE INTO user_emojis (guild_id, user_id, emoji) VALUES (?, ?, ?)")
        .bind(guild_id)
        .bind(user_id)
        .bind(emoji)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn remove_user_emoji(db: &SqlitePool, guild_id: &str, user_id: &str, emoji: &str) -> Result<()> {
    sqlx::query("DELETE FROM user_emojis WHERE guild_id = ? AND user_id = ? AND emoji = ?")
        .bind(guild_id)
        .bind(user_id)
        .bind(emoji)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get_user_emojis(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<Vec<String>> {
    let rows = sqlx::query("SELECT emoji FROM user_emojis WHERE guild_id = ? AND user_id = ?")
        .bind(guild_id)
        .bind(user_id)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|r| r.get("emoji")).collect())
}

// ────────────────────────────────────────────────────────────────────────────
// Reaction emojis (default fallback list)
// ────────────────────────────────────────────────────────────────────────────

pub async fn add_emoji(db: &SqlitePool, guild_id: &str, emoji: &str) -> Result<()> {
    sqlx::query("INSERT OR IGNORE INTO reaction_emojis (guild_id, emoji) VALUES (?, ?)")
        .bind(guild_id)
        .bind(emoji)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn remove_emoji(db: &SqlitePool, guild_id: &str, emoji: &str) -> Result<()> {
    sqlx::query("DELETE FROM reaction_emojis WHERE guild_id = ? AND emoji = ?")
        .bind(guild_id)
        .bind(emoji)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get_emojis(db: &SqlitePool, guild_id: &str) -> Result<Vec<String>> {
    let rows = sqlx::query("SELECT emoji FROM reaction_emojis WHERE guild_id = ?")
        .bind(guild_id)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|r| r.get("emoji")).collect())
}

// ────────────────────────────────────────────────────────────────────────────
// Seen posts (deduplication)
// ────────────────────────────────────────────────────────────────────────────

pub async fn is_post_seen(db: &SqlitePool, guild_id: &str, post_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_posts WHERE guild_id = ? AND post_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(post_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_post_seen(db: &SqlitePool, guild_id: &str, post_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_posts (guild_id, post_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(post_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_posts(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_posts WHERE posted_at < datetime('now', ? || ' days')",
    )
    .bind(format!("-{}", days))
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

// ────────────────────────────────────────────────────────────────────────────
// Seen news
// ────────────────────────────────────────────────────────────────────────────

pub async fn is_news_seen(db: &SqlitePool, guild_id: &str, article_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_news WHERE guild_id = ? AND article_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(article_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_news_seen(db: &SqlitePool, guild_id: &str, article_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_news (guild_id, article_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(article_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_news(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_news WHERE seen_at < datetime('now', ? || ' days')",
    )
    .bind(format!("-{}", days))
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

// ────────────────────────────────────────────────────────────────────────────
// Seen giveaways
// ────────────────────────────────────────────────────────────────────────────

pub async fn is_giveaway_seen(db: &SqlitePool, guild_id: &str, giveaway_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_giveaways WHERE guild_id = ? AND giveaway_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(giveaway_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_giveaway_seen(db: &SqlitePool, guild_id: &str, giveaway_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_giveaways (guild_id, giveaway_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(giveaway_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_giveaways(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_giveaways WHERE seen_at < datetime('now', ? || ' days')",
    )
    .bind(format!("-{}", days))
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

// ────────────────────────────────────────────────────────────────────────────
// Seen JAV (deduplication)
// ────────────────────────────────────────────────────────────────────────────

pub async fn is_jav_seen(db: &SqlitePool, guild_id: &str, content_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_jav WHERE guild_id = ? AND content_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(content_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_jav_seen(db: &SqlitePool, guild_id: &str, content_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_jav (guild_id, content_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(content_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_jav(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_jav WHERE seen_at < datetime('now', ? || ' days')",
    )
    .bind(format!("-{}", days))
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

// ────────────────────────────────────────────────────────────────────────────
// Seen porn videos (RedTube deduplication)
// ────────────────────────────────────────────────────────────────────────────

pub async fn set_porn_video_channel(
    db: &SqlitePool,
    guild_id: &str,
    channel_id: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, porn_video_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET porn_video_channel_id = excluded.porn_video_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn is_porn_video_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_porn_videos WHERE guild_id = ? AND video_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(video_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_porn_video_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_porn_videos (guild_id, video_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(video_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_porn_videos(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_porn_videos WHERE seen_at < datetime('now', ? || ' days')",
    )
    .bind(format!("-{}", days))
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub async fn set_okxxx_channel(
    db: &SqlitePool,
    guild_id: &str,
    channel_id: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, okxxx_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET okxxx_channel_id = excluded.okxxx_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn is_okxxx_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_okxxx WHERE guild_id = ? AND video_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(video_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_okxxx_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_okxxx (guild_id, video_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(video_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_okxxx(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_okxxx WHERE seen_at < datetime('now', ? || ' days')",
    )
    .bind(format!("-{}", days))
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub async fn set_xnxx_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, xnxx_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET xnxx_channel_id = excluded.xnxx_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn is_xnxx_seen(db: &SqlitePool, guild_id: &str, item_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_xnxx WHERE guild_id = ? AND item_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(item_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_xnxx_seen(db: &SqlitePool, guild_id: &str, item_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_xnxx (guild_id, item_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(item_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_xnxx(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_xnxx WHERE seen_at < strftime('%s','now') - ? * 86400",
    )
    .bind(days)
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub async fn set_javhd_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, javhd_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET javhd_channel_id = excluded.javhd_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn is_javhd_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_javhd WHERE guild_id = ? AND video_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(video_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_javhd_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_javhd (guild_id, video_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(video_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_javhd(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_javhd WHERE seen_at < datetime('now', ? || ' days')",
    )
    .bind(format!("-{}", days))
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub async fn set_pornclips_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, pornclips_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET pornclips_channel_id = excluded.pornclips_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn is_pornclips_seen(db: &SqlitePool, guild_id: &str, item_id: &str) -> Result<bool> {
    let item_lower = item_id.trim().to_lowercase();
    let row = sqlx::query(
        "SELECT 1 FROM seen_pornclips WHERE guild_id = ? AND LOWER(item_id) = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(item_lower)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_pornclips_seen(db: &SqlitePool, guild_id: &str, item_id: &str) -> Result<()> {
    let item_lower = item_id.trim().to_lowercase();
    sqlx::query(
        "INSERT OR IGNORE INTO seen_pornclips (guild_id, item_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(item_lower)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_pornclips(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_pornclips WHERE seen_at < strftime('%s','now') - ? * 86400",
    )
    .bind(days)
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub async fn set_indian_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, indian_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET indian_channel_id = excluded.indian_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn is_indian_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_indian WHERE guild_id = ? AND video_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(video_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_indian_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_indian (guild_id, video_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(video_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_indian(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_indian WHERE seen_at < strftime('%s','now') - ? * 86400",
    )
    .bind(days)
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

// ────────────────────────────────────────────────────────────────────────────
// 📱 Telegram deduplication helpers
// ────────────────────────────────────────────────────────────────────────────

pub async fn is_telegram_seen(db: &SqlitePool, video_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_telegram WHERE video_id = ? LIMIT 1",
    )
    .bind(video_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_telegram_seen(db: &SqlitePool, video_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_telegram (video_id) VALUES (?)",
    )
    .bind(video_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_telegram(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_telegram WHERE seen_at < strftime('%s','now') - ? * 86400",
    )
    .bind(days)
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}

pub async fn set_hanime_channel(db: &SqlitePool, guild_id: &str, channel_id: Option<&str>) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, hanime_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET hanime_channel_id = excluded.hanime_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn is_hanime_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_hanime WHERE guild_id = ? AND video_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(video_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_hanime_seen(db: &SqlitePool, guild_id: &str, video_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_hanime (guild_id, video_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(video_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_hanime(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_hanime WHERE seen_at < datetime('now', ? || ' days')",
    )
    .bind(format!("-{}", days))
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}


pub async fn is_coc_seen(db: &SqlitePool, guild_id: &str, item_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_coc WHERE guild_id = ? AND item_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(item_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_coc_seen(db: &SqlitePool, guild_id: &str, item_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_coc (guild_id, item_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(item_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_coc(db: &SqlitePool, days: i64) -> Result<()> {
    sqlx::query(
        "DELETE FROM seen_coc WHERE seen_at < strftime('%s','now') - ?",
    )
    .bind(days * 86_400)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn clear_guild_seen_cache(db: &SqlitePool, guild_id: &str) -> Result<()> {
    sqlx::query("DELETE FROM seen_posts WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_news WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_giveaways WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_jav WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_porn_videos WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_okxxx WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_xnxx WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_coc WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_tweets WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_javhd WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_hanime WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_pornclips WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_indian WHERE guild_id = ?").bind(guild_id).execute(db).await?;
    sqlx::query("DELETE FROM seen_telegram").execute(db).await?;
    Ok(())
}

// ────────────────────────────────────────────────────────────────────────────
// X / Twitter channel + seen_tweets (deduplication)
// ────────────────────────────────────────────────────────────────────────────

pub async fn set_twitter_channel(
    db: &SqlitePool,
    guild_id: &str,
    channel_id: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, twitter_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET twitter_channel_id = excluded.twitter_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_twitter_global_channel(
    db: &SqlitePool,
    guild_id: &str,
    channel_id: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, twitter_global_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET twitter_global_channel_id = excluded.twitter_global_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_twitter_asia_channel(
    db: &SqlitePool,
    guild_id: &str,
    channel_id: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, twitter_asia_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET twitter_asia_channel_id = excluded.twitter_asia_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_dmc_channel(
    db: &SqlitePool,
    guild_id: &str,
    channel_id: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO guild_config (guild_id, dmc_channel_id) VALUES (?, ?) \
         ON CONFLICT(guild_id) DO UPDATE SET dmc_channel_id = excluded.dmc_channel_id",
    )
    .bind(guild_id)
    .bind(channel_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn is_tweet_seen(db: &SqlitePool, guild_id: &str, tweet_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM seen_tweets WHERE guild_id = ? AND tweet_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(tweet_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn mark_tweet_seen(db: &SqlitePool, guild_id: &str, tweet_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO seen_tweets (guild_id, tweet_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(tweet_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn prune_old_seen_tweets(db: &SqlitePool, days: i64) -> Result<u64> {
    let result = sqlx::query(
        "DELETE FROM seen_tweets WHERE seen_at < datetime('now', ? || ' days')",
    )
    .bind(format!("-{}", days))
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}


// ────────────────────────────────────────────────────────────────────────────
// Blocked users (per-guild command ban)
// ────────────────────────────────────────────────────────────────────────────

pub async fn block_user(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO blocked_users (guild_id, user_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn unblock_user(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<()> {
    sqlx::query("DELETE FROM blocked_users WHERE guild_id = ? AND user_id = ?")
        .bind(guild_id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn is_user_blocked(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM blocked_users WHERE guild_id = ? AND user_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn get_blocked_users(db: &SqlitePool, guild_id: &str) -> Result<Vec<String>> {
    let rows = sqlx::query("SELECT user_id FROM blocked_users WHERE guild_id = ?")
        .bind(guild_id)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|r| r.get("user_id")).collect())
}

// ── Menace Roast Targets ───────────────────────────────────────────────────

pub async fn add_menace_user(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO menace_targets (guild_id, user_id) VALUES (?, ?)",
    )
    .bind(guild_id)
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove_menace_user(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<()> {
    sqlx::query("DELETE FROM menace_targets WHERE guild_id = ? AND user_id = ?")
        .bind(guild_id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn is_menace_user(db: &SqlitePool, guild_id: &str, user_id: &str) -> Result<bool> {
    let row = sqlx::query(
        "SELECT 1 FROM menace_targets WHERE guild_id = ? AND user_id = ? LIMIT 1",
    )
    .bind(guild_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

pub async fn get_menace_users(db: &SqlitePool, guild_id: &str) -> Result<Vec<String>> {
    let rows = sqlx::query("SELECT user_id FROM menace_targets WHERE guild_id = ?")
        .bind(guild_id)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|r| r.get("user_id")).collect())
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GuildSetupBackup {
    pub config: GuildConfig,
    pub reaction_channels: Vec<String>,
    pub reaction_users: Vec<String>,
    pub reaction_emojis: Vec<String>,
    pub channel_emojis: Vec<(String, String)>, // (channel_id, emoji)
    pub user_emojis: Vec<(String, String)>,    // (user_id, emoji)
    pub blocked_users: Vec<String>,
}

pub async fn export_guild_setup(db: &SqlitePool, guild_id: &str) -> Result<GuildSetupBackup> {
    let config = get_or_create_guild(db, guild_id).await?;
    let reaction_channels = get_reaction_channels(db, guild_id).await?;
    let reaction_users = get_reaction_users(db, guild_id).await?;
    let reaction_emojis = get_emojis(db, guild_id).await?;

    let channel_emojis_rows = sqlx::query("SELECT channel_id, emoji FROM channel_emojis WHERE guild_id = ?")
        .bind(guild_id)
        .fetch_all(db)
        .await?;
    let channel_emojis = channel_emojis_rows.into_iter()
        .map(|r| (r.get("channel_id"), r.get("emoji")))
        .collect();

    let user_emojis_rows = sqlx::query("SELECT user_id, emoji FROM user_emojis WHERE guild_id = ?")
        .bind(guild_id)
        .fetch_all(db)
        .await?;
    let user_emojis = user_emojis_rows.into_iter()
        .map(|r| (r.get("user_id"), r.get("emoji")))
        .collect();

    let blocked_users = get_blocked_users(db, guild_id).await?;

    Ok(GuildSetupBackup {
        config,
        reaction_channels,
        reaction_users,
        reaction_emojis,
        channel_emojis,
        user_emojis,
        blocked_users,
    })
}

pub async fn import_guild_setup(db: &SqlitePool, guild_id: &str, mut backup: GuildSetupBackup) -> Result<()> {
    backup.config.guild_id = guild_id.to_string();

    let mut tx = db.begin().await?;

    sqlx::query("DELETE FROM guild_config WHERE guild_id = ?").bind(guild_id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM reaction_channels WHERE guild_id = ?").bind(guild_id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM reaction_users WHERE guild_id = ?").bind(guild_id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM reaction_emojis WHERE guild_id = ?").bind(guild_id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM channel_emojis WHERE guild_id = ?").bind(guild_id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM user_emojis WHERE guild_id = ?").bind(guild_id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM blocked_users WHERE guild_id = ?").bind(guild_id).execute(&mut *tx).await?;

    sqlx::query(
        "INSERT INTO guild_config (
            guild_id, meme_channel_id, posting_interval_secs, brainrot_channel_id,
            shitposting_channel_id, instagram_channel_id, news_channel_id,
            free_games_channel_id, nsfw_channel_id, rule34_channel_id,
            porn_channel_id, hentai_channel_id, jav_channel_id,
            porn_video_channel_id, okxxx_channel_id, coc_channel_id,
            twitter_channel_id, twitter_global_channel_id, twitter_asia_channel_id,
            dmc_channel_id, xnxx_channel_id, javhd_channel_id, hanime_channel_id, pornclips_channel_id, indian_channel_id, auto_react_enabled, gali_response_enabled, safe_mode_enabled, bot_response_enabled, sassy_mode_enabled
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(&backup.config.guild_id)
    .bind(&backup.config.meme_channel_id)
    .bind(backup.config.posting_interval_secs)
    .bind(&backup.config.brainrot_channel_id)
    .bind(&backup.config.shitposting_channel_id)
    .bind(&backup.config.instagram_channel_id)
    .bind(&backup.config.news_channel_id)
    .bind(&backup.config.free_games_channel_id)
    .bind(&backup.config.nsfw_channel_id)
    .bind(&backup.config.rule34_channel_id)
    .bind(&backup.config.porn_channel_id)
    .bind(&backup.config.hentai_channel_id)
    .bind(&backup.config.jav_channel_id)
    .bind(&backup.config.porn_video_channel_id)
    .bind(&backup.config.okxxx_channel_id)
    .bind(&backup.config.coc_channel_id)
    .bind(&backup.config.twitter_channel_id)
    .bind(&backup.config.twitter_global_channel_id)
    .bind(&backup.config.twitter_asia_channel_id)
    .bind(&backup.config.dmc_channel_id)
    .bind(&backup.config.xnxx_channel_id)
    .bind(&backup.config.javhd_channel_id)
    .bind(&backup.config.hanime_channel_id)
    .bind(&backup.config.pornclips_channel_id)
    .bind(&backup.config.indian_channel_id)
    .bind(backup.config.auto_react_enabled)
    .bind(backup.config.gali_response_enabled)
    .bind(backup.config.safe_mode_enabled)
    .bind(backup.config.bot_response_enabled)
    .bind(backup.config.sassy_mode_enabled)
    .execute(&mut *tx)
    .await?;

    for ch in backup.reaction_channels {
        sqlx::query("INSERT INTO reaction_channels (guild_id, channel_id) VALUES (?, ?)")
            .bind(guild_id)
            .bind(ch)
            .execute(&mut *tx)
            .await?;
    }

    for u in backup.reaction_users {
        sqlx::query("INSERT INTO reaction_users (guild_id, user_id) VALUES (?, ?)")
            .bind(guild_id)
            .bind(u)
            .execute(&mut *tx)
            .await?;
    }

    for e in backup.reaction_emojis {
        sqlx::query("INSERT INTO reaction_emojis (guild_id, emoji) VALUES (?, ?)")
            .bind(guild_id)
            .bind(e)
            .execute(&mut *tx)
            .await?;
    }

    for (ch, e) in backup.channel_emojis {
        sqlx::query("INSERT INTO channel_emojis (guild_id, channel_id, emoji) VALUES (?, ?, ?)")
            .bind(guild_id)
            .bind(ch)
            .bind(e)
            .execute(&mut *tx)
            .await?;
    }

    for (u, e) in backup.user_emojis {
        sqlx::query("INSERT INTO user_emojis (guild_id, user_id, emoji) VALUES (?, ?, ?)")
            .bind(guild_id)
            .bind(u)
            .bind(e)
            .execute(&mut *tx)
            .await?;
    }

    for u in backup.blocked_users {
        sqlx::query("INSERT INTO blocked_users (guild_id, user_id) VALUES (?, ?)")
            .bind(guild_id)
            .bind(u)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;
    Ok(())
}

