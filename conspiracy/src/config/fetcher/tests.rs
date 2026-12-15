use std::{
    io,
    sync::{Mutex, mpsc},
    time::Instant,
};

use super::*;
use crate::flight::Evaluation;

const POLL_INTERVAL: NonZeroDuration = NonZeroDuration::new(Duration::from_secs(60)).unwrap();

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

    fn child(&self, _: &String) -> Option<&Self> {
        None
    }

    fn child_mut(&mut self, _: &String) -> Option<&mut Self> {
        None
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
        source: Box::new(source.clone()),
    }
}

fn state(sources: &[TestSource<Layer>]) -> InnerFetcherState<Settings, Layer, TestEvaluator> {
    let mut sources = InnerSource {
        config_source_layers: sources.iter().map(source_layer).collect(),
        environment: None,
    };
    let initial = sources.fetch_latest::<Settings>().unwrap();
    InnerFetcherState {
        current_config: Arc::new(ArcSwap::from_pointee(initial)),
        sources,
    }
}

fn snapshot_fetcher(current_config: Arc<ArcSwap<Settings>>) -> ConspiracyConfigFetcher<Settings> {
    let task = PollingTaskBuilder::new()
        .initial_delay(POLL_INTERVAL.get())
        .try_task(POLL_INTERVAL.get(), || {})
        .unwrap();
    ConspiracyConfigFetcher::new(current_config, task)
}

struct ObservedSource {
    source: TestSource<Layer>,
    polls: mpsc::Sender<Instant>,
}

impl TaggedSource<Layer> for ObservedSource {
    fn is_fresh(&self, etag: SourceEtag) -> bool {
        self.polls.send(Instant::now()).unwrap();
        self.source.is_fresh(etag)
    }

    fn fetch(&self) -> FetcherResult<(SourceEtag, Layer)> {
        self.source.fetch()
    }
}

#[test]
fn background_polling_waits_before_starting_and_retains_mutable_state() {
    let interval = Duration::from_millis(100);
    let source = TestSource::new(Layer(1));
    let (polls_tx, polls_rx) = mpsc::channel();
    let (updates_tx, updates_rx) = mpsc::channel::<(Arc<Settings>, Arc<Settings>)>();
    let started = Instant::now();
    let fetcher =
        ConspiracyConfigFetcherBuilder::<_, (), TestEvaluator>::new(Box::new(ObservedSource {
            source: source.clone(),
            polls: polls_tx,
        }))
        .build_inner(
            NonZeroDuration::new(interval).unwrap(),
            move |before, after| {
                updates_tx.send((before, after)).unwrap();
            },
        )
        .unwrap();
    let original = fetcher.latest_snapshot();
    source.update(Layer(2));

    let first_poll = polls_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(first_poll.duration_since(started) >= interval);
    let (before, after) = updates_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(Arc::ptr_eq(&before, &original));
    assert_eq!(*after, Settings(2));
    assert!(Arc::ptr_eq(&after, &fetcher.latest_snapshot()));

    source.update(Layer(3));
    let (before, after) = updates_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(*before, Settings(2));
    assert_eq!(*after, Settings(3));
    assert!(Arc::ptr_eq(&after, &fetcher.latest_snapshot()));
    assert_eq!(*original, Settings(1));

    // Exercise the public shared-fetcher bound, not just the handle's Send bound.
    let shared = crate::config::into_shared_fetcher(fetcher);
    assert_eq!(*shared.latest_snapshot(), Settings(3));
}

#[test]
fn dropping_the_fetcher_does_not_wait_for_an_in_progress_restart_handler() {
    let source = TestSource::new(Layer(1));
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let fetcher =
        ConspiracyConfigFetcherBuilder::<_, (), TestEvaluator>::new(Box::new(source.clone()))
            .build_self_restarting::<Settings, _>(
                NonZeroDuration::new(Duration::from_millis(10)).unwrap(),
                move || {
                    entered_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                },
            )
            .unwrap();
    source.update(Layer(2));
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let snapshot = fetcher.latest_snapshot();
    let state = Arc::downgrade(&fetcher.current_config);
    let (dropped_tx, dropped_rx) = mpsc::channel();
    let dropper = std::thread::spawn(move || {
        drop(fetcher);
        dropped_tx.send(()).unwrap();
    });

    let dropped = dropped_rx.recv_timeout(Duration::from_secs(1));
    release_tx.send(()).unwrap();
    dropper.join().unwrap();
    assert!(dropped.is_ok(), "drop waited for the restart handler");
    let deadline = Instant::now() + Duration::from_secs(5);
    while state.upgrade().is_some() {
        assert!(Instant::now() < deadline, "polling worker did not stop");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(*snapshot, Settings(2));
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
        .build::<Settings>(POLL_INTERVAL)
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
    let fetcher = snapshot_fetcher(state.current_config.clone());
    let original = fetcher.latest_snapshot();

    assert!(state.poll().is_none());
    assert!(Arc::ptr_eq(&original, &fetcher.latest_snapshot()));
    assert_eq!(source.fetches(), 1);
}

#[test]
fn stale_source_publishes_new_snapshot_and_preserves_old_snapshot() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    let fetcher = snapshot_fetcher(state.current_config.clone());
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
fn source_failure_preserves_snapshot_and_next_poll_recovers() {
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
fn reverting_a_failed_update_to_the_committed_version_needs_no_refresh() {
    let source = TestSource::new(Layer(1));
    let mut state = state(std::slice::from_ref(&source));
    let original = state.current_config.load_full();
    source.update(Layer(2));
    source.0.lock().unwrap().failing = true;
    assert!(state.poll().is_none());

    {
        let mut source = source.0.lock().unwrap();
        source.failing = false;
        source.value = Layer(1);
        source.etag = 1;
    }
    assert!(state.poll().is_none());
    assert!(Arc::ptr_eq(&original, &state.current_config.load_full()));
    assert_eq!(source.fetches(), 2);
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
fn polling_interval_cannot_represent_zero() {
    assert!(NonZeroDuration::new(Duration::ZERO).is_none());
}

#[cfg(feature = "serde")]
#[test]
fn nonzero_duration_serde_matches_duration_and_preserves_precision() {
    for duration in [
        Duration::from_nanos(1),
        Duration::from_secs(30),
        Duration::new(1, 500_000_000),
        Duration::MAX,
    ] {
        let interval = NonZeroDuration::new(duration).unwrap();
        let json = serde_json::to_value(interval).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "secs": duration.as_secs(),
                "nanos": duration.subsec_nanos(),
            })
        );
        assert_eq!(json, serde_json::to_value(duration).unwrap());
        assert_eq!(
            serde_json::from_value::<NonZeroDuration>(json).unwrap(),
            interval
        );
    }
}

#[cfg(feature = "serde")]
#[test]
fn nonzero_duration_serde_rejects_zero_and_invalid_durations() {
    let error = serde_json::from_str::<NonZeroDuration>(r#"{"secs":0,"nanos":0}"#).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("duration must be greater than zero")
    );

    for json in [
        r#"{"secs":-1,"nanos":0}"#,
        r#"{"secs":1.5,"nanos":0}"#,
        r#"{"secs":1}"#,
        r#"{"secs":18446744073709551615,"nanos":1000000000}"#,
        r#""30s""#,
    ] {
        assert!(serde_json::from_str::<NonZeroDuration>(json).is_err());
    }
}

#[cfg(feature = "serde")]
#[test]
fn duration_config_serde_keeps_ordinary_zero_disable_behavior() {
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Config {
        interval: NonZeroDuration,
        optional_interval: Duration,
    }

    let json = r#"{"interval":{"secs":0,"nanos":1},"optional_interval":{"secs":0,"nanos":0}}"#;
    let config: Config = serde_json::from_str(json).unwrap();
    assert_eq!(config.interval.get(), Duration::from_nanos(1));
    assert_eq!(config.optional_interval, Duration::ZERO);
    assert_eq!(serde_json::to_string(&config).unwrap(), json);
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
        .build::<Settings>(POLL_INTERVAL);
    assert!(matches!(result, Err(error) if error.to_string() == "source unavailable"));

    let result = ConspiracyConfigFetcherBuilder::<_, (), TestEvaluator>::new(Box::new(
        StaticCacheSource::new(Layer(-1)),
    ))
    .static_environment((), TestEvaluator)
    .layer(Box::new(StaticCacheSource::new(Layer(-2))))
    .build_self_restarting::<Settings, _>(POLL_INTERVAL, || {
        panic!("restart handler must not run when building fails");
    });
    assert!(matches!(result, Err(error) if error.is::<std::num::TryFromIntError>()));
}

#[test]
fn environment_failure_preserves_snapshot_and_next_poll_recovers() {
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
        .build::<Settings>(POLL_INTERVAL);

    assert!(matches!(result, Err(error) if error.to_string() == "source unavailable"));
}
