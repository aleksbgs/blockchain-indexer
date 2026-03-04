# Blockchain Transaction Indexer

A high-performance Ethereum blockchain indexer written in Rust. Streams blocks from an Ethereum node, parses every transaction, persists data to PostgreSQL, and serves it through a REST API.

```
Ethereum node → Indexer → PostgreSQL → REST API
```

## Stack

| Layer | Technology |
|---|---|
| Language | Rust (edition 2021) |
| Ethereum RPC | ethers-rs |
| Database | PostgreSQL 16 |
| ORM / Migrations | sqlx |
| REST API | axum |
| Async runtime | tokio |
| Containerization | Docker + Docker Compose |

## Architecture

```
blockchain-indexer/
├── cmd/indexer/main.rs       # binary — starts indexer + API concurrently
├── internal/
│   ├── config.rs             # env-based configuration
│   ├── ethereum/             # RPC client (block fetching)
│   ├── parser/               # raw block → domain types
│   ├── storage/              # PostgreSQL persistence
│   └── service/              # indexer loop (poll + resume)
├── api/
│   └── server.rs             # axum REST API
├── migrations/               # SQL schema
└── docker-compose.yml
```

## Quick Start

### Prerequisites
- Docker & Docker Compose
- An Ethereum RPC URL ([Infura](https://infura.io), [Alchemy](https://alchemy.com), or a local node)

### Run

```bash
git clone <repo>
cd blockchain-indexer

cp .env.example .env
# Edit .env and set ETH_RPC_URL

docker-compose up
```

The indexer starts syncing from ~100 blocks behind the current chain tip and automatically resumes where it left off on restart.

## API Reference

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/health` | Health check |
| `GET` | `/blocks?page=1&limit=20` | Paginated block list |
| `GET` | `/blocks/:number` | Single block by number |
| `GET` | `/transactions?page=1&limit=20` | Paginated transaction list |
| `GET` | `/transactions/:hash` | Single transaction by hash |
| `GET` | `/addresses/:address/transactions` | All txs for an address |

### Example

```bash
# Latest blocks
curl http://localhost:3000/blocks

# Specific block
curl http://localhost:3000/blocks/21000000

# Address history
curl "http://localhost:3000/addresses/0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045/transactions"
```

## Local Development

```bash
# Start only the database
docker-compose up -d postgres

cp .env.example .env
# Set ETH_RPC_URL and DATABASE_URL in .env

cargo run
```

## Database Schema

### `blocks`
| Column | Type | Notes |
|--------|------|-------|
| `number` | `BIGINT` PK | Block number |
| `hash` | `VARCHAR(66)` | Block hash |
| `timestamp` | `TIMESTAMPTZ` | Block time |
| `miner` | `VARCHAR(42)` | Miner/validator address |
| `gas_used` | `VARCHAR` | Gas consumed |
| `base_fee_per_gas` | `VARCHAR` | EIP-1559 base fee |
| `transaction_count` | `INTEGER` | Number of transactions |

### `transactions`
| Column | Type | Notes |
|--------|------|-------|
| `hash` | `VARCHAR(66)` PK | Transaction hash |
| `block_number` | `BIGINT` FK | Parent block |
| `from_address` | `VARCHAR(42)` | Sender |
| `to_address` | `VARCHAR(42)` | Recipient (null = contract deploy) |
| `value` | `VARCHAR` | ETH value in wei |
| `gas_price` | `VARCHAR` | Legacy gas price |
| `max_fee_per_gas` | `VARCHAR` | EIP-1559 max fee |
| `is_contract_creation` | `BOOLEAN` | True if contract deployment |
