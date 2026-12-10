use std::{sync::Arc, time::Duration};

use conspiracy::config::{
    AsField, RestartRequired, SharedConfigFetcher, as_shared_fetcher, config_enum, config_struct,
    shared_fetcher_from_fn, shared_fetcher_from_static,
};
use conspiracy_macros::{full_serde, full_serde_as};
use serde_with::{DurationMilliSeconds, DurationSeconds};

mod wrapper {
    use conspiracy_macros::config_struct;
    // Confirm pub(super) can be passed. This can't be used in the root module of the test.
    config_struct!(
        pub(crate) struct Foo {
            e: #[derive(Default)] pub(super) struct Bar {
                f: #[derive(Default)] struct Cow {
                    foo: u32,
                }
            }
        }
    );
}

config_struct!(
    pub struct ConfigA {
        foo: u32,
        bar: struct ConfigB {
            foo: u32,
            bar: pub struct ConfigC {
                foo: u32,
                bar: u32,
            }
        },
        d: pub(crate) struct ConfigD {
            e: pub struct ConfigE {
                f: struct ConfigF {
                    foo: String,
                }
            }
        }
    }
);

config_struct!(
    #[full_serde_as]
    #[serde(deny_unknown_fields)]
    pub struct WithAttributesTest {
        #[serde(default)]
        foo: u32,
        nested_no_attributes:
            #[full_serde]
            pub struct NestedWithoutAttributes {
                #[conspiracy(restart)]
                bar: u32,
                #[conspiracy(restart)]
                nested_with_attributes:
                    #[full_serde_as]
                    #[serde(rename_all = "camelCase")]
                    pub struct NestedWithAttributes {
                        #[serde_as(as = "DurationMilliSeconds")]
                        pub timeout: Duration,
                },
                #[conspiracy(restart)]
                only_struct_level_restart:
                    #[full_serde]
                    pub struct OnlyStructLevelRestart {
                        foo: u32,
                }
        },
        #[serde_as(as = "DurationSeconds")]
        timeout: Duration,
    }
);

fn with_attributes_base() -> WithAttributesTest {
    WithAttributesTest {
        foo: 0,
        nested_no_attributes: Arc::new(NestedWithoutAttributes {
            bar: 0,
            nested_with_attributes: Arc::new(NestedWithAttributes {
                timeout: Default::default(),
            }),
            only_struct_level_restart: Arc::new(OnlyStructLevelRestart { foo: 0 }),
        }),
        timeout: Default::default(),
    }
}

#[test]
fn compact_attribute_passthrough() {
    wrapper::Bar::default().compact().arcify();
}

config_struct! {
    struct Server {
        #[conspiracy(restart)]
        mode: #[derive(Default)] enum Mode {
            #[default]
            Offline,
            Online(enum Transport {
                Tcp(u16, struct Policy {
                    limits: struct Limits {
                        #[conspiracy(restart)]
                        maximum: usize,
                    },
                }),
            }),
        },
        revision: u32,
    }
}

#[test]
fn nested_enum_is_a_restart_and_sharing_boundary() {
    let policy = CompactPolicy {
        limits: CompactLimits { maximum: 3 },
    }
    .arcify();
    let shared: Arc<Limits> = policy.share();
    assert!(Arc::ptr_eq(&shared, &policy.limits));
    let changed = policy.edited(|cfg| cfg.limits.maximum += 1);
    assert_eq!(shared.maximum, 3);
    assert_eq!(changed.limits.maximum, 4);
    assert!(policy.restart_required(&changed));

    let server = Server {
        mode: Mode::Online(Transport::Tcp(80, (*policy).clone())),
        revision: 1,
    };
    assert!(server == *server.compact().arcify());
    assert!(!server.restart_required(&server.edited(|cfg| cfg.revision += 1)));
    let mode = Mode::Online(Transport::Tcp(80, (*changed).clone()));
    assert!(server.restart_required(&server.edited(|cfg| cfg.mode = mode)));
    assert!(server.restart_required(&server.edited(|cfg| cfg.mode = Mode::default())));
}

config_struct! {
    struct Unmarked {
        mode: enum Selection {
            Local { policy: struct LocalPolicy { #[conspiracy(restart)] path: String } },
            Disabled,
        },
    }
}

#[test]
fn payload_restart_does_not_propagate_through_unmarked_enum() {
    let before = LocalPolicy { path: "old".into() };
    let after = LocalPolicy { path: "new".into() };
    assert!(before.restart_required(&after));
    let before = Unmarked {
        mode: Selection::Local { policy: before },
    };
    let after = Unmarked {
        mode: Selection::Local { policy: after },
    };
    assert!(!before.restart_required(&after));
    assert!(!before.restart_required(&Unmarked {
        mode: Selection::Disabled
    }));
}

config_enum! {
    #[full_serde]
    enum Endpoint {
        #[serde(rename = "local")]
        Local { path: String, kind: #[full_serde] enum Kind { File, Directory } },
        Remote(String, u16),
    }
}

#[test]
fn standalone_enum_preserves_variant_shapes_and_attributes() {
    let endpoint: Endpoint =
        serde_json::from_str(r#"{"local":{"path":"logs","kind":"Directory"}}"#).unwrap();
    assert!(
        endpoint
            == Endpoint::Local {
                path: "logs".into(),
                kind: Kind::Directory
            }
    );
    let remote = Endpoint::Remote("localhost".into(), 80);
    assert_eq!(
        serde_json::to_string(&remote).unwrap(),
        r#"{"Remote":["localhost",80]}"#
    );
}

#[test]
fn whole_struct_marked_and_changed_restart() {
    let config = with_attributes_base();
    let other_config = config.edited(|cfg| {
        cfg.nested_no_attributes.only_struct_level_restart.foo = 50;
    });

    assert_eq!(config.nested_no_attributes.only_struct_level_restart.foo, 0);
    assert_eq!(
        other_config
            .nested_no_attributes
            .only_struct_level_restart
            .foo,
        50
    );
    assert!(config.restart_required(&other_config));
}

#[test]
fn nested_config_field_changed_restart() {
    let config = with_attributes_base();
    let other_config = config.edited(|cfg| cfg.nested_no_attributes.bar = 50);

    assert_eq!(config.nested_no_attributes.bar, 0);
    assert_eq!(other_config.nested_no_attributes.bar, 50);
    assert!(config.restart_required(&other_config));
}

#[test]
fn manual_construction() {
    let _test = ConfigA {
        foo: 5,
        bar: Arc::new(ConfigB {
            foo: 5,
            bar: Arc::new(ConfigC { foo: 0, bar: 0 }),
        }),
        d: Arc::new(ConfigD {
            e: Arc::new(ConfigE {
                f: Arc::new(ConfigF {
                    foo: "yo".to_string(),
                }),
            }),
        }),
    };
}

fn sample_config() -> Arc<ConfigA> {
    let val = 5;

    Arc::new(ConfigA {
        foo: 1,
        bar: Arc::new(ConfigB {
            foo: val,
            bar: Arc::new(ConfigC {
                foo: 2 + 5,
                bar: if val > 0 { 2 } else { 1 },
            }),
        }),
        d: Arc::new(ConfigD {
            e: Arc::new(ConfigE {
                f: Arc::new(ConfigF {
                    foo: "yo".to_string(),
                }),
            }),
        }),
    })
}

#[test]
fn sub_config_conversion() {
    let sample = sample_config();

    convert_from_a(shared_fetcher_from_static(sample.clone()));
    uses_b(as_shared_fetcher(&shared_fetcher_from_static(sample)));
}

fn convert_from_a(a_fetcher: SharedConfigFetcher<ConfigA>) {
    uses_b(as_shared_fetcher(&a_fetcher));
    uses_c(as_shared_fetcher(&a_fetcher));
    uses_b(shared_fetcher_from_fn(move || {
        a_fetcher.latest_snapshot().share()
    }));
}

fn uses_b(b_fetcher: SharedConfigFetcher<ConfigB>) {
    std::thread::spawn(move || format!("{}", b_fetcher.latest_snapshot().foo));
}

fn uses_c(c_fetcher: SharedConfigFetcher<ConfigC>) {
    let mock_config = c_fetcher.latest_snapshot().edited(|cfg| cfg.foo += 1);
    let mock_c_fetcher = shared_fetcher_from_static(mock_config);

    let _ = format!("{}", mock_c_fetcher.latest_snapshot().foo);
}
