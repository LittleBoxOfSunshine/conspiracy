#[cfg(all(test, feature = "cfg_flights"))]
mod tests {
    use std::collections::HashMap;

    use toml::Value;

    use crate::flight::{Flattener, cargo_like::CargoLikeEvaluator};

    #[test]
    fn resolves_conditions_in_arrays_and_rejects_overlaps() {
        let mut config: Value = toml::from_str(
            r#"
                [[items]]
                [items."cfg(not(missing))"."cfg(not(other))"]
                selected = true
            "#,
        )
        .unwrap();
        Flattener::new(CargoLikeEvaluator::default())
            .flatten(&HashMap::new(), &mut config)
            .unwrap();
        let expected: Value = toml::from_str("[[items]]\nselected = true").unwrap();
        assert_eq!(config, expected);

        let mut overlapping: Value = toml::from_str(
            r#"
                ["cfg(not(a))"]
                first = true
                ["cfg(not(b))"]
                first = false
            "#,
        )
        .unwrap();
        let result = Flattener::new(CargoLikeEvaluator::default())
            .flatten(&HashMap::new(), &mut overlapping);
        assert!(matches!(
            result,
            Err(crate::flight::FlattenError::OverlappingFlights)
        ));
    }

    #[test]
    fn conditional_override_replaces_a_table_default_and_preserves_siblings() {
        let source = r#"
            [gateway]
            health_checks_enabled = true
            audit_logging_enabled = true
            policy = "Observe"
            request_validation_enabled = true

            [gateway.'cfg(deployment = "edge")']
            policy = "Enforce"
        "#;
        for (deployment, expected_policy) in [("edge", "Enforce"), ("central", "Observe")] {
            let mut config: Value = toml::from_str(source).unwrap();
            Flattener::new(CargoLikeEvaluator::default())
                .flatten(
                    &HashMap::from([("deployment".into(), deployment.into())]),
                    &mut config,
                )
                .unwrap();
            let expected: Value = toml::from_str(&format!(
                r#"
                    [gateway]
                    health_checks_enabled = true
                    audit_logging_enabled = true
                    policy = "{expected_policy}"
                    request_validation_enabled = true
                "#
            ))
            .unwrap();
            assert_eq!(config, expected, "deployment = {deployment}");
        }
    }

    #[test]
    fn matching_flights_can_override_independent_keys() {
        let mut config: Value = toml::from_str(
            r#"
                endpoint = "global"
                timeout = 5
                ['cfg(region = "westus")']
                endpoint = "westus"
                ['cfg(canary)']
                timeout = 10
                [key.'cfg(region = "westus")']
                value = 1
                [key2.'cfg(region = "westus")']
                value = 2
            "#,
        )
        .unwrap();
        Flattener::new(CargoLikeEvaluator::default())
            .flatten(
                &HashMap::from([
                    ("region".into(), "westus".into()),
                    ("canary".into(), String::new()),
                ]),
                &mut config,
            )
            .unwrap();
        let expected: Value = toml::from_str(
            r#"
                endpoint = "westus"
                timeout = 10
                [key]
                value = 1
                [key2]
                value = 2
            "#,
        )
        .unwrap();
        assert_eq!(config, expected);
    }

    #[test]
    fn equivalent_matching_predicates_cannot_set_the_same_key() {
        let mut config: Value = toml::from_str(
            r#"
                ['cfg(region = "westus")']
                endpoint = "westus"
                ['cfg(any(region = "westus"))']
                endpoint = "other"
            "#,
        )
        .unwrap();
        let original = config.clone();
        assert!(matches!(
            Flattener::new(CargoLikeEvaluator::default()).flatten(
                &HashMap::from([("region".into(), "westus".into())]),
                &mut config
            ),
            Err(crate::flight::FlattenError::OverlappingFlights)
        ));
        assert_eq!(config, original);
    }

    #[test]
    fn flattens_nested_conditions_and_preserves_ordinary_values() {
        let mut config: Value = ::toml::from_str(
            r#"
                port = 80
                array = [1, 2, 3]
                scalar = false
                [nested]
                keep = "value"
                [nested."cfg(enabled)"]
                selected = true
                [nested."cfg(missing)"]
                discarded = true
                ["cfg(enabled)"]
                port = 443
                ["cfg(enabled)".promoted."cfg(enabled)"]
                value = true
                ["cfg(missing)"]
                port = 0
                discarded = true
            "#,
        )
        .unwrap();

        Flattener::new(CargoLikeEvaluator::default())
            .flatten(
                &HashMap::from([("enabled".into(), String::new())]),
                &mut config,
            )
            .unwrap();

        let expected: Value = ::toml::from_str(
            r#"
                port = 443
                array = [1, 2, 3]
                scalar = false
                [nested]
                keep = "value"
                selected = true
                [promoted]
                value = true
            "#,
        )
        .unwrap();
        assert_eq!(config, expected);
    }

    #[test]
    fn propagates_nested_condition_errors() {
        let mut config: Value = ::toml::from_str(
            r#"[nested."cfg(not())"]
                value = true
            "#,
        )
        .unwrap();
        assert!(
            Flattener::new(CargoLikeEvaluator::default())
                .flatten(&HashMap::new(), &mut config)
                .is_err()
        );
    }
}
