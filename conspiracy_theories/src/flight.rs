//! Contracts for evaluating conditional configuration and combining config layers.

use std::error::Error;

#[cfg(feature = "serde_json")]
mod serde_json;

#[cfg(feature = "toml")]
mod toml;

/// Whether a key is ordinary configuration or a conditional section.
pub enum Evaluation<Error> {
    Unconditional,
    Conditional(Result<bool, Error>),
}

/// Evaluates conditional keys against a borrowed environment snapshot.
///
/// Snapshot-consistent implementations must evaluate against the supplied environment without
/// changing it or consulting a different mutable environment partway through a refresh.
pub trait Evaluator {
    type Key: Clone + Eq;
    type Environment;
    type Error: Error + Send + Sync + 'static;

    /// Borrows both inputs so evaluation does not require cloning the environment.
    fn evaluate(&self, environment: &Self::Environment, key: &Self::Key)
    -> Evaluation<Self::Error>;
}

/// A configuration tree whose conditional sections can be removed or promoted.
///
/// Mutations must be confined to the owned, unpublished tree. They must not change previously
/// fetched or published snapshots through shared interior-mutable aliases. Traversal and
/// promotion must make progress so flattening terminates.
pub trait Flattenable {
    type Key: Clone + Eq;

    fn children_keys(&self) -> Option<impl Iterator<Item = &Self::Key>>;
    fn children_values_mut(&mut self) -> Option<impl Iterator<Item = &mut Self>>;

    /// Looks up a section so its promoted keys can be checked for conflicts.
    fn child(&self, key: &Self::Key) -> Option<&Self>;
    fn child_mut(&mut self, key: &Self::Key) -> Option<&mut Self>;

    /// Removes a section and overlays its fields onto the parent.
    fn promote_child(&mut self, key: &Self::Key);
    fn drop_child(&mut self, key: &Self::Key);
}

/// Combines configuration layers, with the later layer taking precedence.
///
/// Merging must not mutate any previously published snapshot through a shared alias.
pub trait Merge {
    /// Recursively merges objects/tables; other values, including arrays, are replaced.
    fn overriding_merge(&mut self, other: Self);
}
