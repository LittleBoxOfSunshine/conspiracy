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
pub trait Evaluator {
    type Key: Clone;
    type Environment;
    type Error: Error + Send + Sync + 'static;

    /// Borrows both inputs so evaluation does not require cloning the environment.
    fn evaluate(&self, environment: &Self::Environment, key: &Self::Key)
    -> Evaluation<Self::Error>;
}

/// A configuration tree whose conditional sections can be removed or promoted.
pub trait Flattenable {
    type Key: Clone;

    fn children_keys(&self) -> Option<impl Iterator<Item = &Self::Key>>;
    fn children_values_mut(&mut self) -> Option<impl Iterator<Item = &mut Self>>;

    /// Removes a section and overlays its fields onto the parent.
    fn promote_child(&mut self, key: &Self::Key);
    fn drop_child(&mut self, key: &Self::Key);
}

/// Combines configuration layers, with the later layer taking precedence.
pub trait Merge {
    /// Recursively merges objects/tables; other values, including arrays, are replaced.
    fn overriding_merge(&mut self, other: Self);
}
