<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Configuration cache coherence

[CacheCoherence.tla](CacheCoherence.tla) specifies the polling snapshot cache in
`ConspiracyConfigFetcher`, its readers, and external source changes.
There is no LRU, key eviction, or caller-facing cache insertion API in this crate.
The relevant cache is the last successfully constructed typed configuration,
published through `ArcSwap`.

**Result:** under the contracts below, the checked model preserves complete,
immutable snapshots across arbitrary interleavings of its worker, source
updates, and readers. This is bounded model-checking evidence, not a
machine-checked proof of the Rust implementation or a claim that all cache bugs
are impossible. In particular, "no caller writes" is necessary to this argument
but does not by itself establish that the producer constructs valid snapshots.

## Contracts and implementation correspondence

The repository's [README](../README.md) describes safe configuration abstractions;
the concrete atomicity claims are in the
[crate rustdoc](../conspiracy/src/lib.rs) and
[configuration module rustdoc](../conspiracy/src/config.rs). The following
contracts supply the more precise interpretation.

| Rust contract / implementation | Model interpretation |
| --- | --- |
| [`ConfigFetcher::latest_snapshot`](../conspiracy_theories/src/config.rs): shared atomic snapshots, held across transactional scopes | `Acquire` atomically pins the published object ID. `ReadField` reads separate fields in separate steps; publication may interleave. |
| [`AsField::share`](../conspiracy_theories/src/config.rs) and [`as_shared_fetcher`](../conspiracy/src/config.rs) | `Project` pins a sub-config from an acquired root. `ReleaseRoot` does not release the sub-config. A sub-fetcher's call first obtains its own root snapshot; independent calls need not agree. |
| [`TaggedSource`](../conspiracy_theories/src/config/source.rs) | `ChangeSource` changes one external source, never the cache. `FetchEnvironment` and each `FetchLayer` capture one coherent value/token pair. Source `0` is the optional environment. |
| [`Evaluator`, `Flattenable`, `Merge`](../conspiracy_theories/src/flight.rs), [flight implementation docs](../conspiracy/src/flight.rs) | Each layer is evaluated with one captured environment. The base supplies two fields; later layers override one, preserving the other. Cells fingerprint the layer, source version, and environment used. |
| [`InnerSource::fetch_latest_inner`](../conspiracy/src/config/fetcher.rs) | `FetchEnvironment`, ordered `FetchLayer` steps, `Convert`, then `Acknowledge`. All work before conversion succeeds is private staging. |
| [`InnerFetcherState::poll`](../conspiracy/src/config/fetcher.rs) | `Publish` atomically exposes the completed candidate. Acknowledgement and publication are **separate** actions, matching their real ordering. No next poll can begin between them. |
| [Fetcher implementation rustdoc](../conspiracy/src/config/fetcher.rs): errors preserve last good state, failed updates remain stale | `Fail` can occur during environment fetch, any layer fetch/parse/flatten, or typed conversion. No failed candidate publishes or acknowledges tokens. Initial failure exposes no snapshot. |
| Worker shutdown in [fetcher implementation](../conspiracy/src/config/fetcher.rs) | `DropFetcher` prevents new acquisitions/polls but permits an in-progress refresh to complete. Previously acquired roots and sub-configs remain readable. |
| [`StaticCacheSource`](../conspiracy/src/config/source/static_source.rs), static feature fetcher, and static/closure wrappers | An unchanging source is a behavior with no `ChangeSource` for that source. Static fetchers have no subsequent `Publish`. Custom closures/fetchers must independently satisfy the snapshot contract. |

### Semantic assumptions, not type-system guarantees

1. **Transitive immutability and ownership.** After publication, no producer,
   caller, callback, source, parser, or other alias may change any reachable
   configuration data. An `Arc<Mutex<_>>` or `Arc<AtomicUsize>` can violate this
   in entirely safe Rust. `Send + Sync` means safe sharing, not unchanging data.
   `Clone` must not introduce mutable aliases that defeat snapshot isolation.
   `Arc::get_mut`/`Arc::make_mut` on an isolated value and generated
   `.compact()`/`.edited()` operations are not cache writes, provided any cloned
   user-defined leaves also preserve isolation.
2. **Well-formed sources.** A successful fetch pairs the token with exactly the
   returned value; that value is isolated from later source changes. A true
   freshness result is sound at its check point. False negatives are allowed.
   Tokens have no ordering; they are scoped to one source. In the abstraction,
   a source can switch back and forth indefinitely between token/value pairs,
   including ABA transitions. Reusing a token for *different* contents is excluded.
3. **Well-behaved construction.** Evaluation uses the supplied immutable
   environment, flattening terminates and implements the documented conditional
   semantics, merge respects precedence, and typed conversion either returns a
   valid isolated value or an error. Conversion and restart callbacks do not
   mutate existing snapshots. Flight overlap and evaluation errors are included
   in `Fail`; the flight DSL and recursive tree algorithm are not reimplemented.
4. **Synchronization and sole publisher.** `ArcSwap` load/store and `Arc`
   lifetime management satisfy their library contracts. Each fetcher has one
   sequential polling worker and no exposed publication capability. Custom
   `ConfigFetcher`, `AsField`, and closure implementations must satisfy their
   contracts themselves; wrapping them does not validate them.

The formal transition relation embodies these assumptions; TLC does not prove
them. Ordinary client actions explicitly leave `cache`, `worker`, and `source`
unchanged. Only the worker acknowledges or publishes, except in the deliberate
caller-mutation negative control.

`DiskSource` needs special care: it reads metadata before file contents and uses
mtime as the token. Concurrent in-place writes can produce a mixed file read;
different contents can have the same timestamp. Atomic file replacement with
distinguishable mtimes and an isolating parser is a sufficient writer discipline,
not something this crate enforces. The model's coherent-source assumption must
not be mistaken for verification of arbitrary filesystem writers.

## Checked invariants

| Invariant | Guarantee |
| --- | --- |
| `TypeOK` | Every stored reference is in range; versions, phases, buffers, and snapshot records have the intended shapes. |
| `ReaderStability` | A pinned root's value never changes; individually observed fields match that root, not a mix of generations. A retained sub-config remains unchanged even without its original root. |
| `ImmutableHistory` | Published objects are never subsequently modified, including objects no longer current. `sealed` is ghost state recording their contents at publication. |
| `SingleEnvironment` | All layers of every published generation used the same environment snapshot. |
| `PublishedSnapshotsValid` | Every published value equals the reference ordered merge/flatten result for its captured version vector. Unoverridden base fields survive; the last layer wins for overridden fields. |
| `NoEarlyAcknowledgement` | Before successful conversion, neither acknowledged tokens nor the current publication change. |
| `FailedRefreshPreservesCache` | Failure preserves both the last publication and the tokens from the beginning of that attempt. |
| `PublicationTracksAcknowledgement` | Tokens acknowledged while awaiting publication belong to the staged candidate; once idle, they belong to the published configuration. |

Why the argument composes: fetches and transformations change only staging;
failure discards staging; successful conversion allows acknowledgement and one
complete publication; readers acquire only published objects; no normal action
changes those objects. Thus reader operations and source updates can interleave
with construction/publication without invalidating a retained snapshot.
These are inductive proof obligations for an unbounded verification, **not**
a supplied TLAPS proof. In particular, `TypeOK` alone is not claimed to be a
sufficient strengthening for such a proof.

### Intentionally not guaranteed

- **Global source transactions or instantaneous freshness.** Environment and
  layer fetches happen at different times. Their captured version vector need
  not have existed at one global instant. Even freshness checks are separate
  steps; a source can change just after being checked. Stale-but-valid
  configurations are permitted while refreshes fail or updates race.
- **Consistency across separate snapshot calls.** Pin one root and project all
  dependent fields from it if a transaction needs a single generation.
- **Availability or convergence without additional assumptions.** The safety
  spec admits stuttering, repeated errors, shutdown, and endless source churn.
  It asserts no liveness or wall-clock freshness bound. Poll scheduling,
  fairness, eventual successful I/O/conversion, and callbacks returning would
  require a separate liveness argument.
- **A two-object memory bound.** Arbitrarily many generations can be retained
  by real callers. The finite checker bound is not a cache capacity or eviction
  policy. Objects remain in ghost history even after all modeled readers release
  them; allocation, reclamation, refcounts, machine memory ordering, restarts,
  thread-spawn failure, feature registration, and lock-free progress are outside
  this abstraction.
- **Correctness of arbitrary user code or dependencies.** Tree/DSL semantics,
  typed validation, filesystem behavior, macro expansion, and `ArcSwap` internals
  must be established separately. The model checks coherence of their composition
  under the stated contracts.

## Run the checks

Requirements: Python 3, Java 11 or newer, and the official
[`tla2tools.jar` (TLA+ tools 1.8.0)](https://github.com/tlaplus/tlaplus/releases/tag/v1.8.0).
No Rust runtime dependency is added.

```sh
python3 models/check.py --jar /path/to/tla2tools.jar
# If Java is not on PATH:
python3 models/check.py --jar /path/to/tla2tools.jar --java /path/to/bin/java
```

The runner uses temporary directories, one TLC worker, a 1 GiB Java heap, and a
nonzero exit status on any unexpected outcome. It removes temporary states and
generated configurations after each run. On failure it prints TLC's output,
including any counterexample. To keep/examine a trace directly, run TLC yourself:

```sh
java -cp /path/to/tla2tools.jar tlc2.TLC \
  -workers 1 -config models/CacheCoherence.cfg models/CacheCoherence.tla
```

The checked scenarios are:

- Two concurrent readers, two ordered layers, two versions per source, an
  environment, and two publications (initial build plus one refresh).
- The same concurrency without an environment.
- A single-layer configuration.
- One reader and three publications, permitting a sub-config to outlive its
  parent across multiple replacements.
- Four **expected counterexamples**, each enabling exactly one fault:
  caller mutation (`ReaderStability`), acknowledgement before validation
  (`NoEarlyAcknowledgement`), rereading the environment while flattening
  (`SingleEnvironment`), and publishing a mixture of old/new fields
  (`PublishedSnapshotsValid`).

Expected counterexamples are test successes only when TLC exits with its safety
violation status and names the exact intended invariant. They establish that the
checks can detect these faults, not that those faults exist in normal operation.

Two additional reachability checks run with **no fault enabled**. They require
TLC to find concurrent readers holding different generations, and a sub-config
retained without its root after two replacements and fetcher shutdown. The runner
temporarily adds the negation of each target as an invariant and requires that
specific counterexample. These witnesses guard against vacuous success from
unreachable publication, reader concurrency, or retention paths.

Reader permutations are symmetry-reduced. There are no state constraints
silently filtering out bad states. The publication limit is an explicit
exploration bound: after that many publications no new poll begins, while
sources and readers can continue indefinitely. Increase `MaxSnapshots`,
`MaxVersion`, `LayerCount`, or the reader set in
[CacheCoherence.cfg](CacheCoherence.cfg) to explore larger finite instances.
Finite successful checks do not imply correctness for all parameter values.
