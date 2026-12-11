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
