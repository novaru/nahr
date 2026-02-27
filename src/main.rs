mod db;
mod error;
mod workflow;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv()?;
    let database_url = std::env::var("DATABASE_URL")?;
    let _pool = db::connect(&database_url).await?;
    println!("Database connected and migration applied.");

    Ok(())
}
