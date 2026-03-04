use crate::{
    config::Config,
    ethereum::EthereumClient,
    parser::{self, ParsedBlock},
    storage::Storage,
};
use anyhow::Result;
use async_trait::async_trait;
use ethers::types::{Block, Transaction};
use std::time::Duration;
use tokio::time::sleep;
use tracing::{error, info, warn};

// ── Traits ────────────────────────────────────────────────────────────────────

#[async_trait]
pub trait EthereumProvider: Send + Sync {
    async fn get_latest_block_number(&self) -> Result<u64>;
    async fn get_block_with_txs(&self, block_number: u64) -> Result<Option<Block<Transaction>>>;
}

#[async_trait]
pub trait BlockStore: Send + Sync {
    async fn get_latest_indexed_block(&self) -> Result<Option<i64>>;
    async fn block_exists(&self, block_number: i64) -> Result<bool>;
    async fn insert_block(&self, block: &ParsedBlock) -> Result<()>;
}

// ── Concrete implementations ──────────────────────────────────────────────────

#[async_trait]
impl EthereumProvider for EthereumClient {
    async fn get_latest_block_number(&self) -> Result<u64> {
        EthereumClient::get_latest_block_number(self).await
    }
    async fn get_block_with_txs(&self, block_number: u64) -> Result<Option<Block<Transaction>>> {
        EthereumClient::get_block_with_txs(self, block_number).await
    }
}

#[async_trait]
impl BlockStore for Storage {
    async fn get_latest_indexed_block(&self) -> Result<Option<i64>> {
        Storage::get_latest_indexed_block(self).await
    }
    async fn block_exists(&self, block_number: i64) -> Result<bool> {
        Storage::block_exists(self, block_number).await
    }
    async fn insert_block(&self, block: &ParsedBlock) -> Result<()> {
        Storage::insert_block(self, block).await
    }
}

// ── IndexerService ────────────────────────────────────────────────────────────

pub struct IndexerService<E, S> {
    client: E,
    storage: S,
    config: Config,
}

impl<E: EthereumProvider, S: BlockStore> IndexerService<E, S> {
    pub fn new(client: E, storage: S, config: Config) -> Self {
        Self { client, storage, config }
    }

    pub async fn run(&self) -> Result<()> {
        info!("Starting indexer service");

        // Retry until the Ethereum node is reachable (common in Docker Compose startup).
        let start_block = loop {
            match self.determine_start_block().await {
                Ok(b) => break b,
                Err(e) => {
                    error!(error = %e, "Failed to determine start block, retrying in 5s");
                    sleep(Duration::from_secs(5)).await;
                }
            }
        };
        info!(block = start_block, "Beginning indexing from block");

        let mut current_block = start_block;

        loop {
            match self.index_block(current_block).await {
                Ok(true) => {
                    current_block += 1;
                }
                Ok(false) => {
                    sleep(Duration::from_secs(self.config.poll_interval_secs)).await;
                }
                Err(e) => {
                    error!(block = current_block, error = %e, "Failed to index block");
                    sleep(Duration::from_secs(5)).await;
                }
            }
        }
    }

    async fn determine_start_block(&self) -> Result<u64> {
        if let Some(start) = self.config.start_block {
            return Ok(start);
        }

        if let Some(latest_db) = self.storage.get_latest_indexed_block().await? {
            return Ok((latest_db + 1) as u64);
        }

        let latest = self.client.get_latest_block_number().await?;
        Ok(latest.saturating_sub(100))
    }

    async fn index_block(&self, block_number: u64) -> Result<bool> {
        let chain_tip = self.client.get_latest_block_number().await?;

        if block_number > chain_tip {
            info!(block = block_number, tip = chain_tip, "Waiting for block");
            return Ok(false);
        }

        if self.storage.block_exists(block_number as i64).await? {
            return Ok(true);
        }

        match self.client.get_block_with_txs(block_number).await? {
            None => {
                warn!(block = block_number, "Block not found on node");
                Ok(true)
            }
            Some(raw_block) => {
                let tx_count = raw_block.transactions.len();
                if let Some(parsed) = parser::parse_block(raw_block) {
                    self.storage.insert_block(&parsed).await?;
                    info!(block = block_number, txs = tx_count, "Block indexed");
                }
                Ok(true)
            }
        }
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use ethers::types::{Address, Block, H256, Transaction, U256, U64};
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;
    use tokio::sync::Mutex;

    // ── Mock implementations ──────────────────────────────────────────────────

    struct MockEthClient {
        block_number: u64,
        blocks: HashMap<u64, Block<Transaction>>,
    }

    #[async_trait]
    impl EthereumProvider for MockEthClient {
        async fn get_latest_block_number(&self) -> Result<u64> {
            Ok(self.block_number)
        }
        async fn get_block_with_txs(&self, block_number: u64) -> Result<Option<Block<Transaction>>> {
            Ok(self.blocks.get(&block_number).cloned())
        }
    }

    struct MockStore {
        latest_block: Option<i64>,
        existing_blocks: HashSet<i64>,
        inserted: Arc<Mutex<Vec<ParsedBlock>>>,
    }

    #[async_trait]
    impl BlockStore for MockStore {
        async fn get_latest_indexed_block(&self) -> Result<Option<i64>> {
            Ok(self.latest_block)
        }
        async fn block_exists(&self, block_number: i64) -> Result<bool> {
            Ok(self.existing_blocks.contains(&block_number))
        }
        async fn insert_block(&self, block: &ParsedBlock) -> Result<()> {
            self.inserted.lock().await.push(block.clone());
            Ok(())
        }
    }

    // ── Test helpers ──────────────────────────────────────────────────────────

    fn make_config(start_block: Option<u64>) -> Config {
        Config {
            rpc_url: "http://localhost:8545".to_string(),
            database_url: "postgres://test".to_string(),
            server_port: 3000,
            start_block,
            poll_interval_secs: 12,
        }
    }

    fn make_client(tip: u64) -> MockEthClient {
        MockEthClient { block_number: tip, blocks: HashMap::new() }
    }

    fn make_store(latest_block: Option<i64>) -> (MockStore, Arc<Mutex<Vec<ParsedBlock>>>) {
        let inserted = Arc::new(Mutex::new(vec![]));
        let store = MockStore {
            latest_block,
            existing_blocks: HashSet::new(),
            inserted: inserted.clone(),
        };
        (store, inserted)
    }

    fn make_eth_block(number: u64) -> Block<Transaction> {
        Block {
            number: Some(U64::from(number)),
            hash: Some(H256::from_low_u64_be(number)),
            parent_hash: H256::from_low_u64_be(number.saturating_sub(1)),
            timestamp: U256::from(1_700_000_000u64 + number),
            author: Some(Address::from_low_u64_be(1)),
            gas_used: U256::from(21_000u64),
            gas_limit: U256::from(30_000_000u64),
            ..Default::default()
        }
    }

    // ── determine_start_block ─────────────────────────────────────────────────

    #[tokio::test]
    async fn test_start_block_uses_explicit_config() {
        let (store, _) = make_store(Some(500));
        let service = IndexerService::new(make_client(1000), store, make_config(Some(99)));

        assert_eq!(service.determine_start_block().await.unwrap(), 99);
    }

    #[tokio::test]
    async fn test_start_block_resumes_from_db() {
        let (store, _) = make_store(Some(500));
        let service = IndexerService::new(make_client(1000), store, make_config(None));

        assert_eq!(service.determine_start_block().await.unwrap(), 501);
    }

    #[tokio::test]
    async fn test_start_block_first_run_100_behind_tip() {
        let (store, _) = make_store(None);
        let service = IndexerService::new(make_client(1000), store, make_config(None));

        assert_eq!(service.determine_start_block().await.unwrap(), 900);
    }

    #[tokio::test]
    async fn test_start_block_near_genesis_no_underflow() {
        let (store, _) = make_store(None);
        let service = IndexerService::new(make_client(50), store, make_config(None));

        assert_eq!(service.determine_start_block().await.unwrap(), 0);
    }

    #[tokio::test]
    async fn test_start_block_explicit_takes_priority_over_db() {
        // Even if DB has block 900, explicit config wins
        let (store, _) = make_store(Some(900));
        let service = IndexerService::new(make_client(1000), store, make_config(Some(42)));

        assert_eq!(service.determine_start_block().await.unwrap(), 42);
    }

    // ── index_block ───────────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_index_block_returns_false_when_ahead_of_tip() {
        let (store, _) = make_store(None);
        let service = IndexerService::new(make_client(100), store, make_config(None));

        assert!(!service.index_block(200).await.unwrap());
    }

    #[tokio::test]
    async fn test_index_block_returns_true_at_exact_tip() {
        let mut client = make_client(500);
        client.blocks.insert(500, make_eth_block(500));
        let (store, inserted) = make_store(None);
        let service = IndexerService::new(client, store, make_config(None));

        assert!(service.index_block(500).await.unwrap());
        assert_eq!(inserted.lock().await.len(), 1);
    }

    #[tokio::test]
    async fn test_index_block_skips_already_indexed() {
        let (mut store, inserted) = make_store(None);
        store.existing_blocks.insert(500);
        let service = IndexerService::new(make_client(1000), store, make_config(None));

        assert!(service.index_block(500).await.unwrap());
        assert!(inserted.lock().await.is_empty(), "no insert for already-indexed block");
    }

    #[tokio::test]
    async fn test_index_block_handles_block_missing_on_node() {
        let (store, inserted) = make_store(None);
        let service = IndexerService::new(make_client(1000), store, make_config(None));

        assert!(service.index_block(500).await.unwrap(), "should still return true");
        assert!(inserted.lock().await.is_empty());
    }

    #[tokio::test]
    async fn test_index_block_inserts_valid_block() {
        let mut client = make_client(1000);
        client.blocks.insert(500, make_eth_block(500));
        let (store, inserted) = make_store(None);
        let service = IndexerService::new(client, store, make_config(None));

        assert!(service.index_block(500).await.unwrap());
        let blocks = inserted.lock().await;
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].number, 500);
    }

    #[tokio::test]
    async fn test_index_block_correct_gas_metadata() {
        let mut client = make_client(1000);
        client.blocks.insert(777, make_eth_block(777));
        let (store, inserted) = make_store(None);
        let service = IndexerService::new(client, store, make_config(None));

        service.index_block(777).await.unwrap();
        let blocks = inserted.lock().await;
        assert_eq!(blocks[0].gas_used, "21000");
        assert_eq!(blocks[0].gas_limit, "30000000");
        assert_eq!(blocks[0].transaction_count, 0);
    }
}
