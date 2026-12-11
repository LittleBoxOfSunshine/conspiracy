//! Polling configuration fetchers built from a required base source and optional layers.
//!
//! Start with [`ConspiracyConfigFetcherBuilder::new`]. Every refresh flattens all
//! source layers against one environment snapshot, then merges them in order.
//! See [`crate::flight`] for conditional configuration syntax and merge precedence.
//!
//! Initial source, parse, flight evaluation, or typed conversion errors fail the
//! build. Errors during polling are logged and preserve the last valid snapshot.
//! Freshness tags are acknowledged only after typed conversion succeeds, so failed
//! updates are retried. Polling intervals must be greater than zero.
//! Dropping the fetcher wakes its polling worker to stop after any in-progress work;
//! previously obtained configuration snapshots remain valid.

use std::{
    error::Error,
    sync::{Arc, mpsc},
    time::Duration,
};

#[cfg(test)]
mod tests;

use arc_swap::ArcSwap;
pub use conspiracy_theories::config::source::{FetcherError, FetcherResult};
use conspiracy_theories::config::{ConfigFetcher, RestartRequired};

use crate::{
    config::source::{SourceEtag, TaggedSource, static_source::StaticCacheSource},
    flight::{Evaluator, Flattenable, Flattener, Merge},
};

pub type BoxedTaggedSource<T> = Box<dyn TaggedSource<T> + Send>;
struct SourceLayer<T> {
    etag: SourceEtag,
    pending_etag: Option<SourceEtag>,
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
    retry_required: bool,
}

impl<C, I: Flattenable + Merge, E: Evaluator<Key = I::Key>> InnerFetcherState<C, I, E> {
    /// Returns before and after if an update was applied.
    fn poll(&mut self) -> Option<(Arc<C>, Arc<C>)>
    where
        I: TryInto<C, Error: Error + Send + Sync + 'static>,
    {
        if let Ok(updated_config) = self.sources.fetch_latest_if_stale()
            && let Some(updated_config) = updated_config
        {
            let updated_config = Arc::new(try_into_config(updated_config).ok()?);
            let current_config = self.current_config.load().clone();
            self.current_config.store(updated_config.clone());
            self.sources.commit();
            return Some((current_config, updated_config));
        }

        None
    }
}

impl<I: Flattenable + Merge, E: Evaluator<Key = I::Key>> InnerSource<I, E> {
    fn fetch_latest_if_stale(&mut self) -> FetcherResult<Option<I>> {
        let environment_fresh = self.environment.as_mut().is_none_or(|env| env.0.is_fresh());
        let all_layers_fresh = self
            .config_source_layers
            .iter()
            .all(|layer| layer.is_fresh());

        if self.retry_required || !environment_fresh || !all_layers_fresh {
            let latest = self.fetch_latest()?;
            return Ok(Some(latest));
        }

        Ok(None)
    }

    fn fetch_latest(&mut self) -> FetcherResult<I> {
        self.retry_required = true;
        self.fetch_latest_inner().inspect_err(|error| {
            tracing::error!(%error, "Failed to fetch latest config or environment");
        })
    }

    fn fetch_latest_inner(&mut self) -> FetcherResult<I> {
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

        for (layer, etag) in self.config_source_layers.iter_mut().zip(etags) {
            layer.pending_etag = Some(etag);
        }
        let environment_etag = environment_snapshot.map(|(etag, _, _)| etag);
        if let (Some(etag), Some((source, _))) = (environment_etag, self.environment.as_mut()) {
            source.pending_etag = Some(etag);
        }

        Ok(flattened_config)
    }

    fn commit(&mut self) {
        for layer in &mut self.config_source_layers {
            if let Some(etag) = layer.pending_etag.take() {
                layer.etag = etag;
            }
        }
        if let Some((source, _)) = &mut self.environment
            && let Some(etag) = source.pending_etag.take()
        {
            source.etag = etag;
        }
        self.retry_required = false;
        tracing::debug!("Applied updated config or environment");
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
    _stop: mpsc::Sender<()>,
}

impl<T> ConspiracyConfigFetcher<T> {
    fn new(initial_config: Arc<ArcSwap<T>>, stop: mpsc::Sender<()>) -> Self {
        Self {
            current_config: initial_config,
            _stop: stop,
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
        polling_interval: Duration,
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
        polling_interval: Duration,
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
        polling_interval: Duration,
        handle_restart_requested: F,
    ) -> FetcherResult<ConspiracyConfigFetcher<C>>
    where
        I: TryInto<C, Error: Error + Send + Sync> + Merge,
    {
        if polling_interval.is_zero() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "The config polling interval must be greater than zero",
            )
            .into());
        }

        let config_source_layers: Vec<SourceLayer<I>> = self
            .config_source_layers
            .into_iter()
            .map(|source| SourceLayer {
                // This isn't a very rusty way to do this, because we start with the struct in an
                // invalid state. However, we will never release the struct this way because we
                // immediately fetch from it below. Avoiding that temporary 0 for sake of pureness
                // harms readability.
                etag: Default::default(),
                pending_etag: None,
                source,
            })
            .collect();

        let environment = self.environment.map(move |(source, evaluator)| {
            (
                SourceLayer {
                    etag: Default::default(),
                    pending_etag: None,
                    source,
                },
                Flattener::new(evaluator),
            )
        });

        let mut sources = InnerSource {
            config_source_layers,
            environment,
            retry_required: true,
        };
        let current_config = Arc::new(ArcSwap::from_pointee(try_into_config(
            sources.fetch_latest()?,
        )?));
        sources.commit();
        let mut inner = InnerFetcherState {
            current_config: current_config.clone(),
            sources,
        };

        let (stop, stopped) = mpsc::channel();
        std::thread::Builder::new()
            .name("conspiracy-config".into())
            .spawn(move || {
                while let Err(mpsc::RecvTimeoutError::Timeout) =
                    stopped.recv_timeout(polling_interval)
                {
                    if let Some((before, after)) = inner.poll() {
                        handle_restart_requested(before, after);
                    }
                }
            })?;

        Ok(ConspiracyConfigFetcher::new(current_config, stop))
    }
}

fn try_into_config<C, I>(intermediate: I) -> FetcherResult<C>
where
    I: TryInto<C>,
    I::Error: Error + Send + Sync + 'static,
{
    intermediate.try_into().map_err(|error| {
        tracing::error!(%error, "Failed to convert intermediate config");
        Box::new(error) as _
    })
}
