CREATE TABLE IF NOT EXISTS blocks (
    number              BIGINT      PRIMARY KEY,
    hash                VARCHAR(66) NOT NULL UNIQUE,
    parent_hash         VARCHAR(66) NOT NULL,
    timestamp           TIMESTAMPTZ NOT NULL,
    miner               VARCHAR(42) NOT NULL,
    gas_used            VARCHAR(78) NOT NULL,
    gas_limit           VARCHAR(78) NOT NULL,
    base_fee_per_gas    VARCHAR(78),
    transaction_count   INTEGER     NOT NULL DEFAULT 0,
    indexed_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS transactions (
    hash                        VARCHAR(66)  PRIMARY KEY,
    block_number                BIGINT       NOT NULL REFERENCES blocks(number) ON DELETE CASCADE,
    from_address                VARCHAR(42)  NOT NULL,
    to_address                  VARCHAR(42),
    value                       VARCHAR(78)  NOT NULL,
    gas                         VARCHAR(78)  NOT NULL,
    gas_price                   VARCHAR(78),
    max_fee_per_gas             VARCHAR(78),
    max_priority_fee_per_gas    VARCHAR(78),
    nonce                       BIGINT       NOT NULL,
    input                       TEXT         NOT NULL,
    transaction_index           INTEGER      NOT NULL,
    is_contract_creation        BOOLEAN      NOT NULL DEFAULT FALSE,
    indexed_at                  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_transactions_block_number  ON transactions(block_number);
CREATE INDEX IF NOT EXISTS idx_transactions_from_address  ON transactions(from_address);
CREATE INDEX IF NOT EXISTS idx_transactions_to_address    ON transactions(to_address);
CREATE INDEX IF NOT EXISTS idx_blocks_timestamp           ON blocks(timestamp);
