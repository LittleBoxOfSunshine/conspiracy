use std::{io, sync::Mutex};

use super::*;
use crate::flight::Evaluation;

#[derive(Clone)]
struct Layer(i32);

impl Flattenable for Layer {
    type Key = String;

    fn children_keys(&self) -> Option<impl Iterator<Item = &String>> {
        None::<std::iter::Empty<&String>>
    }

    fn children_values_mut(&mut self) -> Option<impl Iterator<Item = &mut Self>> {
        None::<std::iter::Empty<&mut Self>>
    }

    fn promote_child(&mut self, _: &String) {
        unreachable!("test layers have no children")
    }

    fn drop_child(&mut self, _: &String) {
        unreachable!("test layers have no children")
    }
}

impl Merge for Layer {
    fn overriding_merge(&mut self, other: Self) {
        *self = other;
    }
}

#[derive(Debug, PartialEq)]
struct Settings(u32);

impl TryFrom<Layer> for Settings {
    type Error = std::num::TryFromIntError;

    fn try_from(layer: Layer) -> Result<Self, Self::Error> {
        Ok(Self(layer.0.try_into()?))
    }
}

impl RestartRequired for Settings {
    fn restart_required(&self, after: &Self) -> bool {
        self != after
    }
}

struct TestEvaluator;

impl Evaluator for TestEvaluator {
    type Key = String;
    type Environment = ();
    type Error = io::Error;

    fn evaluate(&self, _: &(), _: &String) -> Evaluation<Self::Error> {
        unreachable!("test layers have no keys")
    }
}

#[derive(Clone)]
struct TestSource<T>(Arc<Mutex<SourceState<T>>>);

struct SourceState<T> {
    value: T,
    etag: SourceEtag,
    fetches: usize,
    failing: bool,
}

impl<T> TestSource<T> {
    fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(SourceState {
            value,
            etag: 1,
            fetches: 0,
            failing: false,
        })))
    }

    fn update(&self, value: T) {
        let mut state = self.0.lock().unwrap();
        state.value = value;
        state.etag += 1;
    }

    fn fetches(&self) -> usize {
        self.0.lock().unwrap().fetches
    }
}

impl<T: Clone> TaggedSource<T> for TestSource<T> {
    fn is_fresh(&self, etag: SourceEtag) -> bool {
        self.0.lock().unwrap().etag == etag
    }

    fn fetch(&self) -> FetcherResult<(SourceEtag, T)> {
        let mut state = self.0.lock().unwrap();
        state.fetches += 1;
        if state.failing {
            return Err(io::Error::other("source unavailable").into());
        }
        Ok((state.etag, state.value.clone()))
    }
}

fn source_layer<T: Clone + Send + 'static>(source: &TestSource<T>) -> SourceLayer<T> {
    SourceLayer {
        etag: 0,
        pending_etag: None,
        source: Box::new(source.clone()),
    }
}

fn state(sources: &[TestSource<Layer>]) -> InnerFetcherState<Settings, Layer, TestEvaluator> {
    let mut sources = InnerSource {
        config_source_layers: sources.iter().map(source_layer).collect(),
        environment: None,
        retry_required: true,
    };
    let initial: Settings = sources.fetch_latest().unwrap().try_into().unwrap();
    sources.commit();
    InnerFetcherState {
        current_config: Arc::new(ArcSwap::from_pointee(initial)),
        sources,
    }
}

#[test]
fn all_layers_use_one_environment_snapshot_and_failed_fetches_remain_stale() {
    let sources = [TestSource::new(Layer(1)), TestSource::new(Layer(2))];
    let mut state = state(&sources);
    let environment = TestSource::new(Arc::new(()));
    state.sources.environment = Some((source_layer(&environment), Flattener::new(TestEvaluator)));
    sources[1].0.lock().unwrap().failing = true;

    assert!(state.poll().is_none());
    assert_eq!(environment.fetches(), 1);
    assert_eq!(**state.current_config.load(), Settings(2));

    sources[1].0.lock().unwrap().failing = false;
    assert!(state.poll().is_some());
    assert_eq!(environment.fetches(), 2);
    assert!(state.poll().is_none());
}

#[test]
fn dropping_the_fetcher_releases_the_polling_worker() {
    let source = TestSource::new(Layer(1));
    let fetcher = ConspiracyConfigFetcherBuilder::<_, (), TestEvaluator>::new(Box::new(source))
        .build::<Settings>(Duration::from_secs(60))
        .unwrap();
    let state = Arc::downgrade(&fetcher.current_config);
    drop(fetcher);

    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while state.upgrade().is_some() {
        assert!(
            std::time::Instant::now() < deadline,
            "polling worker did not stop"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn fresh_sources_preserve_snapshot_without_refetching() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    let fetcher = ConspiracyConfigFetcher::new(state.current_config.clone(), mpsc::channel().0);
    let original = fetcher.latest_snapshot();

    assert!(state.poll().is_none());
    assert!(Arc::ptr_eq(&original, &fetcher.latest_snapshot()));
    assert_eq!(source.fetches(), 1);
}

#[test]
fn stale_source_publishes_new_snapshot_and_preserves_old_snapshot() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    let fetcher = ConspiracyConfigFetcher::new(state.current_config.clone(), mpsc::channel().0);
    let original = fetcher.latest_snapshot();
    source.update(Layer(2));

    let (before, after) = state.poll().unwrap();

    assert!(Arc::ptr_eq(&before, &original));
    assert_eq!(*original, Settings(1));
    assert_eq!(*after, Settings(2));
    assert!(Arc::ptr_eq(&after, &fetcher.latest_snapshot()));
    assert!(state.poll().is_none());
    assert_eq!(source.fetches(), 2);
}

#[test]
fn layers_are_refetched_in_order_and_last_layer_wins() {
    let base = TestSource::new(Layer(1));
    let middle = TestSource::new(Layer(2));
    let top = TestSource::new(Layer(3));
    let sources = [base, middle, top];
    let mut state = state(&sources);
    assert_eq!(**state.current_config.load(), Settings(3));

    sources[0].update(Layer(4));
    let (_, after) = state.poll().unwrap();
    assert_eq!(*after, Settings(3));
    assert!(sources.iter().all(|source| source.fetches() == 2));

    sources[2].update(Layer(5));
    let (_, after) = state.poll().unwrap();
    assert_eq!(*after, Settings(5));
}

#[test]
fn source_failure_preserves_snapshot_and_is_retried() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    let original = state.current_config.load_full();
    source.update(Layer(2));
    source.0.lock().unwrap().failing = true;

    assert!(state.poll().is_none());
    assert!(Arc::ptr_eq(&original, &state.current_config.load_full()));

    source.0.lock().unwrap().failing = false;
    let (_, after) = state.poll().unwrap();
    assert_eq!(*after, Settings(2));
    assert_eq!(source.fetches(), 3);
}

#[test]
fn failed_attempt_is_retried_even_if_sources_report_fresh_again() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    source.update(Layer(2));
    source.0.lock().unwrap().failing = true;
    assert!(state.poll().is_none());

    {
        let mut source = source.0.lock().unwrap();
        source.failing = false;
        source.etag = 1;
    }
    let (_, after) = state.poll().unwrap();
    assert_eq!(*after, Settings(2));
    assert_eq!(source.fetches(), 3);
    assert!(state.poll().is_none());
}

#[test]
fn conversion_failure_does_not_consume_source_or_environment_tags() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    let environment = TestSource::new(Arc::new(()));
    state.sources.environment = Some((source_layer(&environment), Flattener::new(TestEvaluator)));
    assert!(state.poll().is_some());
    let original = state.current_config.load_full();
    source.update(Layer(-1));
    environment.update(Arc::new(()));

    assert!(state.poll().is_none());
    assert!(Arc::ptr_eq(&original, &state.current_config.load_full()));
    assert_eq!(state.sources.config_source_layers[0].etag, 1);
    assert_eq!(state.sources.environment.as_ref().unwrap().0.etag, 1);
    assert!(state.poll().is_none());
    assert_eq!(source.fetches(), 4);

    source.0.lock().unwrap().value = Layer(2);
    let (_, after) = state.poll().unwrap();
    assert_eq!(*after, Settings(2));
    assert_eq!(state.sources.config_source_layers[0].etag, 2);
    assert_eq!(state.sources.environment.as_ref().unwrap().0.etag, 2);
    assert!(state.poll().is_none());
}

#[test]
fn builder_rejects_zero_polling_interval_before_fetching() {
    let source = TestSource::new(Layer(1));
    let result =
        ConspiracyConfigFetcherBuilder::<_, (), TestEvaluator>::new(Box::new(source.clone()))
            .build::<Settings>(Duration::ZERO);
    assert!(matches!(
        result,
        Err(error) if error.downcast_ref::<io::Error>()
            .is_some_and(|error| error.kind() == io::ErrorKind::InvalidInput)
    ));
    assert_eq!(source.fetches(), 0);
}

#[test]
fn conversion_failure_preserves_snapshot_and_later_update_recovers() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    let original = state.current_config.load_full();
    source.update(Layer(-1));

    assert!(state.poll().is_none());
    assert!(Arc::ptr_eq(&original, &state.current_config.load_full()));

    source.update(Layer(2));
    let (before, after) = state.poll().unwrap();
    assert!(Arc::ptr_eq(&before, &original));
    assert_eq!(*after, Settings(2));
}

#[test]
fn environment_changes_refresh_otherwise_fresh_config() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    let environment = TestSource::new(Arc::new(()));
    state.sources.environment = Some((source_layer(&environment), Flattener::new(TestEvaluator)));

    assert!(state.poll().is_some());
    assert!(state.poll().is_none());
    assert_eq!(environment.fetches(), 1);
    assert_eq!(source.fetches(), 2);

    environment.update(Arc::new(()));
    assert!(state.poll().is_some());
    assert_eq!(environment.fetches(), 2);
    assert_eq!(source.fetches(), 3);
}

#[test]
fn builder_propagates_initial_source_and_conversion_errors() {
    let source = TestSource::new(Layer(1));
    source.0.lock().unwrap().failing = true;
    let result = ConspiracyConfigFetcherBuilder::<_, (), TestEvaluator>::new(Box::new(source))
        .build::<Settings>(Duration::from_secs(60));
    assert!(matches!(result, Err(error) if error.to_string() == "source unavailable"));

    let result = ConspiracyConfigFetcherBuilder::<_, (), TestEvaluator>::new(Box::new(
        StaticCacheSource::new(Layer(-1)),
    ))
    .static_environment((), TestEvaluator)
    .layer(Box::new(StaticCacheSource::new(Layer(-2))))
    .build_self_restarting::<Settings, _>(Duration::from_secs(60), || {
        panic!("restart handler must not run when building fails");
    });
    assert!(matches!(result, Err(error) if error.is::<std::num::TryFromIntError>()));
}

#[test]
fn environment_failure_preserves_snapshot_and_is_retried() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    let original = state.current_config.load_full();
    let environment = TestSource::new(Arc::new(()));
    environment.0.lock().unwrap().failing = true;
    state.sources.environment = Some((source_layer(&environment), Flattener::new(TestEvaluator)));
    source.update(Layer(2));

    assert!(state.poll().is_none());
    assert!(Arc::ptr_eq(&original, &state.current_config.load_full()));

    environment.0.lock().unwrap().failing = false;
    let (_, after) = state.poll().unwrap();
    assert_eq!(*after, Settings(2));
    assert_eq!(environment.fetches(), 2);
}

#[test]
fn builder_propagates_initial_environment_error() {
    let environment = TestSource::new(Arc::new(()));
    environment.0.lock().unwrap().failing = true;

    let result = ConspiracyConfigFetcherBuilder::new(Box::new(StaticCacheSource::new(Layer(1))))
        .environment(Box::new(environment), TestEvaluator)
        .build::<Settings>(Duration::from_secs(60));

    assert!(matches!(result, Err(error) if error.to_string() == "source unavailable"));
}
