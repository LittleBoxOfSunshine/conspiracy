<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# conspiracy

Safe, efficient configuration abstractions.

See [docs.rs](https://docs.rs/conspiracy) for full details.

## Conditional configuration and reloads

The `flight` module supports JSON and TOML sections keyed by Cargo-like predicates:

```json
{
  "port": 80,
  "cfg(region = \"west\")": { "port": 8080 }
}
```

`ConspiracyConfigFetcherBuilder` combines sources, evaluates predicates against an environment,
merges layers, and publishes typed atomic snapshots. Later layers override earlier layers;
matching sections recursively override defaults, while arrays and scalars are replaced.
Use explicit layers when multiple matching sections need a defined precedence.

Use `StaticCacheSource` for in-memory values or
`DiskSource::new(path, |text| serde_json::from_str::<serde_json::Value>(text))`
(`DiskSource::new(path, |text| toml::from_str::<toml::Value>(text))` for TOML) for UTF-8 files.
File updates must have distinct modification times;
atomic replacement is recommended. Implement `TryFrom` for the format value to deserialize
your config type. The `flight::cargo_like` module documentation contains a complete example.

Reload errors retain the last good snapshot, are logged through `tracing`, and leave
freshness tags unchanged. Each scheduled poll makes at most one refresh attempt;
an update that remains stale will be considered again on the next poll.
Restart-required changes can invoke an application-provided callback via
`build_self_restarting`; without a callback they produce a warning. Dropping the fetcher
stops polling after in-progress work completes.
Both builder methods require `config::fetcher::NonZeroDuration`, constructed with
`NonZeroDuration::new(duration)`. It returns `None` for zero; validate runtime input
before passing the interval to the builder.

The default features are `cfg_flights`, `serde_json`, and `toml`; each can be disabled independently.

## License

This project is licensed under either of

- [Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0) ([`LICENSE-APACHE`](LICENSE-APACHE))
- [MIT license](https://opensource.org/licenses/MIT) ([`LICENSE-MIT`](LICENSE-MIT))

at your option.

The [SPDX](https://spdx.dev) license identifier for this project is `MIT OR Apache-2.0`.