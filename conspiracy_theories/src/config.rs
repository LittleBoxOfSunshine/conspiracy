use std::sync::Arc;

pub mod source;

/// Fetches the current state of configuration as a shared atomic snapshot. Implementors of this
/// trait use atomic copy on write semantics to optimize reads as far as possible. On typical
/// processor architectures, this will be a lock-free read. Snapshots are cheap because they are
/// shared and can be cloned without locking.
///
/// Callers should apply config updates by discarding their snapshot and requesting a new one when
/// they've reached a transactional boundary. For example:
///
/// - In a polling thread, get a new snapshot at the beginning of each iteration, keeping it for the full iteration.
/// - In an HTTP web server, get a new snapshot at the beginning of processing a request and keeping it until a response is returned.
///
/// In this way, callers get high performance and more importantly *consistent* (atomic) application
/// of config updates.
///
/// # Consistency contract
///
/// Each call must return one complete, valid snapshot. Once shared, its configuration data,
/// including transitively shared fields, must remain unchanged for the lifetime of every
/// outstanding snapshot. Updates publish a replacement rather than modifying shared data.
/// `Arc`, `Send`, and `Sync` do not enforce this semantic immutability: interior-mutable fields
/// and externally retained mutable aliases can violate it even in safe Rust.
///
/// Callers may edit detached, owned copies, but must not mutate data shared with a snapshot.
/// Retaining one snapshot defines a transaction; separate calls (including calls through
/// sub-config fetchers) may return different generations.
pub trait ConfigFetcher<T> {
    /// Get a shared copy of the currently active configuration state.
    fn latest_snapshot(&self) -> Arc<T>;
}

/// Express a config snapshot as sub-config snapshot. The purpose of this is that code can depend on
/// the subset of an app level config that's actually relevant to them. This leads to better
/// separation of concerns, lower coupling, and less boilerplate in testing without having to give
/// up the safety and consumption ease of use of static typing.
pub trait AsField<T> {
    /// Share the sub-config belonging to this snapshot, not one from a different generation.
    ///
    /// The returned data must obey the same lifetime-long immutability contract as the parent
    /// snapshot and remain valid even after the parent is dropped.
    fn share(&self) -> Arc<T>;
}

/// Enables a config struct to indicate if a restart is required.
///
/// Ultimately, it is up to the consumer of the config struct (an implementor of `ConfigFetcher`) to
/// choose to support this feature. The trait implementation will always be generated even if it
/// isn't used.
pub trait RestartRequired {
    /// Compare against another snapshot. If any `#[conspiracy(restart)]` tagged fields have changed it will
    /// return `true`.
    /// Comparing snapshots must not mutate their configuration data.
    fn restart_required(&self, other: &Self) -> bool;
}
