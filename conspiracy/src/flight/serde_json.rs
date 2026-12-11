use serde_json::Value;

use crate::flight::Flattenable;

#[cfg(feature = "serde_json")]
impl Flattenable for Value {
    type Key = String;

    fn children_keys(&self) -> Option<impl Iterator<Item = &Self::Key>> {
        match self {
            Value::Object(map) => Some(map.keys()),
            _ => None,
        }
    }

    fn children_values_mut(&mut self) -> Option<impl Iterator<Item = &mut Self>> {
        match self {
            Value::Object(map) => Some(map.iter_mut().map(|(_, v)| v)),
            _ => None,
        }
    }

    fn promote_child(&mut self, key: &Self::Key) {
        if let Value::Object(self_map) = self
            && let Some(child) = self_map.remove(key)
            && let Value::Object(child) = child
        {
            for (k, v) in child {
                self_map.insert(k, v);
            }
        }
    }

    fn drop_child(&mut self, key: &Self::Key) {
        if let Value::Object(map) = self {
            map.remove(key);
        }
    }
}

#[cfg(all(test, feature = "cfg_flights"))]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use crate::flight::{Flattener, cargo_like::CargoLikeEvaluator};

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
