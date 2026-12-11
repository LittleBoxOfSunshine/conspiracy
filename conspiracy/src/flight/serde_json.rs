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
            "cfg(not(b))": {"second": true}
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
