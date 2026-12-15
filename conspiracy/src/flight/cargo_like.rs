//! Cargo-style `cfg(...)` predicates for configuration keys.
//!
//! A bare name such as `cfg(canary)` checks whether the environment contains that
//! key, even if its value is empty. `cfg(region = "us-east")` compares string values.
//! Combine predicates with `all(...)`, `any(...)`, and `not(...)`; `any` expresses
//! membership in a set of names.
//!
//! Additional predicates extend Rust's `cfg` syntax:
//! - `cfg(region != "local")` is equivalent to `cfg(not(region = "local"))`,
//!   including matching when the key is missing.
//! - `cfg(region in ["us-east", "us-west"])` tests exact, case-sensitive membership.
//!   Empty lists are allowed and never match; lists may have a trailing comma.
//! - `cfg(eq_ignore_ascii_case(environment, "production"))` ignores ASCII case
//!   only; non-ASCII characters must still match exactly. The infix form
//!   `cfg(environment =~ "production")` is an alias, not a regex comparison.
//! - `cfg(matches(region, r"^us-"))` searches for a regex match. Use `^` and `$`
//!   for a whole-value match, or `(?i)` for case-insensitive regex matching.
//! - `cfg(imatches(region, r"^US-"))` enables Unicode-aware case-insensitive
//!   regex matching by default. Inline flags such as `(?-i)` can override it.
//!
//! Missing keys fail all positive tests. Strings accept `"..."` and `r"..."`;
//! backslashes are literal in both forms (Rust escape decoding is not supported).
//! Regexes use the `regex` crate's syntax and are compiled when parsing, before
//! evaluating predicates. Invalid patterns return an error even in unused branches.
//! Keys that do not start with `cfg(` are ordinary, unconditional settings.
//!
//! # Example: a regional orders service
//!
//! This TOML file uses ordinary defaults, disjoint regional groups, and independent
//! development/canary overrides. Supply environment entries such as
//! `region = "us-west"`, `environment = "production"`, and `canary = ""` through
//! the configuration fetcher's environment source.
//!
//! ```toml
//! service_name = "orders-api"
//! shutdown_timeout_seconds = 30
//!
//! [http]
//! listen_address = "0.0.0.0:8080"
//! request_timeout_seconds = 15
//!
//! [http.'cfg(region = "local")']
//! listen_address = "127.0.0.1:8080"
//!
//! [database]
//! endpoint = "https://db.global.example.com"
//! pool_size = 20
//!
//! [database.'cfg(any(region = "us-east", region = "us-west"))']
//! endpoint = "https://db.us.example.com"
//!
//! [database.'cfg(any(region = "eu-west", region = "eu-central"))']
//! endpoint = "https://db.eu.example.com"
//!
//! [logging]
//! level = "info"
//! [logging.'cfg(environment = "development")']
//! level = "debug"
//!
//! [telemetry]
//! sample_rate = 0.05
//! [telemetry.'cfg(all(canary, not(region = "local")))']
//! sample_rate = 1.0
//! ```
//!
//! Flights setting the same key at the same table must be mutually exclusive; see the
//! [good and bad overlap examples](super) before adding another regional override.

use std::{collections::HashMap, hash::Hash};

use pest::{Parser, iterators::Pair};
use regex::{Regex, RegexBuilder};

use crate::flight::{Evaluation, Evaluator};

/// Evaluates `cfg(...)` keys against environment entries.
///
/// Other keys are unconditional. A conditional key must contain one complete
/// expression; malformed expressions and trailing input return an evaluation error.
#[derive(Default)]
pub struct CargoLikeEvaluator {}

#[derive(Debug)]
enum Predicate {
    All(Vec<Predicate>),
    Any(Vec<Predicate>),
    Not(Box<Predicate>),
    MatchValue {
        ident: String,
        value: Option<String>,
    },
    In {
        ident: String,
        values: Vec<String>,
    },
    EqIgnoreAsciiCase {
        ident: String,
        value: String,
    },
    Matches {
        ident: String,
        regex: Regex,
    },
}

impl Predicate {
    fn evaluate(&self, env: &HashMap<String, String>) -> bool {
        match self {
            Predicate::All(children) => children.iter().all(|child| child.evaluate(env)),
            Predicate::Any(children) => children.iter().any(|child| child.evaluate(env)),
            Predicate::Not(child) => !child.evaluate(env),
            Predicate::MatchValue { ident, value } => match (env.get(ident), value) {
                (None, _) => false,
                // If no value is specified, just check for existence
                (Some(_env_val), None) => true,
                (Some(env_val), Some(expected_val)) => env_val == expected_val,
            },
            Predicate::In { ident, values } => {
                env.get(ident).is_some_and(|value| values.contains(value))
            }
            Predicate::EqIgnoreAsciiCase { ident, value } => env
                .get(ident)
                .is_some_and(|actual| actual.eq_ignore_ascii_case(value)),
            Predicate::Matches { ident, regex } => {
                env.get(ident).is_some_and(|value| regex.is_match(value))
            }
        }
    }
}

impl CargoLikeEvaluator {
    fn parse_cfg_expr(pair: Pair<Rule>) -> Result<Predicate, Box<pest::error::Error<Rule>>> {
        Ok(match pair.as_rule() {
            Rule::all => {
                let children = pair
                    .into_inner()
                    .map(Self::parse_cfg_expr)
                    .collect::<Result<_, _>>()?;
                Predicate::All(children)
            }
            Rule::any => {
                let children = pair
                    .into_inner()
                    .map(Self::parse_cfg_expr)
                    .collect::<Result<_, _>>()?;
                Predicate::Any(children)
            }
            Rule::not => {
                let child = pair.into_inner().next();
                let child = child.expect("not always has 1 child predicate");

                Predicate::Not(Box::new(Self::parse_cfg_expr(child)?))
            }
            Rule::match_value => {
                let mut inner = pair.into_inner();

                Predicate::MatchValue {
                    ident: {
                        let pair = inner.next().expect("match_value always has ident");
                        match pair.as_rule() {
                            Rule::ident => pair.as_str().to_string(),
                            _ => {
                                panic!("Unexpected rule: {:?}", pair.as_rule());
                            }
                        }
                    },
                    value: inner.next().map(Self::string_value),
                }
            }
            Rule::not_equal
            | Rule::membership
            | Rule::eq_ignore_ascii_case
            | Rule::matches
            | Rule::imatches => {
                let rule = pair.as_rule();
                let mut inner = pair.into_inner();
                let ident = inner
                    .next()
                    .expect("predicate has an identifier")
                    .as_str()
                    .to_string();
                match rule {
                    Rule::membership => Predicate::In {
                        ident,
                        values: inner.map(Self::string_value).collect(),
                    },
                    Rule::not_equal => Predicate::Not(Box::new(Predicate::MatchValue {
                        ident,
                        value: Some(Self::string_value(
                            inner.next().expect("inequality has a value"),
                        )),
                    })),
                    Rule::eq_ignore_ascii_case => Predicate::EqIgnoreAsciiCase {
                        ident,
                        value: Self::string_value(inner.next().expect("comparison has a value")),
                    },
                    Rule::matches | Rule::imatches => {
                        let pattern = inner.next().expect("matches has a pattern");
                        let regex = RegexBuilder::new(&Self::string_value(pattern.clone()))
                            .case_insensitive(rule == Rule::imatches)
                            .build()
                            .map_err(|error| {
                                Box::new(pest::error::Error::new_from_span(
                                    pest::error::ErrorVariant::CustomError {
                                        message: format!("invalid regex: {error}"),
                                    },
                                    pattern.as_span(),
                                ))
                            })?;
                        Predicate::Matches { ident, regex }
                    }
                    _ => unreachable!(),
                }
            }
            Rule::ident => Predicate::MatchValue {
                ident: pair.as_str().to_string(),
                value: None,
            },
            // Silent rules + cfg_expr (which was already parsed at entry level)
            // ident and value_string are hit, but as inner details of match_value.
            _ => {
                panic!("Unexpected rule: {:?}", pair.as_rule());
            }
        })
    }

    fn string_value(pair: Pair<Rule>) -> String {
        let literal = pair.as_str();
        let quoted = literal.strip_prefix('r').unwrap_or(literal);
        quoted[1..quoted.len() - 1].to_string()
    }
}

#[derive(pest_derive::Parser)]
#[grammar = "cargo_like_cfg.pest"]
struct CargoCfgLikeParser;

impl Evaluator for CargoLikeEvaluator {
    type Key = String;
    type Environment = HashMap<String, String>;
    type Error = pest::error::Error<Rule>;

    fn evaluate(
        &self,
        environment: &Self::Environment,
        key: &Self::Key,
    ) -> Evaluation<Self::Error> {
        if key.starts_with("cfg(") {
            match CargoCfgLikeParser::parse(Rule::cfg_expr, key) {
                Ok(mut pairs) => {
                    let pair = pairs
                        .next()
                        .expect("cfg_expr always has a parsed expression")
                        .into_inner()
                        .next()
                        .expect("cfg_expr always has 1 child predicate");
                    Evaluation::Conditional(
                        Self::parse_cfg_expr(pair)
                            .map(|predicate| predicate.evaluate(environment))
                            .map_err(|error| *error),
                    )
                }
                Err(e) => Evaluation::Conditional(Err(e)),
            }
        } else {
            Evaluation::Unconditional
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "toml")]
    fn documented_toml(source: &str) -> Vec<toml::Value> {
        let docs = source
            .lines()
            .filter_map(|line| line.strip_prefix("//! "))
            .collect::<Vec<_>>()
            .join("\n");
        docs.split("```toml\n")
            .skip(1)
            .map(|block| toml::from_str(block.split("```").next().unwrap()).unwrap())
            .collect()
    }

    #[cfg(feature = "toml")]
    #[test]
    fn documented_regional_sample_and_overlap_examples_match_the_contract() {
        let sample = documented_toml(include_str!("cargo_like.rs")).remove(0);
        for (region, endpoint) in [
            ("us-east", "https://db.us.example.com"),
            ("us-west", "https://db.us.example.com"),
            ("eu-west", "https://db.eu.example.com"),
            ("eu-central", "https://db.eu.example.com"),
            ("local", "https://db.global.example.com"),
            ("ap-south", "https://db.global.example.com"),
        ] {
            let environment = HashMap::from([
                ("region".into(), region.into()),
                ("environment".into(), "development".into()),
                ("canary".into(), String::new()),
            ]);
            let mut config = sample.clone();
            crate::flight::Flattener::new(CargoLikeEvaluator::default())
                .flatten(&environment, &mut config)
                .unwrap();
            assert_eq!(config["database"]["endpoint"].as_str(), Some(endpoint));
            assert_eq!(config["logging"]["level"].as_str(), Some("debug"));
            assert_eq!(config["database"]["pool_size"].as_integer(), Some(20));
            assert_eq!(config["service_name"].as_str(), Some("orders-api"));
            assert_eq!(
                config["telemetry"]["sample_rate"].as_float(),
                Some(if region == "local" { 0.05 } else { 1.0 })
            );
        }

        let mut examples = documented_toml(include_str!("../flight.rs")).into_iter();
        let environment = HashMap::from([("region".into(), "us-east".into())]);
        let flattener = crate::flight::Flattener::new(CargoLikeEvaluator::default());
        flattener
            .flatten(&environment, &mut examples.next().unwrap())
            .unwrap();
        assert!(matches!(
            flattener.flatten(&environment, &mut examples.next().unwrap()),
            Err(crate::flight::FlattenError::OverlappingFlights)
        ));
    }

    fn environment() -> HashMap<String, String> {
        HashMap::from([
            ("region".into(), "west".into()),
            ("enabled".into(), String::new()),
        ])
    }

    #[test]
    fn ordinary_keys_are_unconditional() {
        for key in ["", "region", "configuration", "cfg", "cfg_enabled"] {
            assert!(matches!(
                CargoLikeEvaluator::default().evaluate(&environment(), &key.into()),
                Evaluation::Unconditional
            ));
        }
    }

    #[test]
    fn evaluates_presence_values_and_nested_logic() {
        for (key, expected) in [
            ("cfg(enabled)", true),
            ("cfg(missing)", false),
            ("cfg(region = \"west\")", true),
            ("cfg(region = \"east\")", false),
            ("cfg(missing = \"west\")", false),
            ("cfg(enabled = \"\")", true),
            ("cfg(not(missing))", true),
            ("cfg(not(enabled))", false),
            ("cfg(all(enabled, region = \"west\",))", true),
            ("cfg(all(enabled, missing))", false),
            ("cfg(any(missing, enabled))", true),
            ("cfg(any(missing, region = \"east\"))", false),
            (
                "cfg(all(enabled, any(region = \"east\", not(missing))))",
                true,
            ),
            ("cfg(\n all(\t enabled, region = \"west\" )\n)", true),
            ("cfg(alligator)", false),
        ] {
            match CargoLikeEvaluator::default().evaluate(&environment(), &key.into()) {
                Evaluation::Conditional(Ok(actual)) => assert_eq!(actual, expected, "{key}"),
                _ => panic!("expected a valid conditional: {key}"),
            }
        }
    }

    #[test]
    fn evaluates_extended_predicates() {
        let environment = HashMap::from([
            ("region".into(), "us-west".into()),
            ("environment".into(), "PRODUCTION".into()),
            ("empty".into(), String::new()),
            ("unicode".into(), "ÉTÉ".into()),
            ("digits".into(), "123".into()),
        ]);
        for (key, expected) in [
            (r#"cfg(region != "local")"#, true),
            (r#"cfg(region != "us-west")"#, false),
            (r#"cfg(missing != "local")"#, true),
            (r#"cfg(empty != "")"#, false),
            (r#"cfg(region in ["us-east", "us-west"])"#, true),
            (r#"cfg(region in ["us-east", "us-west",])"#, true),
            (r#"cfg(region in ["US-WEST"])"#, false),
            (r#"cfg(region in [])"#, false),
            (r#"cfg(missing in [""])"#, false),
            (r#"cfg(empty in [""])"#, true),
            (
                r#"cfg(eq_ignore_ascii_case(environment, "production"))"#,
                true,
            ),
            (
                r#"cfg(eq_ignore_ascii_case(environment, "staging"))"#,
                false,
            ),
            (r#"cfg(eq_ignore_ascii_case(missing, ""))"#, false),
            (r#"cfg(eq_ignore_ascii_case(empty, ""))"#, true),
            (r#"cfg(eq_ignore_ascii_case(unicode, "été"))"#, false),
            (r#"cfg(eq_ignore_ascii_case(unicode, "ÉtÉ"))"#, true),
            (r#"cfg(environment =~ "production")"#, true),
            (r#"cfg(environment=~r"production")"#, true),
            (r#"cfg(environment =~ "staging")"#, false),
            (r#"cfg(missing =~ "")"#, false),
            (r#"cfg(empty =~ "")"#, true),
            (r#"cfg(unicode =~ "été")"#, false),
            (r#"cfg(unicode =~ "ÉtÉ")"#, true),
            (r#"cfg(region =~ "^us-")"#, false),
            (
                r#"cfg(all(environment =~ "production", not(region =~ "local")))"#,
                true,
            ),
            (r#"cfg(environment = "production")"#, false),
            (r#"cfg(matches(region, r"^us-"))"#, true),
            (r#"cfg(matches(region, "west"))"#, true),
            (r#"cfg(matches(region, r"^west$"))"#, false),
            (r#"cfg(matches(region, r"^US-"))"#, false),
            (r#"cfg(matches(region, r"(?i)^US-"))"#, true),
            (r#"cfg(matches(missing, r".*"))"#, false),
            (r#"cfg(matches(empty, r"^$"))"#, true),
            (r#"cfg(matches(digits, r"^\d+$"))"#, true),
            (r#"cfg(imatches(region, r"^US-"))"#, true),
            (r#"cfg(imatches(region, "WEST"))"#, true),
            (r#"cfg(imatches(region, r"^EU-"))"#, false),
            (r#"cfg(imatches(missing, r".*"))"#, false),
            (r#"cfg(imatches(empty, r"^$"))"#, true),
            (r#"cfg(imatches(unicode, r"^été$"))"#, true),
            (r#"cfg(imatches(region, r"(?-i)^US-"))"#, false),
            (
                r#"cfg(all(imatches(region, "^US-"), not(imatches(region, "^EU-"))))"#,
                true,
            ),
            (r#"cfg(region = r"us-west")"#, true),
            (
                r#"cfg(all(region != "local", region in ["us-east", "us-west"], eq_ignore_ascii_case(environment, "production"), matches(region, r"^us-")))"#,
                true,
            ),
            (
                r#"cfg(not(any(region in ["us-west"], matches(region, "^eu-"))))"#,
                false,
            ),
        ] {
            match CargoLikeEvaluator::default().evaluate(&environment, &key.into()) {
                Evaluation::Conditional(Ok(actual)) => assert_eq!(actual, expected, "{key}"),
                Evaluation::Conditional(Err(error)) => panic!("{key}: {error}"),
                _ => panic!("expected a valid conditional: {key}"),
            }
        }
    }

    #[test]
    fn invalid_regexes_return_errors_even_in_short_circuited_branches() {
        for key in [
            r#"cfg(matches(region, r"["))"#,
            r#"cfg(matches(missing, r"["))"#,
            r#"cfg(any(enabled, matches(region, r"[")))"#,
            r#"cfg(all(missing, matches(region, r"[")))"#,
            r#"cfg(imatches(region, r"["))"#,
            r#"cfg(imatches(missing, r"["))"#,
            r#"cfg(any(enabled, imatches(region, r"[")))"#,
        ] {
            match CargoLikeEvaluator::default().evaluate(&environment(), &key.into()) {
                Evaluation::Conditional(Err(error)) => {
                    assert!(error.to_string().contains("invalid regex:"), "{error}");
                    assert!(matches!(
                        error.location,
                        pest::error::InputLocation::Span(_)
                    ));
                }
                _ => panic!("expected an invalid regex error: {key}"),
            }
        }
    }

    #[cfg(feature = "toml")]
    #[test]
    fn extended_predicates_promote_and_drop_config_sections() {
        let mut config: toml::Value = toml::from_str(
            r#"
            [service]
            endpoint = "default"
            [service.'cfg(all(region != "local", region in ["us-east", "us-west"], eq_ignore_ascii_case(environment, "production"), matches(region, r"^us-")))']
            endpoint = "regional"
            "#,
        )
        .unwrap();
        let original = config.clone();
        let flattener = crate::flight::Flattener::new(CargoLikeEvaluator::default());
        let environment = HashMap::from([
            ("region".into(), "us-west".into()),
            ("environment".into(), "PRODUCTION".into()),
        ]);
        flattener.flatten(&environment, &mut config).unwrap();
        assert_eq!(config["service"]["endpoint"].as_str(), Some("regional"));
        assert_eq!(config["service"].as_table().unwrap().len(), 1);

        config = original;
        flattener.flatten(&HashMap::new(), &mut config).unwrap();
        assert_eq!(config["service"]["endpoint"].as_str(), Some("default"));
        assert_eq!(config["service"].as_table().unwrap().len(), 1);
    }

    #[test]
    fn rejects_malformed_and_partially_parsed_conditions() {
        for key in [
            "cfg()",
            "cfg(enabled",
            "cfg(region = west)",
            "cfg(not(enabled, missing))",
            "cfg(unknown(enabled))",
            "cfg(enabled)trailing",
            "cfg(enabled))",
            r#"cfg(region != west)"#,
            r#"cfg(environment =~ production)"#,
            r#"cfg(environment =~)"#,
            r#"cfg(region in "west")"#,
            r#"cfg(region in [,])"#,
            r#"cfg(region in ["west",,])"#,
            r#"cfg(region in ["west", missing])"#,
            r#"cfg(eq_ignore_ascii_case(region))"#,
            r#"cfg(eq_ignore_ascii_case(region, "west", "east"))"#,
            r#"cfg(matches(region))"#,
            r#"cfg(imatches(region))"#,
            r#"cfg(imatches(region, "^US-", "extra"))"#,
            r#"cfg(imatches(region, "^US-"))trailing"#,
            r#"cfg(matches(region, r"^us-"))trailing"#,
            r#"cfg(matches(region, r"unterminated))"#,
        ] {
            assert!(
                matches!(
                    CargoLikeEvaluator::default().evaluate(&environment(), &key.into()),
                    Evaluation::Conditional(Err(_))
                ),
                "{key}"
            );
        }
    }
}
