//! Versioned configuration sources.

pub type SourceEtag = u128;
pub type FetcherError = Box<dyn std::error::Error + Send + Sync>;
pub type FetcherResult<T> = Result<T, FetcherError>;

/// Supplies a value and an opaque version token used to avoid redundant fetches.
pub trait TaggedSource<T> {
    /// Returns true only when the supplied token still identifies the current value.
    fn is_fresh(&self, etag: SourceEtag) -> bool;

    fn fetch(&self) -> FetcherResult<(SourceEtag, T)>;
}
