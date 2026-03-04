use anyhow::Result;
use blockchain_indexer::{
    api::start_server,
    config::Config,
    ethereum::EthereumClient,
    service::IndexerService,
    storage::Storage,
};
use tracing::error;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "blockchain_indexer=info,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env()?;

    let storage = Storage::new(&config.database_url).await?;
    storage.run_migrations().await?;

    let eth_client = EthereumClient::new(&config.rpc_url).await?;

    let server_port = config.server_port;
    let api_pool = storage.get_pool().clone();

    let indexer = IndexerService::new(eth_client, storage, config);

    tokio::select! {
        result = indexer.run() => {
            result.inspect_err(|e| error!(error = %e, "Indexer stopped"))?;
        }
        result = start_server(api_pool, server_port) => {
            result.inspect_err(|e| error!(error = %e, "API server stopped"))?;
        }
    }

    Ok(())
}
