//! Versioned configuration sources.

pub type SourceEtag = u128;
pub type FetcherError = Box<dyn std::error::Error + Send + Sync>;
pub type FetcherResult<T> = Result<T, FetcherError>;

/// Supplies a value and an opaque version token used to avoid redundant fetches.
///
/// For snapshot consistency, a successful fetch must return a coherent value/token pair.
/// The returned value must be isolated from subsequent source changes: mutating or flattening
/// a fetched configuration must not modify an earlier fetch or a published snapshot.
/// Shared environment values must remain semantically immutable while being evaluated.
/// These requirements are not enforced by the trait's signatures.
pub trait TaggedSource<T> {
    /// Returns true only when the supplied token still identifies the current value.
    ///
    /// Tokens are scoped to this source; compare only tokens obtained from this instance.
    /// False negatives may cause redundant refreshes, but false positives can hide updates.
    /// A true result describes the instant of the check, not a promise against future changes.
    fn is_fresh(&self, etag: SourceEtag) -> bool;

    /// Fetch one coherent version. Concurrent changes may be observed on a later fetch;
    /// different sources are not required to provide a cross-source atomic transaction.
    fn fetch(&self) -> FetcherResult<(SourceEtag, T)>;
}
