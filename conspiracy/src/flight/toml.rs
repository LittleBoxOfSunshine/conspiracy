use toml::Value;

use crate::flight::Flattenable;

impl Flattenable for Value {
    type Key = String;

    fn children_keys(&self) -> Option<impl Iterator<Item = &Self::Key>> {
        match self {
            Value::Table(table) => Some(table.keys()),
            _ => None,
        }
    }

    fn children_values_mut(&mut self) -> Option<impl Iterator<Item = &mut Self>> {
        match self {
            Value::Table(table) => Some(table.iter_mut().map(|(_, v)| v)),
            _ => None,
        }
    }

    fn promote_child(&mut self, key: &Self::Key) {
        if let Value::Table(self_table) = self
            && let Some(child) = self_table.remove(key)
            && let Value::Table(child) = child
        {
            for (k, v) in child {
                self_table.insert(k, v);
            }
        }
    }

    fn drop_child(&mut self, key: &Self::Key) {
        if let Value::Table(table) = self {
            table.remove(key);
        }
    }
}

#[cfg(all(test, feature = "cfg_flights"))]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::flight::{Flattener, cargo_like::CargoLikeEvaluator};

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
