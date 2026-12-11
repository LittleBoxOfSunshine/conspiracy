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
                second = true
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
