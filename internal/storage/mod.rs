use crate::parser::{ParsedBlock, ParsedTransaction};
use anyhow::Result;
use sqlx::{postgres::PgPoolOptions, PgPool};
use tracing::info;

#[derive(Clone)]
pub struct Storage {
    pool: PgPool,
}

impl Storage {
    pub async fn new(database_url: &str) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .connect(database_url)
            .await?;

        info!("Connected to PostgreSQL");
        Ok(Self { pool })
    }

    pub async fn run_migrations(&self) -> Result<()> {
        sqlx::migrate!("./migrations").run(&self.pool).await?;
        info!("Migrations applied");
        Ok(())
    }

    pub fn get_pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn get_latest_indexed_block(&self) -> Result<Option<i64>> {
        let row = sqlx::query_scalar("SELECT MAX(number) FROM blocks")
            .fetch_one(&self.pool)
            .await?;
        Ok(row)
    }

    pub async fn block_exists(&self, block_number: i64) -> Result<bool> {
        let count: Option<i64> =
            sqlx::query_scalar("SELECT COUNT(*) FROM blocks WHERE number = $1")
                .bind(block_number)
                .fetch_one(&self.pool)
                .await?;
        Ok(count.unwrap_or(0) > 0)
    }

    pub async fn insert_block(&self, block: &ParsedBlock) -> Result<()> {
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            r#"
            INSERT INTO blocks
                (number, hash, parent_hash, timestamp, miner, gas_used, gas_limit,
                 base_fee_per_gas, transaction_count)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            ON CONFLICT (number) DO NOTHING
            "#,
        )
        .bind(block.number)
        .bind(&block.hash)
        .bind(&block.parent_hash)
        .bind(block.timestamp)
        .bind(&block.miner)
        .bind(&block.gas_used)
        .bind(&block.gas_limit)
        .bind(&block.base_fee_per_gas)
        .bind(block.transaction_count)
        .execute(&mut *tx)
        .await?;

        for transaction in &block.transactions {
            insert_transaction(&mut tx, transaction).await?;
        }

        tx.commit().await?;
        Ok(())
    }
}

async fn insert_transaction(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &ParsedTransaction,
) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO transactions
            (hash, block_number, from_address, to_address, value, gas, gas_price,
             max_fee_per_gas, max_priority_fee_per_gas, nonce, input,
             transaction_index, is_contract_creation)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
        ON CONFLICT (hash) DO NOTHING
        "#,
    )
    .bind(&t.hash)
    .bind(t.block_number)
    .bind(&t.from_address)
    .bind(&t.to_address)
    .bind(&t.value)
    .bind(&t.gas)
    .bind(&t.gas_price)
    .bind(&t.max_fee_per_gas)
    .bind(&t.max_priority_fee_per_gas)
    .bind(t.nonce)
    .bind(&t.input)
    .bind(t.transaction_index)
    .bind(t.is_contract_creation)
    .execute(&mut **tx)
    .await?;

    Ok(())
}
