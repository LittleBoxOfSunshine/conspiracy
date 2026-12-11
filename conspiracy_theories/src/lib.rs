//! [![github]](https://github.com/LittleBoxOfSunshine/conspiracy)&ensp;[![crates-io]](https://crates.io/crates/conspiracy_theories)&ensp;[![docs-rs]](https://docs.rs/conspiracy_theories)
//!
//! [github]: https://img.shields.io/badge/github-8da0cb?style=for-the-badge&labelColor=555555&logo=github
//! [crates-io]: https://img.shields.io/badge/crates.io-fc8d62?style=for-the-badge&labelColor=555555&logo=rust
//! [docs-rs]: https://img.shields.io/badge/docs.rs-66c2a5?style=for-the-badge&labelColor=555555&logo=docs.rs
//!
//! <br>
//!
//! This is the collection of traits re-exported by the configuration crate [`conspiracy`](https://crates.io/crates/conspiracy).
//! Conspiracy is a very opinionated crate, but each component is designed to be used in isolation
//! or replaced if desired. This provides a minimal dependency for alternate implementations.
//!
//! # Shared contracts
//!
//! The [`flight`] module defines [`flight::Evaluator`], [`flight::Flattenable`],
//! and [`flight::Merge`]. The [`config::source`] module defines
//! [`config::source::TaggedSource`] and its result/version types. These contracts
//! remain re-exported by `conspiracy`.
//!
//! This crate has no default dependencies. Enable the optional `serde_json` or
//! `toml` feature for implementations on that format's `Value` type. The matching
//! `conspiracy` features forward to these implementations.

pub mod config;
pub mod feature;
pub mod flight;
