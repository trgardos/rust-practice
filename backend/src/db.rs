use sqlx::{sqlite::SqlitePool, sqlite::SqlitePoolOptions};
use std::time::Duration;

pub async fn create_pool() -> Result<SqlitePool, sqlx::Error> {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite:data.db".to_string());

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(3))
        .connect(&database_url)
        .await?;

    Ok(pool)
}

pub async fn run_migrations(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    // Read and execute migrations manually since we're not using sqlx-cli's migrate macro
    let migration_sql = include_str!("../migrations/001_create_users.sql");

    sqlx::query(migration_sql)
        .execute(pool)
        .await?;

    tracing::info!("Database migrations completed successfully");
    Ok(())
}
