.PHONY: all build release run test test-verbose lint fmt fmt-check clean \
        db-up db-down db-reset migrate logs docker-build docker-up docker-down docker-logs help

# ── Config ────────────────────────────────────────────────────────────────────

DATABASE_URL ?= postgres://indexer:password@localhost:5432/blockchain_indexer
BINARY       := target/release/indexer

# ── Default ───────────────────────────────────────────────────────────────────

all: build

# ── Build ─────────────────────────────────────────────────────────────────────

## Build debug binary
build:
	cargo build

## Build optimized release binary
release:
	cargo build --release

## Run the indexer locally (requires .env)
run:
	cargo run

## Run release binary directly
run-release: release
	./$(BINARY)

# ── Tests ─────────────────────────────────────────────────────────────────────

## Run all unit tests
test:
	cargo test

## Run tests with output (shows println! and tracing logs)
test-verbose:
	cargo test -- --nocapture

## Run a specific test by name pattern
## Usage: make test-filter FILTER=parse_block
test-filter:
	cargo test $(FILTER)

# ── Code quality ──────────────────────────────────────────────────────────────

## Run clippy linter
lint:
	cargo clippy -- -D warnings

## Format all source files
fmt:
	cargo fmt

## Check formatting without modifying files
fmt-check:
	cargo fmt -- --check

## Run lint + format check
check: fmt-check lint

# ── Database ──────────────────────────────────────────────────────────────────

## Start PostgreSQL container only
db-up:
	docker-compose up -d postgres
	@echo "Waiting for PostgreSQL to be ready..."
	@until docker-compose exec postgres pg_isready -U indexer -d blockchain_indexer > /dev/null 2>&1; do sleep 1; done
	@echo "PostgreSQL is ready."

## Stop and remove PostgreSQL container
db-down:
	docker-compose stop postgres
	docker-compose rm -f postgres

## Wipe and recreate the database volume (destructive)
db-reset:
	docker-compose down -v
	$(MAKE) db-up

## Apply SQL migrations via sqlx-cli
## Install with: cargo install sqlx-cli --no-default-features --features postgres
migrate:
	DATABASE_URL=$(DATABASE_URL) sqlx migrate run --source migrations

## Roll back the last migration
migrate-revert:
	DATABASE_URL=$(DATABASE_URL) sqlx migrate revert --source migrations

# ── Docker Compose ────────────────────────────────────────────────────────────

## Build Docker image
docker-build:
	docker-compose build

## Start all services (postgres + indexer)
docker-up:
	docker-compose up -d

## Stop all services
docker-down:
	docker-compose down

## Follow logs for all services
docker-logs:
	docker-compose logs -f

## Follow logs for the indexer service only
logs:
	docker-compose logs -f indexer

# ── Setup ─────────────────────────────────────────────────────────────────────

## First-time setup: copy .env.example → .env
setup:
	@if [ ! -f .env ]; then \
		cp .env.example .env; \
		echo ".env created — set ETH_RPC_URL before running."; \
	else \
		echo ".env already exists, skipping."; \
	fi

# ── Cleanup ───────────────────────────────────────────────────────────────────

## Remove build artifacts
clean:
	cargo clean

## Remove build artifacts and stop all Docker services
clean-all: clean docker-down

# ── Help ──────────────────────────────────────────────────────────────────────

## Show this help
help:
	@echo ""
	@echo "Usage: make <target>"
	@echo ""
	@echo "Targets:"
	@grep -E '^## ' Makefile | sed 's/## /  /' | \
		paste - <(grep -E '^[a-zA-Z_-]+:' Makefile | grep -v '^#' | sed 's/:.*//')  | \
		awk -F'\t' '{printf "  %-20s %s\n", $$2, $$1}'
	@echo ""
