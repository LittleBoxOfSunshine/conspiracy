//! Conditional configuration ("flights") evaluated before source layers are merged.
//!
//! Ordinary settings provide defaults. Multiple conditional sections may match at
//! the same object or TOML table in a single source layer, provided they set
//! different keys. Matching sections that set the same key are an error: map
//! iteration order must not decide configuration precedence. An initial error
//! fails the fetcher build; an update error preserves the last valid snapshot.
//!
//! Good: regional and canary overrides set independent keys; ordinary fields supply defaults.
//!
//! ```toml
//! [database]
//! endpoint = "https://db.global.example.com"
//! timeout_seconds = 5
//!
//! [database.'cfg(any(region = "us-east", region = "us-west"))']
//! endpoint = "https://db.us.example.com"
//!
//! [database.'cfg(canary)']
//! timeout_seconds = 10
//! ```
//!
//! Bad: both flights set `endpoint` when `region = "us-east"`, so this layer is rejected.
//!
//! ```toml
//! [database.'cfg(region = "us-east")']
//! endpoint = "https://db.us-east.example.com"
//!
//! [database.'cfg(any(region = "us-east", region = "us-west"))']
//! endpoint = "https://db.us.example.com"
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
    #[error("multiple matching flights set the same configuration key in one layer")]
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
/// [`FlattenError::OverlappingFlights`] if matching sections set the same key
/// at one table.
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

enum SectionTask<K> {
    Visit(Vec<K>),
    Promote {
        path: Vec<K>,
        to_drop: Vec<K>,
        to_promote: Vec<K>,
    },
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
        let mut sections = vec![SectionTask::Visit(Vec::new())];
        while let Some(task) = sections.pop() {
            let path = match &task {
                SectionTask::Visit(path) | SectionTask::Promote { path, .. } => path,
            };
            let mut section = &mut *node;
            for key in path {
                section = section.child_mut(key).expect("pending section exists");
            }
            match task {
                SectionTask::Visit(path) => {
                    let mut to_drop = Vec::new();
                    let mut to_promote = Vec::new();
                    if let Some(keys) = section.children_keys() {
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
                    // Resolve selected sections before comparing their effective keys.
                    let children: Vec<_> = to_promote
                        .iter()
                        .map(|key| {
                            let mut child_path = path.clone();
                            child_path.push(key.clone());
                            SectionTask::Visit(child_path)
                        })
                        .collect();
                    sections.push(SectionTask::Promote {
                        path,
                        to_drop,
                        to_promote,
                    });
                    sections.extend(children);
                }
                SectionTask::Promote {
                    to_drop,
                    to_promote,
                    ..
                } => {
                    let mut promoted_keys = Vec::new();
                    for child in &to_promote {
                        if let Some(keys) = section.child(child).and_then(V::children_keys) {
                            for key in keys {
                                if promoted_keys.contains(&key) {
                                    return Err(FlattenError::OverlappingFlights);
                                }
                                promoted_keys.push(key);
                            }
                        }
                    }
                    for child in &to_drop {
                        section.drop_child(child);
                    }
                    for child in &to_promote {
                        section.promote_child(child);
                    }
                }
            }
        }
        if let Some(children) = node.children_values_mut() {
            pending.extend(children);
        }
    }

    Ok(())
}
