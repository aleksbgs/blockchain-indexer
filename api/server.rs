use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use std::net::SocketAddr;
use tower_http::cors::CorsLayer;
use tracing::info;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
}

pub async fn start_server(pool: PgPool, port: u16) -> anyhow::Result<()> {
    let state = AppState { pool };

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/blocks", get(list_blocks))
        .route("/blocks/:number", get(get_block))
        .route("/transactions", get(list_transactions))
        .route("/transactions/:hash", get(get_transaction))
        .route("/addresses/:address/transactions", get(get_address_transactions))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    info!(%addr, "API server listening");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

// ── helpers ────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Pagination {
    page: Option<i64>,
    limit: Option<i64>,
}

impl Pagination {
    fn offset_limit(&self) -> (i64, i64) {
        let page = self.page.unwrap_or(1).max(1);
        let limit = self.limit.unwrap_or(20).clamp(1, 100);
        ((page - 1) * limit, limit)
    }
}

fn db_err(e: sqlx::Error) -> (axum::http::StatusCode, String) {
    (axum::http::StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

// ── response types ──────────────────────────────────────────────────────────

#[derive(Serialize, FromRow)]
struct BlockRow {
    number: i64,
    hash: String,
    parent_hash: String,
    timestamp: DateTime<Utc>,
    miner: String,
    gas_used: String,
    gas_limit: String,
    base_fee_per_gas: Option<String>,
    transaction_count: i32,
}

#[derive(Serialize, FromRow)]
struct TransactionRow {
    hash: String,
    block_number: i64,
    from_address: String,
    to_address: Option<String>,
    value: String,
    gas: String,
    gas_price: Option<String>,
    max_fee_per_gas: Option<String>,
    max_priority_fee_per_gas: Option<String>,
    nonce: i64,
    transaction_index: i32,
    is_contract_creation: bool,
}

// ── handlers ────────────────────────────────────────────────────────────────

async fn health_check() -> impl IntoResponse {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn list_blocks(
    State(state): State<AppState>,
    Query(params): Query<Pagination>,
) -> impl IntoResponse {
    let (offset, limit) = params.offset_limit();

    let result = sqlx::query_as::<_, BlockRow>(
        r#"
        SELECT number, hash, parent_hash, timestamp, miner,
               gas_used, gas_limit, base_fee_per_gas, transaction_count
        FROM blocks
        ORDER BY number DESC
        LIMIT $1 OFFSET $2
        "#,
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await;

    match result {
        Ok(rows) => Json(serde_json::json!({ "data": rows })).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

async fn get_block(
    State(state): State<AppState>,
    Path(number): Path<i64>,
) -> impl IntoResponse {
    let result = sqlx::query_as::<_, BlockRow>(
        r#"
        SELECT number, hash, parent_hash, timestamp, miner,
               gas_used, gas_limit, base_fee_per_gas, transaction_count
        FROM blocks WHERE number = $1
        "#,
    )
    .bind(number)
    .fetch_optional(&state.pool)
    .await;

    match result {
        Ok(Some(row)) => Json(row).into_response(),
        Ok(None) => (axum::http::StatusCode::NOT_FOUND, "Block not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

async fn list_transactions(
    State(state): State<AppState>,
    Query(params): Query<Pagination>,
) -> impl IntoResponse {
    let (offset, limit) = params.offset_limit();

    let result = sqlx::query_as::<_, TransactionRow>(
        r#"
        SELECT hash, block_number, from_address, to_address, value, gas, gas_price,
               max_fee_per_gas, max_priority_fee_per_gas, nonce,
               transaction_index, is_contract_creation
        FROM transactions
        ORDER BY block_number DESC, transaction_index ASC
        LIMIT $1 OFFSET $2
        "#,
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await;

    match result {
        Ok(rows) => Json(serde_json::json!({ "data": rows })).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

async fn get_transaction(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> impl IntoResponse {
    let result = sqlx::query_as::<_, TransactionRow>(
        r#"
        SELECT hash, block_number, from_address, to_address, value, gas, gas_price,
               max_fee_per_gas, max_priority_fee_per_gas, nonce,
               transaction_index, is_contract_creation
        FROM transactions WHERE hash = $1
        "#,
    )
    .bind(hash)
    .fetch_optional(&state.pool)
    .await;

    match result {
        Ok(Some(row)) => Json(row).into_response(),
        Ok(None) => (axum::http::StatusCode::NOT_FOUND, "Transaction not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

async fn get_address_transactions(
    State(state): State<AppState>,
    Path(address): Path<String>,
    Query(params): Query<Pagination>,
) -> impl IntoResponse {
    let (offset, limit) = params.offset_limit();

    let result = sqlx::query_as::<_, TransactionRow>(
        r#"
        SELECT hash, block_number, from_address, to_address, value, gas, gas_price,
               max_fee_per_gas, max_priority_fee_per_gas, nonce,
               transaction_index, is_contract_creation
        FROM transactions
        WHERE from_address = $1 OR to_address = $1
        ORDER BY block_number DESC, transaction_index ASC
        LIMIT $2 OFFSET $3
        "#,
    )
    .bind(&address)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.pool)
    .await;

    match result {
        Ok(rows) => Json(serde_json::json!({ "address": address, "data": rows })).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn paginate(page: Option<i64>, limit: Option<i64>) -> (i64, i64) {
        Pagination { page, limit }.offset_limit()
    }

    // ── Pagination::offset_limit ──────────────────────────────────────────────

    #[test]
    fn test_pagination_defaults() {
        let (offset, limit) = paginate(None, None);
        assert_eq!(offset, 0);  // page 1 → offset 0
        assert_eq!(limit, 20);  // default limit
    }

    #[test]
    fn test_pagination_page_2() {
        let (offset, limit) = paginate(Some(2), None);
        assert_eq!(offset, 20); // (2-1)*20
        assert_eq!(limit, 20);
    }

    #[test]
    fn test_pagination_page_3_custom_limit() {
        let (offset, limit) = paginate(Some(3), Some(10));
        assert_eq!(offset, 20); // (3-1)*10
        assert_eq!(limit, 10);
    }

    #[test]
    fn test_pagination_page_0_clamped_to_1() {
        let (offset, _) = paginate(Some(0), None);
        assert_eq!(offset, 0, "page 0 must be clamped to 1 → offset 0");
    }

    #[test]
    fn test_pagination_negative_page_clamped_to_1() {
        let (offset, _) = paginate(Some(-5), None);
        assert_eq!(offset, 0);
    }

    #[test]
    fn test_pagination_limit_clamped_to_100() {
        let (_, limit) = paginate(None, Some(999));
        assert_eq!(limit, 100);
    }

    #[test]
    fn test_pagination_limit_min_clamped_to_1() {
        let (_, limit) = paginate(None, Some(0));
        assert_eq!(limit, 1);
    }

    #[test]
    fn test_pagination_limit_negative_clamped_to_1() {
        let (_, limit) = paginate(None, Some(-10));
        assert_eq!(limit, 1);
    }

    #[test]
    fn test_pagination_exact_limit_100() {
        let (_, limit) = paginate(None, Some(100));
        assert_eq!(limit, 100);
    }

    #[test]
    fn test_pagination_large_page() {
        let (offset, limit) = paginate(Some(100), Some(50));
        assert_eq!(offset, 99 * 50);
        assert_eq!(limit, 50);
    }
}
