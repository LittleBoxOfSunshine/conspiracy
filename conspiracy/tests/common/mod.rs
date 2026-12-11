use std::{
    collections::HashMap,
    fs::File,
    io::{Seek, SeekFrom, Write},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

use conspiracy::config::{
    ConfigFetcher, config_struct,
    fetcher::{ConspiracyConfigFetcher, NonZeroDuration},
    full_serde,
};
use conspiracy_theories::config::source::{FetcherResult, SourceEtag, TaggedSource};
use serde::{Deserialize, Serialize};

pub const POLL_INTERVAL: NonZeroDuration = NonZeroDuration::new(Duration::from_millis(5)).unwrap();

config_struct! {
    #[full_serde]
    pub struct Settings {
        #[conspiracy(restart)]
        pub port: u16,
        pub server: #[full_serde] pub struct Server {
            pub host: String,
            pub timeout: u64,
        },
        pub workers: Vec<Worker>,
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Worker {
    pub name: String,
    pub enabled: bool,
}

#[cfg(feature = "serde_json")]
impl TryFrom<serde_json::Value> for Settings {
    type Error = serde_json::Error;

    fn try_from(value: serde_json::Value) -> Result<Self, Self::Error> {
        serde_json::from_value(value)
    }
}

#[cfg(feature = "toml")]
impl TryFrom<toml::Value> for Settings {
    type Error = toml::de::Error;

    fn try_from(value: toml::Value) -> Result<Self, Self::Error> {
        value.try_into()
    }
}

pub fn write_config(file: &mut File, contents: &str, version: u64) {
    file.set_len(0).unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();
    file.write_all(contents.as_bytes()).unwrap();
    file.flush().unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000 + version))
        .unwrap();
}

pub fn wait_for_snapshot(
    fetcher: &ConspiracyConfigFetcher<Settings>,
    predicate: impl Fn(&Settings) -> bool,
) -> Arc<Settings> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let snapshot = fetcher.latest_snapshot();
        if predicate(&snapshot) {
            return snapshot;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for config update"
        );
        thread::sleep(POLL_INTERVAL.get());
    }
}

type EnvironmentState = (SourceEtag, Arc<HashMap<String, String>>);

#[derive(Clone)]
pub struct EnvironmentSource(Arc<Mutex<EnvironmentState>>);

impl EnvironmentSource {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new((1, Arc::new(HashMap::new())))))
    }

    pub fn set(&self, environment: HashMap<String, String>) {
        let mut state = self.0.lock().unwrap();
        state.0 += 1;
        state.1 = Arc::new(environment);
    }
}

impl TaggedSource<Arc<HashMap<String, String>>> for EnvironmentSource {
    fn is_fresh(&self, etag: SourceEtag) -> bool {
        self.0.lock().unwrap().0 == etag
    }

    fn fetch(&self) -> FetcherResult<(SourceEtag, Arc<HashMap<String, String>>)> {
        Ok(self.0.lock().unwrap().clone())
    }
}
