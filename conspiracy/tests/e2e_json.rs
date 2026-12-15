#![cfg(all(feature = "cfg_flights", feature = "serde_json"))]

mod common;

use std::{collections::HashMap, sync::mpsc, time::Duration};

use common::*;
use conspiracy::{
    config::{
        ConfigFetcher,
        fetcher::ConspiracyConfigFetcherBuilder,
        source::{disk_source::DiskSource, static_source::StaticCacheSource},
    },
    flight::{FlattenError, cargo_like::CargoLikeEvaluator, flatten},
};
use serde_json::{Value, json};

const BASE: &str = r#"{
    "port": 80,
    "server": {
        "host": "base",
        "timeout": 10,
        "cfg(prod)": {"timeout": 20}
    },
    "workers": [{"name": "one", "enabled": false, "cfg(prod)": {"enabled": true}}],
    "cfg(prod)": {"cfg(region = \"west\")": {"port": 443}}
}"#;

#[test]
fn one_shot_matches_fetcher_values_and_errors() {
    let environment = HashMap::from([
        ("prod".into(), String::new()),
        ("region".into(), "west".into()),
    ]);
    let evaluator = CargoLikeEvaluator::default();
    let mut config: Value = serde_json::from_str(BASE).unwrap();
    config["cfg(region = \"west\")"] = json!({"workers": [{"name": "one", "enabled": true}]});
    let resolved = flatten(config.clone(), &environment, &evaluator).unwrap();
    assert_eq!(
        resolved,
        json!({
            "port": 443,
            "server": {"host": "base", "timeout": 20},
            "workers": [{"name": "one", "enabled": true}]
        })
    );
    let fetcher = ConspiracyConfigFetcherBuilder::new(Box::new(StaticCacheSource::new(config)))
        .static_environment(environment.clone(), CargoLikeEvaluator::default())
        .build::<Settings>(POLL_INTERVAL)
        .unwrap();
    assert_eq!(
        resolved,
        serde_json::to_value(&*fetcher.latest_snapshot()).unwrap()
    );

    for (config, overlap) in [
        (
            json!({"cfg(prod)": {"port": 443}, "cfg(not(missing))": {"port": 8443}}),
            true,
        ),
        (json!({"nested": {"cfg(not())": {}}}), false),
    ] {
        let error = flatten(config.clone(), &environment, &evaluator).unwrap_err();
        let result = ConspiracyConfigFetcherBuilder::new(Box::new(StaticCacheSource::new(config)))
            .static_environment(environment.clone(), CargoLikeEvaluator::default())
            .build::<Settings>(POLL_INTERVAL);
        let fetcher_error = result.err().expect("invalid flights must fail the build");
        let fetcher_error = fetcher_error
            .downcast_ref::<FlattenError<<CargoLikeEvaluator as conspiracy::flight::Evaluator>::Error>>()
            .expect("fetcher must preserve the flattening error");
        assert_eq!(error.to_string(), fetcher_error.to_string());
        assert_eq!(matches!(error, FlattenError::OverlappingFlights), overlap);
        assert_eq!(
            matches!(fetcher_error, FlattenError::OverlappingFlights),
            overlap
        );
    }
}

#[test]
fn disk_layers_flights_snapshots_and_restart_work_together() {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    write_config(file.as_file_mut(), BASE, 1);
    let (restart_tx, restart_rx) = mpsc::channel();
    let fetcher =
        ConspiracyConfigFetcherBuilder::new(Box::new(DiskSource::new(file.path(), |contents| {
            serde_json::from_str::<Value>(contents)
        })))
        .static_environment(
            HashMap::from([
                ("prod".into(), String::new()),
                ("region".into(), "west".into()),
            ]),
            CargoLikeEvaluator::default(),
        )
        .layer(Box::new(StaticCacheSource::new(json!({
            "server": {"host": "overlay"}
        }))))
        .build_self_restarting::<Settings, _>(POLL_INTERVAL, move || {
            restart_tx.send(()).unwrap();
        })
        .unwrap();

    let original = fetcher.latest_snapshot();
    assert_eq!(original.port, 443);
    assert_eq!(original.server.host, "overlay");
    assert_eq!(original.server.timeout, 20);
    assert!(original.workers[0].enabled);

    write_config(file.as_file_mut(), &BASE.replace("443", "8443"), 2);
    restart_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let updated = wait_for_snapshot(&fetcher, |settings| settings.port == 8443);
    assert_eq!(updated.server.host, "overlay");
    assert_eq!(updated.server.timeout, 20);
    assert_eq!(original.port, 443);
}

#[test]
fn invalid_conditions_and_typed_values_fail_during_build() {
    for config in [json!({"cfg(not())": {}}), json!({"port": "not a number"})] {
        let result = ConspiracyConfigFetcherBuilder::new(Box::new(StaticCacheSource::new(config)))
            .static_environment(HashMap::new(), CargoLikeEvaluator::default())
            .build::<Settings>(POLL_INTERVAL);
        assert!(result.is_err());
    }
}

#[test]
fn changing_environment_reflattens_json() {
    let environment = EnvironmentSource::new();
    let fetcher = ConspiracyConfigFetcherBuilder::new(Box::new(StaticCacheSource::new(
        serde_json::from_str::<Value>(BASE).unwrap(),
    )))
    .environment(Box::new(environment.clone()), CargoLikeEvaluator::default())
    .build::<Settings>(POLL_INTERVAL)
    .unwrap();

    assert_eq!(fetcher.latest_snapshot().port, 80);
    environment.set(HashMap::from([
        ("prod".into(), String::new()),
        ("region".into(), "west".into()),
    ]));
    let updated = wait_for_snapshot(&fetcher, |settings| settings.port == 443);
    assert_eq!(updated.server.timeout, 20);
    assert!(updated.workers[0].enabled);
}
