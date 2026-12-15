#[cfg(all(test, feature = "cfg_flights"))]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use crate::flight::{Flattener, cargo_like::CargoLikeEvaluator};

    #[test]
    fn resolves_conditions_exposed_by_promotion_and_inside_arrays() {
        let mut config = json!({
            "cfg(enabled)": {"cfg(not(missing))": {"selected": true}},
            "items": [{"cfg(enabled)": {"selected": true}}]
        });
        Flattener::new(CargoLikeEvaluator::default())
            .flatten(
                &HashMap::from([("enabled".into(), String::new())]),
                &mut config,
            )
            .unwrap();
        assert_eq!(
            config,
            json!({"selected": true, "items": [{"selected": true}]})
        );
    }

    #[test]
    fn overlapping_flights_are_rejected_before_changing_the_table() {
        let mut config = json!({
            "cfg(not(a))": {"first": true},
            "cfg(not(b))": {"first": false}
        });
        let original = config.clone();
        let result =
            Flattener::new(CargoLikeEvaluator::default()).flatten(&HashMap::new(), &mut config);
        assert!(matches!(
            result,
            Err(crate::flight::FlattenError::OverlappingFlights)
        ));
        assert_eq!(config, original);
    }

    #[test]
    fn matching_flights_can_override_independent_keys() {
        let mut config = json!({
            "endpoint": "global",
            "timeout": 5,
            "cfg(region = \"westus\")": {"endpoint": "westus"},
            "cfg(canary)": {"timeout": 10},
            "key": {"cfg(region = \"westus\")": {"value": 1}},
            "key2": {"cfg(region = \"westus\")": {"value": 2}}
        });
        Flattener::new(CargoLikeEvaluator::default())
            .flatten(
                &HashMap::from([
                    ("region".into(), "westus".into()),
                    ("canary".into(), String::new()),
                ]),
                &mut config,
            )
            .unwrap();
        assert_eq!(
            config,
            json!({
                "endpoint": "westus",
                "timeout": 10,
                "key": {"value": 1},
                "key2": {"value": 2}
            })
        );
    }

    #[test]
    fn overlap_checks_use_resolved_nested_keys() {
        let flattener = Flattener::new(CargoLikeEvaluator::default());
        for (second_key, overlaps) in [("first", true), ("second", false)] {
            let mut config = json!({
                "cfg(not(a))": {
                    "cfg(not(missing))": {"first": 1}
                },
                "cfg(not(b))": {
                    "cfg(not(missing))": {second_key: 2}
                }
            });
            let result = flattener.flatten(&HashMap::new(), &mut config);
            if overlaps {
                assert!(matches!(
                    result,
                    Err(crate::flight::FlattenError::OverlappingFlights)
                ));
            } else {
                result.unwrap();
                assert_eq!(config, json!({"first": 1, "second": 2}));
            }
        }
    }

    #[test]
    fn equivalent_matching_predicates_cannot_set_the_same_key() {
        for value in [json!("westus"), json!("other")] {
            let mut config = json!({
                "cfg(region = \"westus\")": {"endpoint": "westus"},
                "cfg(any(region = \"westus\"))": {"endpoint": value}
            });
            assert!(matches!(
                Flattener::new(CargoLikeEvaluator::default()).flatten(
                    &HashMap::from([("region".into(), "westus".into())]),
                    &mut config
                ),
                Err(crate::flight::FlattenError::OverlappingFlights)
            ));
        }
    }

    #[test]
    fn deep_trees_are_flattened_without_recursive_calls() {
        let mut config = serde_json::Value::Bool(true);
        for _ in 0..20_000 {
            config = serde_json::Value::Array(vec![config]);
        }
        Flattener::new(CargoLikeEvaluator::default())
            .flatten(&HashMap::new(), &mut config)
            .unwrap();
        for _ in 0..20_000 {
            let serde_json::Value::Array(mut values) = config else {
                panic!("array nesting was changed");
            };
            config = values.pop().unwrap();
        }
        assert_eq!(config, json!(true));
    }

    #[test]
    fn flattens_nested_conditions_and_preserves_ordinary_values() {
        let mut config = json!({
            "port": 80,
            "cfg(enabled)": {
                "port": 443,
                "promoted": {"cfg(enabled)": {"value": true}}
            },
            "cfg(missing)": {"port": 0, "discarded": true},
            "nested": {
                "keep": "value",
                "cfg(enabled)": {"selected": true},
                "cfg(missing)": {"discarded": true}
            },
            "array": [1, null, "value"],
            "scalar": false
        });

        Flattener::new(CargoLikeEvaluator::default())
            .flatten(
                &HashMap::from([("enabled".into(), String::new())]),
                &mut config,
            )
            .unwrap();

        assert_eq!(
            config,
            json!({
                "port": 443,
                "promoted": {"value": true},
                "nested": {"keep": "value", "selected": true},
                "array": [1, null, "value"],
                "scalar": false
            })
        );
    }

    #[test]
    fn propagates_nested_condition_errors() {
        let mut config = json!({"nested": {"cfg(not())": {"value": true}}});
        assert!(
            Flattener::new(CargoLikeEvaluator::default())
                .flatten(&HashMap::new(), &mut config)
                .is_err()
        );
    }
}
