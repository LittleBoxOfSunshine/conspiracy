<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# conspiracy_theories

Traits used by [conspiracy](https://docs.rs/conspiracy) and [conspiracy_macros](https://docs.rs/conspiracy_macros)
crates.

See [docs.rs](https://docs.rs/conspiracy_macros) for full details.

The `flight` module defines `Evaluator`, `Flattenable`, and `Merge`, while
`config::source` defines `TaggedSource` and its result/version types. These
contracts have no default dependencies. Enable the optional `serde_json` or
`toml` feature for implementations on that format's `Value` type.

## License

This project is licensed under either of

- [Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0) ([`LICENSE-APACHE`](LICENSE-APACHE))
- [MIT license](https://opensource.org/licenses/MIT) ([`LICENSE-MIT`](LICENSE-MIT))

at your option.

The [SPDX](https://spdx.dev) license identifier for this project is `MIT OR Apache-2.0`.