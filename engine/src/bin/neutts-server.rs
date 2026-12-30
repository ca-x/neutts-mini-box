#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let addr = std::env::var("NEUTTS_BIND")
        .or_else(|_| std::env::var("NETTS_BIND"))
        .unwrap_or_else(|_| "127.0.0.1:8787".into())
        .parse()?;
    neutts_engine::http::run(
        addr,
        std::env::var("NEUTTS_API_KEY")
            .or_else(|_| std::env::var("NETTS_API_KEY"))
            .unwrap_or_default(),
    )
    .await
}
