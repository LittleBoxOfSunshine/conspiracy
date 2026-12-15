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
//!
//! For one-shot evaluation without sources or polling, use [`flatten`].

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

/// Resolves conditional sections in a single owned configuration value.
///
/// Borrows the environment and evaluator without requiring sources, polling, layer
/// merging, or typed deserialization. Uses the same evaluation and overlap rules
/// as the configuration fetcher. The value is consumed, including on failure.
///
/// # Errors
///
/// Returns [`FlattenError::Evaluation`] if the evaluator rejects a condition, or
/// [`FlattenError::OverlappingFlights`] if multiple sections match at one table.
///
/// ```
/// # #[cfg(all(feature = "cfg_flights", feature = "serde_json"))]
/// # {
/// use std::collections::HashMap;
/// use conspiracy::flight::{flatten, cargo_like::CargoLikeEvaluator};
/// use serde_json::json;
///
/// let environment = HashMap::from([("prod".into(), String::new())]);
/// let resolved = flatten(
///     json!({"port": 80, "cfg(prod)": {"port": 443}}),
///     &environment,
///     &CargoLikeEvaluator::default(),
/// )?;
/// assert_eq!(resolved, json!({"port": 443}));
/// # }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn flatten<V, E>(
    mut value: V,
    environment: &E::Environment,
    evaluator: &E,
) -> Result<V, FlattenError<E::Error>>
where
    V: Flattenable<Key = E::Key>,
    E: Evaluator,
{
    flatten_in_place(environment, &mut value, evaluator)?;
    Ok(value)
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
        flatten_in_place(environment, node, &self.evaluator)
    }
}

fn flatten_in_place<V: Flattenable<Key = E::Key>, E: Evaluator>(
    environment: &E::Environment,
    node: &mut V,
    evaluator: &E,
) -> Result<(), FlattenError<E::Error>> {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        loop {
            let mut to_drop = Vec::new();
            let mut to_promote = Vec::new();
            if let Some(keys) = node.children_keys() {
                for child in keys {
                    match evaluator.evaluate(environment, child) {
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
