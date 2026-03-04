use anyhow::{anyhow, Result};

#[derive(Debug, Clone)]
pub struct Config {
    pub rpc_url: String,
    pub database_url: String,
    pub server_port: u16,
    pub start_block: Option<u64>,
    pub poll_interval_secs: u64,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenvy::dotenv().ok();

        Ok(Config {
            rpc_url: std::env::var("ETH_RPC_URL")
                .unwrap_or_else(|_| "http://localhost:8545".to_string()),
            database_url: std::env::var("DATABASE_URL")
                .map_err(|_| anyhow!("DATABASE_URL must be set"))?,
            server_port: std::env::var("SERVER_PORT")
                .unwrap_or_else(|_| "3000".to_string())
                .parse::<u16>()
                .map_err(|_| anyhow!("SERVER_PORT must be a valid port number"))?,
            start_block: std::env::var("START_BLOCK")
                .ok()
                .and_then(|s| s.parse().ok()),
            poll_interval_secs: std::env::var("POLL_INTERVAL_SECS")
                .unwrap_or_else(|_| "12".to_string())
                .parse::<u64>()
                .unwrap_or(12),
        })
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::sync::Mutex;

    // Serialize env-mutating tests to prevent races between parallel test threads.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn setup(db: &str, extras: &[(&str, &str)]) {
        env::remove_var("ETH_RPC_URL");
        env::remove_var("SERVER_PORT");
        env::remove_var("START_BLOCK");
        env::remove_var("POLL_INTERVAL_SECS");
        env::set_var("DATABASE_URL", db);
        for (k, v) in extras {
            env::set_var(k, v);
        }
    }

    fn teardown() {
        for key in ["DATABASE_URL", "ETH_RPC_URL", "SERVER_PORT", "START_BLOCK", "POLL_INTERVAL_SECS"] {
            env::remove_var(key);
        }
    }

    #[test]
    fn test_missing_database_url_returns_error() {
        let _g = ENV_LOCK.lock().unwrap();
        teardown();
        let err = Config::from_env().unwrap_err().to_string();
        assert!(err.contains("DATABASE_URL"));
    }

    #[test]
    fn test_default_rpc_url() {
        let _g = ENV_LOCK.lock().unwrap();
        setup("postgres://test", &[]);
        let cfg = Config::from_env().unwrap();
        assert_eq!(cfg.rpc_url, "http://localhost:8545");
        teardown();
    }

    #[test]
    fn test_default_server_port_is_3000() {
        let _g = ENV_LOCK.lock().unwrap();
        setup("postgres://test", &[]);
        assert_eq!(Config::from_env().unwrap().server_port, 3000);
        teardown();
    }

    #[test]
    fn test_default_poll_interval_is_12() {
        let _g = ENV_LOCK.lock().unwrap();
        setup("postgres://test", &[]);
        assert_eq!(Config::from_env().unwrap().poll_interval_secs, 12);
        teardown();
    }

    #[test]
    fn test_start_block_absent_by_default() {
        let _g = ENV_LOCK.lock().unwrap();
        setup("postgres://test", &[]);
        assert!(Config::from_env().unwrap().start_block.is_none());
        teardown();
    }

    #[test]
    fn test_all_custom_values() {
        let _g = ENV_LOCK.lock().unwrap();
        setup(
            "postgres://user:pass@host/db",
            &[
                ("ETH_RPC_URL", "https://mainnet.infura.io/v3/KEY"),
                ("SERVER_PORT", "8080"),
                ("START_BLOCK", "18000000"),
                ("POLL_INTERVAL_SECS", "6"),
            ],
        );
        let cfg = Config::from_env().unwrap();
        assert_eq!(cfg.rpc_url, "https://mainnet.infura.io/v3/KEY");
        assert_eq!(cfg.database_url, "postgres://user:pass@host/db");
        assert_eq!(cfg.server_port, 8080);
        assert_eq!(cfg.start_block, Some(18_000_000));
        assert_eq!(cfg.poll_interval_secs, 6);
        teardown();
    }

    #[test]
    fn test_invalid_port_returns_error() {
        let _g = ENV_LOCK.lock().unwrap();
        setup("postgres://test", &[("SERVER_PORT", "not_a_port")]);
        assert!(Config::from_env().is_err());
        teardown();
    }

    #[test]
    fn test_port_overflow_returns_error() {
        let _g = ENV_LOCK.lock().unwrap();
        setup("postgres://test", &[("SERVER_PORT", "65536")]);
        assert!(Config::from_env().is_err());
        teardown();
    }

    #[test]
    fn test_port_max_boundary() {
        let _g = ENV_LOCK.lock().unwrap();
        setup("postgres://test", &[("SERVER_PORT", "65535")]);
        assert_eq!(Config::from_env().unwrap().server_port, 65535);
        teardown();
    }

    #[test]
    fn test_invalid_start_block_becomes_none() {
        let _g = ENV_LOCK.lock().unwrap();
        setup("postgres://test", &[("START_BLOCK", "not_a_number")]);
        assert!(Config::from_env().unwrap().start_block.is_none());
        teardown();
    }

    #[test]
    fn test_invalid_poll_interval_falls_back_to_12() {
        let _g = ENV_LOCK.lock().unwrap();
        setup("postgres://test", &[("POLL_INTERVAL_SECS", "bad")]);
        assert_eq!(Config::from_env().unwrap().poll_interval_secs, 12);
        teardown();
    }
}
