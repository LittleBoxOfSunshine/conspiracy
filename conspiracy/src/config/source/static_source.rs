use super::{SourceEtag, TaggedSource};

pub struct StaticSource<T> {
    config: T,
}

impl<T> StaticSource<T> {
    pub fn new(config: T) -> Self {
        Self { config }
    }
}

impl<T> From<T> for StaticSource<T> {
    fn from(config: T) -> Self {
        Self::new(config)
    }
}

impl<T: Clone + Send + Sync> TaggedSource<T> for StaticSource<T> {
    fn is_fresh(&self, _etag: SourceEtag) -> bool {
        true
    }

    fn fetch(&self) -> Result<(SourceEtag, T), Box<dyn std::error::Error + Send + Sync>> {
        Ok((Default::default(), self.config.clone()))
    }
}
