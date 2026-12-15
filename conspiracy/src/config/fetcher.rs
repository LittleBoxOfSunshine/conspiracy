//! Polling configuration fetchers built from a required base source and optional layers.
//!
//! Start with [`ConspiracyConfigFetcherBuilder::new`]. Every refresh flattens all
//! source layers against one environment snapshot, then merges them in order.
//! See [`crate::flight`] for conditional configuration syntax and merge precedence.
//!
//! Initial source, parse, flight evaluation, or typed conversion errors fail the
//! build. Errors during polling are logged and preserve the last valid snapshot.
//! Freshness tags are acknowledged only after typed conversion succeeds. A failed
//! update remains stale and is considered again on the next scheduled poll.
//! Polling intervals must be represented by [`NonZeroDuration`].
//! Dropping the fetcher wakes its polling worker to stop after any in-progress work;
//! previously obtained configuration snapshots remain valid.

use std::{error::Error, sync::Arc, time::Duration};

#[cfg(test)]
mod tests;

use arc_swap::ArcSwap;
pub use conspiracy_theories::config::source::{FetcherError, FetcherResult};
use conspiracy_theories::config::{ConfigFetcher, RestartRequired};
use interruptible_polling::sync::{PollingTaskBuilder, PollingTaskHandle};

use crate::{
    config::source::{SourceEtag, TaggedSource, static_source::StaticCacheSource},
    flight::{Evaluator, Flattenable, Flattener, Merge},
};

pub type BoxedTaggedSource<T> = Box<dyn TaggedSource<T> + Send>;

/// A strictly positive duration, required for configuration polling intervals.
///
/// ```
/// use std::time::Duration;
/// use conspiracy::config::fetcher::NonZeroDuration;
///
/// let interval = NonZeroDuration::new(Duration::from_secs(30))
///     .expect("polling interval must be greater than zero");
/// ```
///
/// With the `serde` feature (enabled by default), this type implements
/// `serde::Serialize` and `serde::Deserialize` using the same representation as [`Duration`]:
/// a `Duration` struct with `secs` (`u64`) and `nanos` (`u32`) fields. For example,
/// JSON represents 1.5 seconds as `{"secs":1,"nanos":500000000}`. Deserialization
/// rejects zero; positive fractional durations retain nanosecond precision.
/// Whole-second requirements must be validated separately by consumers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NonZeroDuration(Duration);

impl NonZeroDuration {
    /// Returns `None` if the duration is zero.
    pub const fn new(duration: Duration) -> Option<Self> {
        if duration.is_zero() {
            None
        } else {
            Some(Self(duration))
        }
    }

    pub const fn get(self) -> Duration {
        self.0
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for NonZeroDuration {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(&self.0, serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for NonZeroDuration {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let duration = <Duration as serde::Deserialize>::deserialize(deserializer)?;
        Self::new(duration)
            .ok_or_else(|| serde::de::Error::custom("duration must be greater than zero"))
    }
}

struct SourceLayer<T> {
    etag: SourceEtag,
    source: BoxedTaggedSource<T>,
}

impl<T> SourceLayer<T> {
    fn is_fresh(&self) -> bool {
        self.source.is_fresh(self.etag)
    }
}

// T config type I intermediate config type (e.g. serde_json::Value, toml::Value, etc)
struct InnerFetcherState<C, I, E: Evaluator> {
    current_config: Arc<ArcSwap<C>>,
    sources: InnerSource<I, E>,
}

type EnvironmentLayer<E> = (
    SourceLayer<Arc<<E as Evaluator>::Environment>>,
    Flattener<E>,
);

struct InnerSource<I, E: Evaluator> {
    config_source_layers: Vec<SourceLayer<I>>,
    environment: Option<EnvironmentLayer<E>>,
}

impl<C, I: Flattenable + Merge, E: Evaluator<Key = I::Key>> InnerFetcherState<C, I, E> {
    /// Returns before and after if an update was applied.
    fn poll(&mut self) -> Option<(Arc<C>, Arc<C>)>
    where
        I: TryInto<C, Error: Error + Send + Sync + 'static>,
    {
        if let Ok(updated_config) = self.sources.fetch_latest_if_stale::<C>()
            && let Some(updated_config) = updated_config
        {
            let updated_config = Arc::new(updated_config);
            let current_config = self.current_config.load().clone();
            self.current_config.store(updated_config.clone());
            return Some((current_config, updated_config));
        }

        None
    }
}

impl<I: Flattenable + Merge, E: Evaluator<Key = I::Key>> InnerSource<I, E> {
    fn fetch_latest_if_stale<C>(&mut self) -> FetcherResult<Option<C>>
    where
        I: TryInto<C, Error: Error + Send + Sync + 'static>,
    {
        let environment_fresh = self.environment.as_mut().is_none_or(|env| env.0.is_fresh());
        let all_layers_fresh = self
            .config_source_layers
            .iter()
            .all(|layer| layer.is_fresh());

        if !environment_fresh || !all_layers_fresh {
            let latest = self.fetch_latest()?;
            return Ok(Some(latest));
        }

        Ok(None)
    }

    fn fetch_latest<C>(&mut self) -> FetcherResult<C>
    where
        I: TryInto<C, Error: Error + Send + Sync + 'static>,
    {
        self.fetch_latest_inner().inspect_err(|error| {
            tracing::error!(%error, "Failed to load latest config or environment");
        })
    }

    fn fetch_latest_inner<C>(&mut self) -> FetcherResult<C>
    where
        I: TryInto<C, Error: Error + Send + Sync + 'static>,
    {
        let environment_snapshot = match self.environment.as_ref() {
            Some((source, flattener)) => {
                let (etag, snapshot) = source.source.fetch()?;
                Some((etag, snapshot, flattener))
            }
            None => None,
        };
        let environment = environment_snapshot
            .as_ref()
            .map(|(_, snapshot, flattener)| (snapshot.as_ref(), *flattener));
        let mut layers = self.config_source_layers.iter();
        let base_layer = layers
            .next()
            .ok_or_else(|| std::io::Error::other("a base configuration source is required"))?;
        let (etag, mut flattened_config) = Self::fetch_config_layer(environment, base_layer)?;
        let mut etags = vec![etag];

        for layer in layers {
            let (etag, next_config) = Self::fetch_config_layer(environment, layer)?;
            flattened_config.overriding_merge(next_config);
            etags.push(etag);
        }

        let config = flattened_config.try_into()?;

        for (layer, etag) in self.config_source_layers.iter_mut().zip(etags) {
            layer.etag = etag;
        }
        let environment_etag = environment_snapshot.map(|(etag, _, _)| etag);
        if let (Some(etag), Some((source, _))) = (environment_etag, self.environment.as_mut()) {
            source.etag = etag;
        }
        tracing::debug!("Applied updated config or environment");

        Ok(config)
    }

    fn fetch_config_layer(
        environment: Option<(&E::Environment, &Flattener<E>)>,
        layer: &SourceLayer<I>,
    ) -> FetcherResult<(SourceEtag, I)> {
        let (etag, mut flattened_config) = layer.source.fetch()?;
        if let Some((environment, flattener)) = environment {
            flattener.flatten(environment, &mut flattened_config)?;
        }

        Ok((etag, flattened_config))
    }
}

pub struct ConspiracyConfigFetcher<T> {
    current_config: Arc<ArcSwap<T>>,
    _polling_task: PollingTaskHandle,
}

impl<T> ConspiracyConfigFetcher<T> {
    fn new(initial_config: Arc<ArcSwap<T>>, polling_task: PollingTaskHandle) -> Self {
        Self {
            current_config: initial_config,
            _polling_task: polling_task,
        }
    }
}

impl<T> ConfigFetcher<T> for ConspiracyConfigFetcher<T> {
    fn latest_snapshot(&self) -> Arc<T> {
        self.current_config.load().clone()
    }
}

pub struct ConspiracyConfigFetcherBuilder<T: Flattenable + Merge, Env, Eval> {
    // Boxing permits heterogeneous source types in a runtime-sized layer stack.
    config_source_layers: Vec<BoxedTaggedSource<T>>,
    environment: Option<(BoxedTaggedSource<Arc<Env>>, Eval)>,
}

impl<
    I: Flattenable + Merge + 'static,
    Env: Send + Sync + 'static,
    Eval: Evaluator<Key = I::Key, Environment = Env> + Send + 'static,
> ConspiracyConfigFetcherBuilder<I, Env, Eval>
{
    pub fn new(base_source: BoxedTaggedSource<I>) -> Self {
        Self {
            config_source_layers: vec![base_source],
            environment: None,
        }
    }

    pub fn static_environment(mut self, env: Env, evaluator: Eval) -> Self {
        self.environment = Some((Box::new(StaticCacheSource::new(Arc::new(env))), evaluator));
        self
    }

    pub fn environment(mut self, source: BoxedTaggedSource<Arc<Env>>, evaluator: Eval) -> Self {
        self.environment = Some((source, evaluator));
        self
    }

    pub fn layer(mut self, source: BoxedTaggedSource<I>) -> Self {
        self.config_source_layers.push(source);
        self
    }

    pub fn build<C: RestartRequired + Send + Sync + 'static>(
        self,
        polling_interval: NonZeroDuration,
    ) -> FetcherResult<ConspiracyConfigFetcher<C>>
    where
        I: TryInto<C, Error: Error + Send + Sync> + Merge,
    {
        self.build_inner(polling_interval, |before, after| {
            if before.restart_required(&after) {
                tracing::warn!("Restart was requested but the config fetcher was built without a restart handler");
            }
        })
    }

    pub fn build_self_restarting<
        C: RestartRequired + Send + Sync + 'static,
        F: Fn() + Send + 'static,
    >(
        self,
        polling_interval: NonZeroDuration,
        handle_restart_requested: F,
    ) -> FetcherResult<ConspiracyConfigFetcher<C>>
    where
        I: TryInto<C, Error: Error + Send + Sync> + Merge,
    {
        self.build_inner(polling_interval, move |before, after| {
            if before.restart_required(&after) {
                tracing::info!("Requesting restart to apply config changes");
                handle_restart_requested();
            }
        })
    }

    fn build_inner<C: Send + Sync + 'static, F: Fn(Arc<C>, Arc<C>) + Send + 'static>(
        self,
        polling_interval: NonZeroDuration,
        handle_restart_requested: F,
    ) -> FetcherResult<ConspiracyConfigFetcher<C>>
    where
        I: TryInto<C, Error: Error + Send + Sync> + Merge,
    {
        let config_source_layers: Vec<SourceLayer<I>> = self
            .config_source_layers
            .into_iter()
            .map(|source| SourceLayer {
                // This isn't a very rusty way to do this, because we start with the struct in an
                // invalid state. However, we will never release the struct this way because we
                // immediately fetch from it below. Avoiding that temporary 0 for sake of pureness
                // harms readability.
                etag: Default::default(),
                source,
            })
            .collect();

        let environment = self.environment.map(move |(source, evaluator)| {
            (
                SourceLayer {
                    etag: Default::default(),
                    source,
                },
                Flattener::new(evaluator),
            )
        });

        let mut sources = InnerSource {
            config_source_layers,
            environment,
        };
        let current_config = Arc::new(ArcSwap::from_pointee(sources.fetch_latest::<C>()?));
        let mut inner = InnerFetcherState {
            current_config: current_config.clone(),
            sources,
        };

        let polling_task = PollingTaskBuilder::new()
            .initial_delay(polling_interval.get())
            .try_task(polling_interval.get(), move || {
                if let Some((before, after)) = inner.poll() {
                    handle_restart_requested(before, after);
                }
            })?;

        Ok(ConspiracyConfigFetcher::new(current_config, polling_task))
    }
}
