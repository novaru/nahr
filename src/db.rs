use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};

pub async fn connect(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await?;

    // SQLite performance & correctness settings
    sqlx::query("PRAGMA journal_mode=WAL;")
        .execute(&pool)
        .await?;

    sqlx::query("PRAGMA foreign_keys=ON;")
        .execute(&pool)
        .await?;

    // Run any pending migrations automatically on startup
    sqlx::migrate!("./migrations").run(&pool).await?;

    Ok(pool)
}
