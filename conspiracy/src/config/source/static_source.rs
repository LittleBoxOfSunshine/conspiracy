use super::{SourceEtag, TaggedSource};

/// A source whose configuration never changes and therefore never needs refreshing.
///
/// `Clone` must preserve snapshot isolation: callers must not use shared interior-mutable
/// aliases to change this value or snapshots previously cloned from it.
pub struct StaticCacheSource<T> {
    config: T,
}

impl<T> StaticCacheSource<T> {
    pub fn new(config: T) -> Self {
        Self { config }
    }
}

impl<T: Clone + Send + Sync> TaggedSource<T> for StaticCacheSource<T> {
    fn is_fresh(&self, _etag: SourceEtag) -> bool {
        true
    }

    fn fetch(&self) -> Result<(SourceEtag, T), Box<dyn std::error::Error + Send + Sync>> {
        Ok((Default::default(), self.config.clone()))
    }
}
