use std::{
    error::Error,
    fs::{self, File},
    io::{self, Read},
    path::PathBuf,
    time::UNIX_EPOCH,
};

use super::{SourceEtag, TaggedSource};
use crate::config::fetcher::FetcherResult;

/// Reads a UTF-8 configuration file and parses it with a caller-provided function.
///
/// Freshness is determined by the file's modification time. Read and parse errors
/// are returned by [`TaggedSource::fetch`].
///
/// This is not a transactional filesystem reader. To satisfy the coherent value/token
/// contract, writers should publish complete files by atomic replacement and ensure
/// changed contents have distinguishable modification times. In-place concurrent writes
/// can produce a mixed read, and timestamp reuse can hide changes. The parser must also
/// return a value isolated from previously published snapshots.
///
/// # Example
///
/// ```
/// # #[cfg(feature = "serde_json")]
/// # {
/// use conspiracy::config::source::disk_source::DiskSource;
///
/// let source = DiskSource::new("config.json", |text| {
///     serde_json::from_str::<serde_json::Value>(text)
/// });
/// # }
/// ```
pub struct DiskSource<P> {
    path: PathBuf,
    parse: P,
}

impl<P> DiskSource<P> {
    pub fn new<T, E>(path: impl Into<PathBuf>, parse: P) -> Self
    where
        P: Fn(&str) -> Result<T, E>,
    {
        Self {
            path: path.into(),
            parse,
        }
    }

    fn etag(metadata: fs::Metadata) -> io::Result<SourceEtag> {
        metadata
            .modified()?
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_nanos())
            .map_err(io::Error::other)
    }
}

impl<T, P, E> TaggedSource<T> for DiskSource<P>
where
    P: Fn(&str) -> Result<T, E>,
    E: Error + Send + Sync + 'static,
{
    fn is_fresh(&self, etag: SourceEtag) -> bool {
        fs::metadata(&self.path)
            .and_then(Self::etag)
            .is_ok_and(|current| current == etag)
    }

    fn fetch(&self) -> FetcherResult<(SourceEtag, T)> {
        let mut file = File::open(&self.path)?;
        let etag = Self::etag(file.metadata()?)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;
        Ok((etag, (self.parse)(&contents)?))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn reads_values_and_detects_changed_older_and_missing_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config");
        fs::write(&path, "41").unwrap();
        let file = File::open(&path).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(200))
            .unwrap();
        let source = DiskSource::new(&path, |text| text.parse::<u32>());

        let (etag, value) = source.fetch().unwrap();
        assert_eq!(value, 41);
        assert!(source.is_fresh(etag));

        fs::write(&path, "42").unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(300))
            .unwrap();
        assert!(!source.is_fresh(etag));
        let (new_etag, value) = source.fetch().unwrap();
        assert_eq!(value, 42);
        assert!(source.is_fresh(new_etag));

        file.set_modified(UNIX_EPOCH + Duration::from_secs(100))
            .unwrap();
        assert!(!source.is_fresh(new_etag));
        drop(file);
        fs::remove_file(&path).unwrap();
        assert!(!source.is_fresh(new_etag));
        assert!(source.fetch().unwrap_err().is::<io::Error>());
    }

    #[test]
    fn parse_and_utf8_errors_are_returned() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let source = DiskSource::new(file.path(), |text| text.parse::<u32>());
        fs::write(file.path(), "invalid").unwrap();
        assert!(source.fetch().unwrap_err().is::<std::num::ParseIntError>());
        fs::write(file.path(), [0xff]).unwrap();
        assert!(source.fetch().unwrap_err().is::<io::Error>());
    }
}
