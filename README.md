<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Conspiracy

Safe, efficient configuration abstractions. Primary crate docs:

- [`conspiracy`](https://docs.rs/conspiracy)
- [`conspiracy_theories`](https://docs.rs/conspiracy_theories)

## Repository rulesets

The [ruleset templates](.github/rulesets) match those in
[`LittleBoxOfSunshine/.github`](https://github.com/LittleBoxOfSunshine/.github/tree/main/.github/rulesets):

- `main-history` prevents deletion and force-pushes on `main`.
- `main-pull-requests` requires pull requests, squash merges, resolved review
  threads, code-owner review when applicable, and the `build / build` status check.

These files are not applied automatically. A repository administrator must import
each JSON file in **Settings > Rules > Rulesets > New ruleset > Import a ruleset**.

## License

This project is licensed under either of

- [Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0) ([`LICENSE-APACHE`](LICENSE-APACHE))
- [MIT license](https://opensource.org/licenses/MIT) ([`LICENSE-MIT`](LICENSE-MIT))

at your option.

The [SPDX](https://spdx.dev) license identifier for this project is `MIT OR Apache-2.0`.