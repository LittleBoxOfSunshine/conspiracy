//! Conditional configuration ("flights") evaluated before source layers are merged.
//!
//! Ordinary settings provide defaults. At each object or TOML table, **at most one
//! conditional section may match in a single source layer**. Overlapping matches
//! are an error, even if they set different fields: map iteration order must not
//! decide configuration precedence. An initial error fails the fetcher build; an
//! update error preserves the last valid snapshot.
//!
//! Good: the regional groups are disjoint, and ordinary fields supply defaults.
//!
//! ```toml
//! [database]
//! endpoint = "https://db.global.example.com"
//! timeout_seconds = 5
//!
//! [database.'cfg(any(region = "us-east", region = "us-west"))']
//! endpoint = "https://db.us.example.com"
//!
//! [database.'cfg(any(region = "eu-west", region = "eu-central"))']
//! endpoint = "https://db.eu.example.com"
//! ```
//!
//! Bad: both flights match `region = "us-east"`, so this layer is rejected.
//!
//! ```toml
//! [database.'cfg(region = "us-east")']
//! endpoint = "https://db.us-east.example.com"
//!
//! [database.'cfg(any(region = "us-east", region = "us-west"))']
//! timeout_seconds = 10
//! ```
//!
//! Matching flights in separate tables are independent. Nested flights are also
//! allowed: a selected section can contain another condition. Multiple source
//! layers are different from competing flights: each layer is flattened separately,
//! then later layers recursively override earlier ones; arrays and scalars are replaced.
//!
//! See the `cargo_like` module (enabled by `cfg_flights`) for a complete regional
//! configuration example.

pub use conspiracy_theories::flight::{Evaluation, Evaluator, Flattenable, Merge};

#[cfg(feature = "cfg_flights")]
pub mod cargo_like;

#[cfg(feature = "serde_json")]
pub mod serde_json;

#[cfg(feature = "toml")]
pub mod toml;

/// A conditional configuration section could not be resolved unambiguously.
#[derive(Debug, thiserror::Error)]
pub enum FlattenError<E> {
    #[error("failed to evaluate flight: {0}")]
    Evaluation(#[source] E),
    #[error("multiple flights match at the same configuration table in one layer")]
    OverlappingFlights,
}

pub(crate) struct Flattener<E> {
    evaluator: E,
}

impl<E: Evaluator> Flattener<E> {
    pub fn new(evaluator: E) -> Self {
        Self { evaluator }
    }

    pub fn flatten<V: Flattenable<Key = E::Key>>(
        &self,
        environment: &E::Environment,
        node: &mut V,
    ) -> Result<(), FlattenError<E::Error>> {
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            loop {
                let mut to_drop = Vec::new();
                let mut to_promote = Vec::new();
                if let Some(keys) = node.children_keys() {
                    for child in keys {
                        match self.evaluator.evaluate(environment, child) {
                            Evaluation::Unconditional => {}
                            Evaluation::Conditional(result) => {
                                if result.map_err(FlattenError::Evaluation)? {
                                    to_promote.push(child.clone());
                                } else {
                                    to_drop.push(child.clone());
                                }
                            }
                        }
                    }
                }

                if to_promote.len() > 1 {
                    return Err(FlattenError::OverlappingFlights);
                }
                if to_drop.is_empty() && to_promote.is_empty() {
                    break;
                }
                for child in &to_drop {
                    node.drop_child(child);
                }
                for child in &to_promote {
                    node.promote_child(child);
                }
                // Promotion can expose another conditional section at the same level.
            }
            if let Some(children) = node.children_values_mut() {
                pending.extend(children);
            }
        }

        Ok(())
    }
}

#[cfg(all(test, feature = "cfg_flights"))]
mod tests {
    use std::{collections::HashMap, fmt::Debug};

    use super::{FlattenError, Flattenable, Flattener};
    use crate::flight::cargo_like::CargoLikeEvaluator;

    fn assert_selection<V>(mut input: V, expected: V)
    where
        V: Flattenable<Key = String> + PartialEq + Debug,
    {
        let environment = HashMap::from([("enabled".into(), String::new())]);
        Flattener::new(CargoLikeEvaluator::default())
            .flatten(&environment, &mut input)
            .unwrap();
        assert_eq!(input, expected);
    }

    fn assert_ambiguous<V>(mut input: V)
    where
        V: Flattenable<Key = String> + PartialEq + Debug + Clone,
    {
        let original = input.clone();
        let environment = HashMap::from([("enabled".into(), String::new())]);
        assert!(matches!(
            Flattener::new(CargoLikeEvaluator::default()).flatten(&environment, &mut input),
            Err(FlattenError::MultipleMatches)
        ));
        assert_eq!(input, original, "siblings must be checked before mutation");
    }

    #[cfg(feature = "serde_json")]
    #[test]
    fn json_selects_independently_per_mapping_and_promotes_multiple_keys() {
        assert_selection(
            serde_json::json!({
                "first": {
                    "value": 0,
                    "cfg(enabled)": {
                        "value": 1,
                        "extra": 2,
                        "cfg(enabled)": {"nested": 3}
                    },
                    "cfg(missing)": {"value": 9}
                },
                "second": {"cfg(enabled)": {"value": 4}},
                "third": {"value": 5, "cfg(missing)": {"value": 9}}
            }),
            serde_json::json!({
                "first": {"value": 1, "extra": 2, "nested": 3},
                "second": {"value": 4},
                "third": {"value": 5}
            }),
        );
    }

    #[cfg(feature = "serde_json")]
    #[test]
    fn json_rejects_matching_siblings_even_without_key_collisions() {
        assert_ambiguous(serde_json::json!({
            "cfg(enabled)": {"first": 1},
            "cfg(all())": {"second": 2},
            "cfg(missing)": {"unused": 3}
        }));
    }

    #[cfg(feature = "toml")]
    #[test]
    fn toml_selects_independently_per_mapping_and_promotes_multiple_keys() {
        let input: toml::Value = toml::from_str(
            r#"
[first]
value = 0
[first.'cfg(enabled)']
value = 1
extra = 2
[first.'cfg(enabled)'.'cfg(enabled)']
nested = 3
[first.'cfg(missing)']
value = 9
[second.'cfg(enabled)']
value = 4
[third]
value = 5
[third.'cfg(missing)']
value = 9
"#,
        )
        .unwrap();
        let expected = toml::from_str(
            r#"
[first]
value = 1
extra = 2
nested = 3
[second]
value = 4
[third]
value = 5
"#,
        )
        .unwrap();
        assert_selection(input, expected);
    }

    #[cfg(feature = "toml")]
    #[test]
    fn toml_rejects_matching_siblings_even_without_key_collisions() {
        let input: toml::Value = toml::from_str(
            r#"
['cfg(enabled)']
first = 1
['cfg(all())']
second = 2
['cfg(missing)']
unused = 3
"#,
        )
        .unwrap();
        assert_ambiguous(input);
    }
}
