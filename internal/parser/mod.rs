use chrono::{DateTime, Utc};
use ethers::types::{Block, Transaction};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedBlock {
    pub number: i64,
    pub hash: String,
    pub parent_hash: String,
    pub timestamp: DateTime<Utc>,
    pub miner: String,
    pub gas_used: String,
    pub gas_limit: String,
    pub base_fee_per_gas: Option<String>,
    pub transaction_count: i32,
    pub transactions: Vec<ParsedTransaction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedTransaction {
    pub hash: String,
    pub block_number: i64,
    pub from_address: String,
    pub to_address: Option<String>,
    pub value: String,
    pub gas: String,
    pub gas_price: Option<String>,
    pub max_fee_per_gas: Option<String>,
    pub max_priority_fee_per_gas: Option<String>,
    pub nonce: i64,
    pub input: String,
    pub transaction_index: i32,
    pub is_contract_creation: bool,
}

pub fn parse_block(block: Block<Transaction>) -> Option<ParsedBlock> {
    let number = block.number?.as_u64() as i64;

    let transactions: Vec<ParsedTransaction> = block
        .transactions
        .iter()
        .enumerate()
        .map(|(idx, tx)| parse_transaction(tx, number, idx as i32))
        .collect();

    let timestamp = DateTime::from_timestamp(block.timestamp.as_u64() as i64, 0)
        .unwrap_or_default();

    Some(ParsedBlock {
        number,
        hash: format!("{:?}", block.hash?),
        parent_hash: format!("{:?}", block.parent_hash),
        timestamp,
        miner: format!("{:?}", block.author.unwrap_or_default()),
        gas_used: block.gas_used.to_string(),
        gas_limit: block.gas_limit.to_string(),
        base_fee_per_gas: block.base_fee_per_gas.map(|f| f.to_string()),
        transaction_count: transactions.len() as i32,
        transactions,
    })
}

fn parse_transaction(tx: &Transaction, block_number: i64, index: i32) -> ParsedTransaction {
    ParsedTransaction {
        hash: format!("{:?}", tx.hash),
        block_number,
        from_address: format!("{:?}", tx.from),
        to_address: tx.to.map(|addr| format!("{:?}", addr)),
        value: tx.value.to_string(),
        gas: tx.gas.to_string(),
        gas_price: tx.gas_price.map(|p| p.to_string()),
        max_fee_per_gas: tx.max_fee_per_gas.map(|f| f.to_string()),
        max_priority_fee_per_gas: tx.max_priority_fee_per_gas.map(|f| f.to_string()),
        nonce: tx.nonce.as_u64() as i64,
        input: tx.input.to_string(),
        transaction_index: index,
        is_contract_creation: tx.to.is_none(),
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use ethers::types::{Address, Bytes, H256, U256, U64};

    fn make_tx(to: Option<Address>) -> Transaction {
        Transaction {
            hash: H256::from_low_u64_be(1),
            from: Address::from_low_u64_be(2),
            to,
            value: U256::from(1_000_000_000_000_000_000u64), // 1 ETH in wei
            gas: U256::from(21_000u64),
            gas_price: Some(U256::from(20_000_000_000u64)),
            nonce: U256::from(42u64),
            input: Bytes::default(),
            ..Default::default()
        }
    }

    fn make_block(number: Option<U64>, txs: Vec<Transaction>) -> Block<Transaction> {
        Block {
            number,
            hash: Some(H256::from_low_u64_be(100)),
            parent_hash: H256::from_low_u64_be(99),
            timestamp: U256::from(1_700_000_000u64),
            author: Some(Address::from_low_u64_be(10)),
            gas_used: U256::from(1_000_000u64),
            gas_limit: U256::from(30_000_000u64),
            base_fee_per_gas: Some(U256::from(10_000_000_000u64)),
            transactions: txs,
            ..Default::default()
        }
    }

    // ── parse_block ───────────────────────────────────────────────────────────

    #[test]
    fn test_parse_block_correct_number() {
        let parsed = parse_block(make_block(Some(U64::from(1000)), vec![])).unwrap();
        assert_eq!(parsed.number, 1000);
    }

    #[test]
    fn test_parse_block_missing_number_returns_none() {
        assert!(parse_block(make_block(None, vec![])).is_none());
    }

    #[test]
    fn test_parse_block_missing_hash_returns_none() {
        let mut block = make_block(Some(U64::from(1)), vec![]);
        block.hash = None;
        assert!(parse_block(block).is_none());
    }

    #[test]
    fn test_parse_block_gas_fields() {
        let parsed = parse_block(make_block(Some(U64::from(1)), vec![])).unwrap();
        assert_eq!(parsed.gas_used, "1000000");
        assert_eq!(parsed.gas_limit, "30000000");
    }

    #[test]
    fn test_parse_block_with_base_fee() {
        let parsed = parse_block(make_block(Some(U64::from(1)), vec![])).unwrap();
        assert_eq!(parsed.base_fee_per_gas.as_deref(), Some("10000000000"));
    }

    #[test]
    fn test_parse_block_without_base_fee() {
        let mut block = make_block(Some(U64::from(1)), vec![]);
        block.base_fee_per_gas = None;
        assert!(parse_block(block).unwrap().base_fee_per_gas.is_none());
    }

    #[test]
    fn test_parse_block_timestamp_conversion() {
        let parsed = parse_block(make_block(Some(U64::from(1)), vec![])).unwrap();
        assert_eq!(parsed.timestamp.timestamp(), 1_700_000_000);
    }

    #[test]
    fn test_parse_block_transaction_count_matches_vec() {
        let txs = vec![make_tx(None), make_tx(None), make_tx(None)];
        let parsed = parse_block(make_block(Some(U64::from(1)), txs)).unwrap();
        assert_eq!(parsed.transaction_count, 3);
        assert_eq!(parsed.transactions.len(), 3);
    }

    #[test]
    fn test_parse_block_empty() {
        let parsed = parse_block(make_block(Some(U64::from(1)), vec![])).unwrap();
        assert_eq!(parsed.transaction_count, 0);
        assert!(parsed.transactions.is_empty());
    }

    // ── parse_transaction ─────────────────────────────────────────────────────

    #[test]
    fn test_parse_transaction_regular_transfer() {
        let txs = vec![make_tx(Some(Address::from_low_u64_be(99)))];
        let tx = &parse_block(make_block(Some(U64::from(1)), txs)).unwrap().transactions[0];
        assert!(!tx.is_contract_creation);
        assert!(tx.to_address.is_some());
    }

    #[test]
    fn test_parse_transaction_contract_creation() {
        let txs = vec![make_tx(None)];
        let tx = &parse_block(make_block(Some(U64::from(1)), txs)).unwrap().transactions[0];
        assert!(tx.is_contract_creation);
        assert!(tx.to_address.is_none());
    }

    #[test]
    fn test_parse_transaction_indices_are_sequential() {
        let txs = vec![make_tx(None), make_tx(None), make_tx(None)];
        let parsed = parse_block(make_block(Some(U64::from(1)), txs)).unwrap();
        assert_eq!(parsed.transactions[0].transaction_index, 0);
        assert_eq!(parsed.transactions[1].transaction_index, 1);
        assert_eq!(parsed.transactions[2].transaction_index, 2);
    }

    #[test]
    fn test_parse_transaction_block_number_propagated() {
        let txs = vec![make_tx(None)];
        let parsed = parse_block(make_block(Some(U64::from(12345)), txs)).unwrap();
        assert_eq!(parsed.transactions[0].block_number, 12345);
    }

    #[test]
    fn test_parse_transaction_value_wei() {
        let txs = vec![make_tx(Some(Address::from_low_u64_be(5)))];
        let tx = &parse_block(make_block(Some(U64::from(1)), txs)).unwrap().transactions[0];
        assert_eq!(tx.value, "1000000000000000000");
    }

    #[test]
    fn test_parse_transaction_nonce() {
        let txs = vec![make_tx(Some(Address::from_low_u64_be(5)))];
        let tx = &parse_block(make_block(Some(U64::from(1)), txs)).unwrap().transactions[0];
        assert_eq!(tx.nonce, 42);
    }

    #[test]
    fn test_parse_transaction_eip1559_fields_absent_by_default() {
        let txs = vec![make_tx(None)];
        let tx = &parse_block(make_block(Some(U64::from(1)), txs)).unwrap().transactions[0];
        assert!(tx.max_fee_per_gas.is_none());
        assert!(tx.max_priority_fee_per_gas.is_none());
    }

    #[test]
    fn test_parse_transaction_eip1559_fields_present() {
        let mut tx = make_tx(Some(Address::from_low_u64_be(5)));
        tx.max_fee_per_gas = Some(U256::from(50_000_000_000u64));
        tx.max_priority_fee_per_gas = Some(U256::from(2_000_000_000u64));

        let ptx =
            &parse_block(make_block(Some(U64::from(1)), vec![tx])).unwrap().transactions[0];
        assert_eq!(ptx.max_fee_per_gas.as_deref(), Some("50000000000"));
        assert_eq!(ptx.max_priority_fee_per_gas.as_deref(), Some("2000000000"));
    }

    #[test]
    fn test_parse_block_mixed_contract_and_transfer() {
        let txs = vec![
            make_tx(Some(Address::from_low_u64_be(5))), // transfer
            make_tx(None),                               // contract creation
        ];
        let parsed = parse_block(make_block(Some(U64::from(1)), txs)).unwrap();
        assert!(!parsed.transactions[0].is_contract_creation);
        assert!(parsed.transactions[1].is_contract_creation);
    }
}
