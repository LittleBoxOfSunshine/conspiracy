<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# conspiracy

Safe, efficient configuration abstractions.

See [docs.rs](https://docs.rs/conspiracy) for full details.

## Conditional configuration and source layers

The `cfg_flights` feature provides Cargo-style conditional keys such as
`cfg(any(region = "us-east", region = "us-west"))`. See the
[`cargo_like` module documentation](https://docs.rs/conspiracy/latest/conspiracy/flight/cargo_like/)
for a complete regional TOML configuration.

At most one flight may match at each table in a source layer; overlapping matches
are errors, not an ordering mechanism. Flights in separate tables are independent.
Each layer is flattened against the same environment snapshot, then later layers
recursively override earlier layers. Arrays and scalars are replaced.

`DiskSource::new(path, parser)` reads UTF-8 files using a caller-supplied parser,
for example `|text| serde_json::from_str::<serde_json::Value>(text)`.
The fetcher detects modification-time changes, retains the last valid snapshot on
read, parse, or flight errors, and stops its polling worker after it is dropped.
Use `ConspiracyConfigFetcherBuilder::new` to provide the required base source.

The shared flight and source traits live in `conspiracy_theories` and remain
re-exported from `conspiracy`. The `serde_json` and `toml` features enable their
format implementations in both crates; `conspiracy_theories` has no default
format dependencies.

## License

This project is licensed under either of

- [Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0) ([`LICENSE-APACHE`](LICENSE-APACHE))
- [MIT license](https://opensource.org/licenses/MIT) ([`LICENSE-MIT`](LICENSE-MIT))

at your option.

The [SPDX](https://spdx.dev) license identifier for this project is `MIT OR Apache-2.0`.