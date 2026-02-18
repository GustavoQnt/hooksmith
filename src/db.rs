use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::str::FromStr;

pub async fn init_pool(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .busy_timeout(std::time::Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    run_migrations(&pool).await?;

    Ok(pool)
}

async fn run_migrations(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let migrations = [
        include_str!("../migrations/20260217_000001_create_events.sql"),
        include_str!("../migrations/20260217_000002_create_replay_log.sql"),
        include_str!("../migrations/20260217_000003_enforce_replay_cascade.sql"),
    ];

    for sql in migrations {
        sqlx::raw_sql(sql).execute(pool).await?;
    }

    tracing::info!("Database migrations completed");
    Ok(())
}
