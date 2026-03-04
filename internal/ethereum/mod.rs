use anyhow::Result;
use ethers::providers::{Http, Middleware, Provider};
use ethers::types::{Block, Transaction};
use std::sync::Arc;
use tracing::info;

#[derive(Clone)]
pub struct EthereumClient {
    provider: Arc<Provider<Http>>,
}

impl EthereumClient {
    pub async fn new(rpc_url: &str) -> Result<Self> {
        let provider = Provider::<Http>::try_from(rpc_url)?;
        let client = Self {
            provider: Arc::new(provider),
        };

        let chain_id = client.provider.get_chainid().await?;
        info!(chain_id = %chain_id, "Connected to Ethereum node");

        Ok(client)
    }

    pub async fn get_latest_block_number(&self) -> Result<u64> {
        Ok(self.provider.get_block_number().await?.as_u64())
    }

    pub async fn get_block_with_txs(&self, block_number: u64) -> Result<Option<Block<Transaction>>> {
        Ok(self.provider.get_block_with_txs(block_number).await?)
    }
}
