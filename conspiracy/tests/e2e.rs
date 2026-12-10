use crate::wrapper::{AppConfig, Database};
use conspiracy::config::fetcher::ConspiracyConfigFetcherBuilder;
use conspiracy::config::source::disk_source::DiskSource;
use conspiracy::config::source::static_source::StaticSource;

mod wrapper {
    use conspiracy_macros::config_struct;

    config_struct!(
        pub struct AppConfig {
            #[conspiracy(restart)]
            database: pub struct Database {
                ip: String,
                port: u16
            },
            threads: u32,
        }
    );
}

fn base_config() -> AppConfig {
    AppConfig::AppConfig {
        database: Database {},
        threads: 5,
    }
}

/// 1. Load the config, in dev mode
/// 2. Simulate an environment change
/// 3. Observe restart induced + new conditional config applies
fn e2e() {
    StaticSource::new();
    ConspiracyConfigFetcherBuilder::new()
}

#[test]
fn e2e_toml() {}

#[test]
fn e2e_json() {}
