use anyhow::Result;
use sqlx::SqlitePool;
use tracing::info;

/// Run all migration SQL files on first boot.
pub async fn run_migrations(db: &SqlitePool) -> Result<()> {
    info!("Running database migrations…");

    // Enable WAL mode for better concurrent read performance
    sqlx::query("PRAGMA journal_mode=WAL")
        .execute(db)
        .await?;

    // ── Migration 001: initial schema ─────────────────────────────────────────
    let m1 = include_str!("../../migrations/001_initial.sql");
    run_statements(db, m1).await?;

    // ── Migration 002: v2 upgrade ─────────────────────────────────────────────
    // Each ALTER TABLE is run individually. Duplicate-column errors are silently
    // swallowed so re-running the bot on an already-migrated DB is safe.
    let m2 = include_str!("../../migrations/002_upgrade.sql");
    run_migration_alter(db, m2, "002").await?;

    // ── Migration 003: NSFW + rule34 / porn / hentai channels ─────────────────
    let m3 = include_str!("../../migrations/003_nsfw_and_rule34.sql");
    run_migration_alter(db, m3, "003").await?;

    // ── Migration 004: JAV channel + seen_jav table ───────────────────────────
    let m4 = include_str!("../../migrations/004_jav_channel.sql");
    run_migration_alter(db, m4, "004").await?;

    // ── Migration 005: Porn video channel (RedTube) + seen_porn_videos table ─────────
    let m5 = include_str!("../../migrations/005_porn_videos.sql");
    run_migration_alter(db, m5, "005").await?;

    // ── Migration 006: ok.xxx channel + seen_okxxx table ──────────────────────
    let m6 = include_str!("../../migrations/006_okxxx_channel.sql");
    run_migration_alter(db, m6, "006").await?;

    // ── Migration 007: per-guild user blocklist ────────────────────────────────
    let m7 = include_str!("../../migrations/007_blocked_users.sql");
    run_statements(db, m7).await?;

    // ── Migration 008: Clash of Clans channel + seen_coc dedup table ──────────
    let m8 = include_str!("../../migrations/008_coc_channel.sql");
    run_migration_alter(db, m8, "008").await?;

    // ── Migration 009: X / Twitter channel + seen_tweets dedup table ──────────
    let m9 = include_str!("../../migrations/009_twitter_channel.sql");
    run_migration_alter(db, m9, "009").await?;

    // ── Migration 010: Split X/Twitter channels into Global and Asia ──────────
    let m10 = include_str!("../../migrations/010_twitter_split.sql");
    run_migration_alter(db, m10, "010").await?;

    // ── Migration 011: Add DMC Boss Analyzer channel ──────────────────────────
    let m11 = include_str!("../../migrations/011_dmc_channel.sql");
    run_migration_alter(db, m11, "011").await?;

    // ── Migration 012: XNXX channel + seen_xnxx dedup table ──────────────────
    let m12 = include_str!("../../migrations/012_xnxx_channel.sql");
    run_migration_alter(db, m12, "012").await?;

    // ── Migration 013: JAVHD channel + seen_javhd dedup table ────────────────
    let m13 = include_str!("../../migrations/013_javhd_channel.sql");
    run_migration_alter(db, m13, "013").await?;

    // ── Migration 014: Hanime channel + seen_hanime dedup table ──────────────
    let m14 = include_str!("../../migrations/014_hanime_channel.sql");
    run_migration_alter(db, m14, "014").await?;

    // 📦 Migration 015: Porn Clips channel + seen_pornclips dedup table 📦
    let m15 = include_str!("../../migrations/015_pornclips_channel.sql");
    run_migration_alter(db, m15, "015").await?;

    // 😈 Migration 016: Menace roast targets table
    let m16 = include_str!("../../migrations/016_menace_targets.sql");
    run_migration_alter(db, m16, "016").await?;

    // 🤬 Migration 017: Gali / slang auto-response toggle
    let m17 = include_str!("../../migrations/017_gali_response.sql");
    run_migration_alter(db, m17, "017").await?;

    // 🛡️ Migration 018: Safe mode toggle
    let m18 = include_str!("../../migrations/018_safe_mode.sql");
    run_migration_alter(db, m18, "018").await?;

    // 🔇 Migration 019: Bot response master toggle
    let m19 = include_str!("../../migrations/019_bot_response.sql");
    run_migration_alter(db, m19, "019").await?;

    // 💅 Migration 020: Sassy flirty mode toggle
    let m20 = include_str!("../../migrations/020_sassy_mode.sql");
    run_migration_alter(db, m20, "020").await?;

    // 🇮🇳 Migration 021: Indian Viral MMS channel + seen_indian table
    let m21 = include_str!("../../migrations/021_indian_channel.sql");
    run_migration_alter(db, m21, "021").await?;

    // 📱 Migration 022: Telegram deduplication table
    let m22 = include_str!("../../migrations/022_seen_telegram.sql");
    run_statements(db, m22).await?;

    info!("Database migrations complete");
    Ok(())
}

/// Execute each semicolon-delimited statement from the initial migration.
/// Lines starting with `--` are stripped first to avoid empty/comment statements.
async fn run_statements(db: &SqlitePool, sql: &str) -> Result<()> {
    for stmt in sql.split(';') {
        let stmt = stmt
            .lines()
            .filter(|l| !l.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        let stmt = stmt.trim();
        if !stmt.is_empty() {
            sqlx::query(stmt).execute(db).await?;
        }
    }
    Ok(())
}

/// Execute an ALTER-TABLE-heavy migration, tolerating "duplicate column" errors.
/// Safe to re-run on an already-migrated DB.
async fn run_migration_alter(db: &SqlitePool, sql: &str, label: &str) -> Result<()> {
    for stmt in sql.split(';') {
        // Strip comment lines
        let stmt = stmt
            .lines()
            .filter(|l| !l.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        let stmt = stmt.trim().to_string();
        if stmt.is_empty() {
            continue;
        }

        if let Err(e) = sqlx::query(&stmt).execute(db).await {
            let msg = e.to_string();
            let is_alter = stmt.to_uppercase().starts_with("ALTER TABLE");
            let is_dup = msg.contains("duplicate column name") || msg.contains("already exists");
            if is_alter && is_dup {
                // Safe to ignore — column already exists from a previous run
                continue;
            }
            return Err(anyhow::anyhow!("Migration {} failed on:\n{}\nError: {}", label, stmt, e));
        }
    }
    Ok(())
}
