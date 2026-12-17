use super::*;
use oag_ext_abi::Slot;

/// A whole module in WAT, `{ABI_WORD}` standing for this host's `oag_abi` value.
fn module(src: &str) -> Vec<u8> {
    wat::parse_str(src.replace("{ABI_WORD}", &ABI_WORD.to_string())).unwrap()
}

/// A guest in WAT: the buffer at 1024, `tick` running `$body`.
fn guest(body: &str) -> Vec<u8> {
    wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32) {body}))"#
    ))
    .unwrap()
}

const STATE: i32 = 1024 + oag_ext_abi::STATE_AT as i32;
const REPLY: i32 = 1024 + oag_ext_abi::REPLY_AT as i32;

/// Counts ticks in the blob's first word and asks slot 1 for `factor`.
fn counter(factor: &str) -> Vec<u8> {
    guest(&format!(
        "(i32.store (i32.const {STATE}) (i32.add (i32.load (i32.const {STATE})) (i32.const 1)))
         (i32.store (i32.const {REPLY}) (i32.const 1))
         (i32.store8 (i32.const {cmd}) (i32.const 1))
         (i32.store8 (i32.const {slot}) (i32.const 1))
         (f32.store (i32.const {f}) {factor})
         i32.const 0",
        cmd = REPLY + 4,
        slot = REPLY + 5,
        f = REPLY + 8,
    ))
}

fn observe(tick: u64) -> Observation<'static> {
    Observation {
        tick,
        active: 0b11,
        events: &[],
        crafts: &[],
        course: Default::default(),
        track: &[],
        speed_pads: 0,
        routes: 0,
    }
}

#[test]
fn a_tick_returns_the_blob_and_a_checked_command() {
    let module = Module::compile(&counter("(f32.const 0.25)"), Limits::default()).unwrap();
    let mut state = vec![0; 8];
    let mut commands = Vec::new();
    for tick in 0..3 {
        module
            .tick(
                &observe(tick),
                &mut state,
                &mut oag_core::Rng::new(1),
                &mut commands,
            )
            .unwrap();
    }
    assert_eq!(&state[..4], &3_u32.to_le_bytes());
    assert_eq!(
        commands,
        [Command::ScaleThrust {
            slot: Slot::new(1).unwrap(),
            factor: 0.25
        }]
    );
    assert_eq!(engines_created(), 1);
}

#[test]
fn a_factor_outside_zero_to_two_or_nan_is_a_fault_not_a_clamp() {
    for factor in [
        "(f32.const 2.5)",
        "(f32.const -0.1)",
        "(f32.div (f32.const 0) (f32.const 0))",
    ] {
        let module = Module::compile(&counter(factor), Limits::default()).unwrap();
        let mut state = vec![7; 8];
        let mut commands = Vec::new();
        let (fault, _) = module
            .tick(
                &observe(0),
                &mut state,
                &mut oag_core::Rng::new(1),
                &mut commands,
            )
            .unwrap_err();
        assert!(matches!(fault, Fault::Reply(_)), "{factor}: {fault:?}");
        assert_eq!(
            state, [7; 8],
            "{factor}: the blob keeps its value from before the call"
        );
        assert!(commands.is_empty());
    }
}

#[test]
fn a_loop_runs_out_of_fuel_at_the_same_point_every_time() {
    let spin = guest("(loop $l (br $l)) i32.const 0");
    let limits = Limits {
        fuel: 5_000,
        ..Limits::default()
    };
    let module = Module::compile(&spin, limits).unwrap();
    let costs: Vec<_> = (0..2)
        .map(|_| {
            let (fault, cost) = module
                .tick(
                    &observe(0),
                    &mut [0; 4],
                    &mut oag_core::Rng::new(1),
                    &mut Vec::new(),
                )
                .unwrap_err();
            assert_eq!(fault, Fault::OutOfFuel);
            cost
        })
        .collect();
    assert_eq!(costs[0], costs[1]);
    assert_eq!(costs[0].fuel_used, 5_000);
}

/// A guest with one page that grows by `pages` more during its tick, room for eight.
fn grower(pages: u32) -> Vec<u8> {
    module(&format!(
        r#"(module
            (memory (export "memory") 1 8)
            (func (export "oag_abi") (result i32) i32.const {{ABI_WORD}})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32)
              (drop (memory.grow (i32.const {pages})))
              i32.const 0))"#
    ))
}

#[test]
fn a_cost_carries_the_guests_memory_after_its_tick_growth_included() {
    let limits = Limits {
        memory_pages: 8,
        ..Limits::default()
    };
    let bytes = |wasm: &[u8]| {
        Module::compile(wasm, limits)
            .unwrap()
            .tick(
                &observe(0),
                &mut [0; 4],
                &mut oag_core::Rng::new(1),
                &mut Vec::new(),
            )
            .unwrap()
            .memory_bytes
    };
    assert_eq!(bytes(&grower(0)), 65_536);
    assert_eq!(bytes(&grower(2)), 3 * 65_536);
    assert_eq!(bytes(&grower(7)), 8 * 65_536);
}

#[test]
fn a_faulting_call_still_reports_the_memory_it_reached() {
    let wasm = module(
        r#"(module
            (memory (export "memory") 1 8)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32)
              (drop (memory.grow (i32.const 3)))
              unreachable))"#,
    );
    let limits = Limits {
        memory_pages: 8,
        ..Limits::default()
    };
    let (fault, cost) = Module::compile(&wasm, limits)
        .unwrap()
        .tick(
            &observe(0),
            &mut [0; 4],
            &mut oag_core::Rng::new(1),
            &mut Vec::new(),
        )
        .unwrap_err();
    assert!(matches!(fault, Fault::Trap(_)));
    assert_eq!(cost.memory_bytes, 4 * 65_536);
}

#[test]
fn an_instance_is_fresh_every_tick() {
    // A counter in the guest's own memory, not the blob: it must read 1 every tick.
    let leaky = guest(&format!(
        "(i32.store (i32.const 64) (i32.add (i32.load (i32.const 64)) (i32.const 1)))
         (i32.store (i32.const {STATE}) (i32.load (i32.const 64)))
         i32.const 0"
    ));
    let module = Module::compile(&leaky, Limits::default()).unwrap();
    let mut state = vec![0; 4];
    for tick in 0..3 {
        module
            .tick(
                &observe(tick),
                &mut state,
                &mut oag_core::Rng::new(1),
                &mut Vec::new(),
            )
            .unwrap();
        assert_eq!(state, 1_u32.to_le_bytes());
    }
}

#[test]
fn a_module_is_refused_at_load_by_name() {
    let import = module(
        r#"(module (import "wasi_snapshot_preview1" "clock_time_get" (func))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 0)
            (func (export "tick") (result i32) i32.const 0))"#,
    );
    assert_eq!(
        Module::compile(&import, Limits::default()).unwrap_err(),
        LoadError::Import("`wasi_snapshot_preview1.clock_time_get`".to_string())
    );
    let no_tick = module(
        r#"(module (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 0))"#,
    );
    assert!(matches!(
        Module::compile(&no_tick, Limits::default()),
        Err(LoadError::Export(e)) if e.contains("tick")
    ));
    // Threads: a shared memory does not compile, so no guest can start or wait on one.
    let shared = module(
        r#"(module (memory (export "memory") 1 1 shared)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 0)
            (func (export "tick") (result i32) i32.const 0))"#,
    );
    assert!(matches!(
        Module::compile(&shared, Limits::default()),
        Err(LoadError::Compile(_))
    ));
    let simd = guest("(drop (v128.const i32x4 0 0 0 0)) i32.const 0");
    assert!(matches!(
        Module::compile(&simd, Limits::default()),
        Err(LoadError::Compile(_))
    ));
    let big = module(
        r#"(module (memory (export "memory") 32)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 0)
            (func (export "tick") (result i32) i32.const 0))"#,
    );
    assert!(matches!(
        Module::compile(&big, Limits::default()),
        Err(LoadError::Start(_))
    ));
}

#[test]
fn a_slot_with_no_craft_is_refused() {
    let module = Module::compile(&counter("(f32.const 0.5)"), Limits::default()).unwrap();
    let only_slot_0 = Observation {
        tick: 0,
        active: 0b1,
        events: &[],
        crafts: &[],
        course: Default::default(),
        track: &[],
        speed_pads: 0,
        routes: 0,
    };
    let (fault, _) = module
        .tick(
            &only_slot_0,
            &mut [0; 4],
            &mut oag_core::Rng::new(1),
            &mut Vec::new(),
        )
        .unwrap_err();
    assert!(matches!(fault, Fault::Reply(e) if e.contains("slot 1")));
}

#[test]
fn events_reach_the_guest() {
    // Writes the event count and the first event's slot into the blob.
    let echo = guest(&format!(
        "(i32.store (i32.const {STATE}) (i32.load (i32.const {count})))
         (i32.store8 (i32.const {s4}) (i32.load8_u (i32.const {slot})))
         i32.const 0",
        count = 1024 + 24,
        s4 = STATE + 4,
        slot = 1024 + oag_ext_abi::EVENTS_AT as i32 + 1,
    ));
    let module = Module::compile(&echo, Limits::default()).unwrap();
    let events = [
        Event::WallContact {
            slot: Slot::new(5).unwrap(),
        },
        Event::WallContact {
            slot: Slot::new(2).unwrap(),
        },
    ];
    let mut state = vec![0; 8];
    module
        .tick(
            &Observation {
                tick: 9,
                active: 0xff,
                events: &events,
                crafts: &[],
                course: Default::default(),
                track: &[],
                speed_pads: 0,
                routes: 0,
            },
            &mut state,
            &mut oag_core::Rng::new(1),
            &mut Vec::new(),
        )
        .unwrap();
    assert_eq!(state, [2, 0, 0, 0, 5, 0, 0, 0]);
}

/// A module whose `oag_abi` returns `word`, otherwise well-formed.
fn answering(word: u32, extra: &str) -> Vec<u8> {
    module(&format!(
        r#"(module (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {word})
            (func (export "oag_io") (result i32) i32.const 0)
            (func (export "tick") (result i32) i32.const 0)
            {extra})"#
    ))
}

#[test]
fn another_layout_revision_is_refused_at_load_naming_both() {
    let other = REVISION + 1;
    let error = Module::compile(&answering((ABI << 8) | other, ""), Limits::default()).unwrap_err();
    assert_eq!(
        error,
        LoadError::Abi {
            major: ABI,
            revision: Some(other)
        }
    );
    let text = error.to_string();
    assert!(
        text.contains(&format!("rev {other}")) && text.contains(&format!("rev {REVISION}")),
        "{text}"
    );
    // A module from before revisions returns the bare major.
    let legacy = Module::compile(&answering(ABI, ""), Limits::default()).unwrap_err();
    assert_eq!(
        legacy,
        LoadError::Abi {
            major: ABI,
            revision: None
        }
    );
    assert!(
        legacy.to_string().contains("without a layout revision"),
        "{legacy}"
    );
    assert!(Module::compile(&answering(ABI_WORD, ""), Limits::default()).is_ok());
}

#[test]
fn a_state_length_export_must_agree_with_the_manifest() {
    let says_16 = r#"(func (export "oag_state_len") (result i32) i32.const 16)"#;
    let limits = |state_bytes| Limits {
        state_bytes,
        ..Limits::default()
    };
    assert!(Module::compile(&answering(ABI_WORD, says_16), limits(16)).is_ok());
    let error = Module::compile(&answering(ABI_WORD, says_16), limits(96)).unwrap_err();
    assert_eq!(
        error,
        LoadError::State {
            module: 16,
            manifest: 96
        }
    );
    assert!(error.to_string().contains("state_bytes = 96"), "{error}");
}

/// A manifest that declares no `state_bytes` (0) takes the length the module exports, so the
/// number is written once, in the guest.
#[test]
fn a_manifest_without_a_state_length_takes_the_modules() {
    let says_16 = r#"(func (export "oag_state_len") (result i32) i32.const 16)"#;
    let undeclared = Limits {
        state_bytes: 0,
        ..Limits::default()
    };
    let module = Module::compile(&answering(ABI_WORD, says_16), undeclared).unwrap();
    assert_eq!(module.limits().state_bytes, 16);
    let huge = r#"(func (export "oag_state_len") (result i32) i32.const 4096)"#;
    let error = Module::compile(&answering(ABI_WORD, huge), undeclared).unwrap_err();
    assert!(matches!(error, LoadError::Limits(_)), "{error}");
    let silent = Module::compile(&answering(ABI_WORD, ""), undeclared).unwrap();
    assert_eq!(silent.limits().state_bytes, 0, "no export, no state");
}

/// A guest whose track buffer is at 8192: copies the region's first property value
/// into the blob and sends the reply `$reply` writes.
fn track_reader(reply: &str) -> Vec<u8> {
    wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "oag_track") (result i32) i32.const 8192)
            (func (export "tick") (result i32)
              (i32.store (i32.const {STATE}) (i32.load (i32.const {value})))
              {reply}
              i32.const 0))"#,
        value = 8192 + oag_ext_abi::track::PROPS_AT + 4,
    ))
    .unwrap()
}

/// One race-wide `scale-pad` for `pad`.
fn scale_pad(pad: u16) -> String {
    format!(
        "(i32.store (i32.const {REPLY}) (i32.const 1))
         (i32.store8 (i32.const {cmd}) (i32.const 13))
         (i32.store16 (i32.const {arg}) (i32.const {pad}))
         (f32.store (i32.const {f}) (f32.const 2.0))",
        cmd = REPLY + 4,
        arg = REPLY + 6,
        f = REPLY + 8,
    )
}

#[test]
fn the_track_region_reaches_a_guest_that_exports_its_buffer() {
    let mut region = vec![0_u8; oag_ext_abi::track::TRACK_LEN];
    let props = [(oag_ext_abi::track::prop_key("boost"), 1.5_f32)];
    let used = oag_ext_abi::track::write(&mut region, &props, &[], &[], &[], &[], &[]).unwrap();
    let module = Module::compile(&track_reader(""), Limits::default()).unwrap();
    let mut state = vec![0; 4];
    let observation = Observation {
        track: &region[..used],
        ..observe(0)
    };
    module
        .tick(
            &observation,
            &mut state,
            &mut oag_core::Rng::new(1),
            &mut Vec::new(),
        )
        .unwrap();
    assert_eq!(state, 1.5_f32.to_le_bytes());
}

#[test]
fn a_scale_pad_for_a_pad_the_track_lacks_is_refused() {
    let module = Module::compile(&track_reader(&scale_pad(3)), Limits::default()).unwrap();
    let mut commands = Vec::new();
    let with = |speed_pads| Observation {
        speed_pads,
        ..observe(0)
    };
    module
        .tick(
            &with(4),
            &mut [0; 4],
            &mut oag_core::Rng::new(1),
            &mut commands,
        )
        .unwrap();
    assert_eq!(
        commands,
        [Command::ScalePad {
            pad: 3,
            factor: 2.0
        }]
    );
    let (fault, _) = module
        .tick(
            &with(3),
            &mut [0; 4],
            &mut oag_core::Rng::new(1),
            &mut commands,
        )
        .unwrap_err();
    assert!(matches!(fault, Fault::Reply(e) if e.contains("speed pad 3")));
}

#[test]
fn a_prefer_route_past_the_tracks_routes_or_twice_for_a_slot_is_refused() {
    let prefer = |count: i32| {
        let mut body = format!("(i32.store (i32.const {REPLY}) (i32.const {count}))");
        for i in 0..count {
            let at = REPLY + 4 + i * oag_ext_abi::COMMAND_LEN as i32;
            body += &format!(
                "(i32.store8 (i32.const {at}) (i32.const 21))
                 (i32.store8 (i32.const {s}) (i32.const 1))
                 (i32.store16 (i32.const {arg}) (i32.const 1))",
                s = at + 1,
                arg = at + 2,
            );
        }
        Module::compile(&track_reader(&body), Limits::default()).unwrap()
    };
    let with = |routes| Observation {
        routes,
        ..observe(0)
    };
    let mut commands = Vec::new();
    prefer(1)
        .tick(
            &with(2),
            &mut [0; 4],
            &mut oag_core::Rng::new(1),
            &mut commands,
        )
        .unwrap();
    assert_eq!(
        commands,
        [Command::PreferRoute {
            slot: oag_ext_abi::Slot::new(1).unwrap(),
            route: 1
        }]
    );
    let (fault, _) = prefer(1)
        .tick(
            &with(1),
            &mut [0; 4],
            &mut oag_core::Rng::new(1),
            &mut commands,
        )
        .unwrap_err();
    assert!(
        matches!(&fault, Fault::Reply(e) if e.contains("route 1")),
        "{fault}"
    );
    let (fault, _) = prefer(2)
        .tick(
            &with(2),
            &mut [0; 4],
            &mut oag_core::Rng::new(1),
            &mut commands,
        )
        .unwrap_err();
    assert!(
        matches!(&fault, Fault::Reply(e) if e.contains("two prefer-route")),
        "{fault}"
    );
}

#[test]
fn two_shield_commands_for_one_slot_in_a_tick_are_refused() {
    let one = |kinds: &[u8]| {
        let body = format!(
            "(i32.store (i32.const {REPLY}) (i32.const {count}))\n{commands}",
            count = kinds.len(),
            commands = kinds
                .iter()
                .enumerate()
                .map(|(i, kind)| {
                    let at = i as i32 * oag_ext_abi::COMMAND_LEN as i32;
                    format!(
                        "(i32.store8 (i32.const {c}) (i32.const {kind}))
                         (i32.store8 (i32.const {s}) (i32.const 1))",
                        c = REPLY + 4 + at,
                        s = REPLY + 5 + at,
                    )
                })
                .collect::<String>(),
        );
        let module = Module::compile(&track_reader(&body), Limits::default()).unwrap();
        let mut commands = Vec::new();
        module
            .tick(
                &observe(0),
                &mut [0; 4],
                &mut oag_core::Rng::new(1),
                &mut commands,
            )
            .map(|_| commands)
    };
    assert_eq!(
        one(&[25]).unwrap(),
        [Command::HoldShield {
            slot: oag_ext_abi::Slot::new(1).unwrap()
        }]
    );
    for pair in [[24, 25], [25, 26], [26, 26]] {
        let (fault, _) = one(&pair).unwrap_err();
        assert!(
            matches!(&fault, Fault::Reply(e) if e.contains("two shield commands")),
            "{pair:?}: {fault}"
        );
    }
}

/// A guest whose exports are the ABI's, each with the signature in `signatures` that
/// names it, and no body that matters.
fn with_signature(export: &str, wrong: &str) -> Vec<u8> {
    let func = |name: &str, body: &str| {
        if name == export {
            format!(r#"(func (export "{name}") {wrong})"#)
        } else {
            format!(r#"(func (export "{name}") (result i32) {body})"#)
        }
    };
    wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            {abi}
            {io}
            {tick}
            {track}
            {len})"#,
        abi = func("oag_abi", &format!("i32.const {ABI_WORD}")),
        io = func("oag_io", "i32.const 1024"),
        tick = func("tick", "i32.const 0"),
        track = func("oag_track", "i32.const 8192"),
        len = func("oag_state_len", "i32.const 8"),
    ))
    .unwrap()
}

#[test]
fn an_export_with_the_wrong_signature_is_refused_at_load_by_name() {
    let limits = Limits {
        state_bytes: 8,
        ..Limits::default()
    };
    assert!(
        Module::compile(&with_signature("none", "(result i32) i32.const 0"), limits).is_ok(),
        "the fixture with every signature right loads"
    );
    for (name, wrong) in [
        ("tick", "(param i32) (result i32) i32.const 0"),
        ("tick", "(result i64) i64.const 0"),
        ("tick", "nop"),
        ("oag_io", "(result i64) i64.const 1024"),
        ("oag_io", "(param i32) (result i32) i32.const 1024"),
        ("oag_track", "(result i64) i64.const 8192"),
        ("oag_state_len", "(result i64) i64.const 8"),
        ("oag_abi", "(result i64) i64.const 0"),
    ] {
        let error = Module::compile(&with_signature(name, wrong), limits).unwrap_err();
        assert!(
            matches!(&error, LoadError::Export(e) if e.contains(&format!("`{name}`")) && e.contains("() -> i32")),
            "{name} {wrong}: {error}"
        );
    }
}

#[test]
fn a_reply_past_the_fire_effect_cap_is_a_fault_and_the_cap_itself_is_fine() {
    let fire = |count: usize| {
        let body: String = (0..count)
            .map(|i| {
                format!(
                    "(i32.store8 (i32.const {kind}) (i32.const 6)) (i32.store8 (i32.const {slot}) (i32.const 1))
                     (i32.store16 (i32.const {arg}) (i32.const {effect}))",
                    kind = REPLY + 4 + i as i32 * oag_ext_abi::COMMAND_LEN as i32,
                    slot = REPLY + 5 + i as i32 * oag_ext_abi::COMMAND_LEN as i32,
                    arg = REPLY + 6 + i as i32 * oag_ext_abi::COMMAND_LEN as i32,
                    effect = i % 2,
                )
            })
            .collect();
        let wasm = guest(&format!(
            "(i32.store (i32.const {REPLY}) (i32.const {count})) {body} i32.const 0"
        ));
        let module = Module::compile(&wasm, Limits::default()).unwrap();
        let mut commands = Vec::new();
        module
            .tick(
                &observe(0),
                &mut [0; 8],
                &mut oag_core::Rng::new(1),
                &mut commands,
            )
            .map(|_| commands.len())
    };
    assert_eq!(
        fire(oag_ext_abi::MAX_FIRE_EFFECTS_PER_TICK),
        Ok(oag_ext_abi::MAX_FIRE_EFFECTS_PER_TICK)
    );
    let (fault, _) = fire(oag_ext_abi::MAX_FIRE_EFFECTS_PER_TICK + 1).unwrap_err();
    assert!(
        matches!(&fault, Fault::Reply(e) if e.contains("fire-effect")),
        "{fault}"
    );
}

/// A guest that sends one raw command record every tick.
fn sender(kind: u8, slot: u8, arg: u16, value: u32, word: u32) -> Vec<u8> {
    guest(&format!(
        "(i32.store (i32.const {REPLY}) (i32.const 1))
         (i32.store8 (i32.const {cmd}) (i32.const {kind}))
         (i32.store8 (i32.const {s}) (i32.const {slot}))
         (i32.store16 (i32.const {a}) (i32.const {arg}))
         (i32.store (i32.const {v}) (i32.const {value}))
         (i32.store (i32.const {w}) (i32.const {word}))
         i32.const 0",
        cmd = REPLY + 4,
        s = REPLY + 5,
        a = REPLY + 6,
        v = REPLY + 8,
        w = REPLY + 12,
    ))
}

fn sends(wasm: &[u8]) -> Result<Vec<Command>, Fault> {
    let module = Module::compile(wasm, Limits::default()).unwrap();
    let mut commands = Vec::new();
    module
        .tick(
            &observe(0),
            &mut [0; 8],
            &mut oag_core::Rng::new(1),
            &mut commands,
        )
        .map(|_| commands)
        .map_err(|(fault, _)| fault)
}

#[test]
fn the_view_commands_for_a_craft_land_and_for_an_empty_slot_or_out_of_range_are_faults() {
    let fov = |slot, degrees: f32| sender(31, slot, 0, degrees.to_bits(), 0);
    assert_eq!(
        sends(&fov(1, 12.0)),
        Ok(vec![Command::FovOffset {
            slot: Slot::new(1).unwrap(),
            degrees: 12.0
        }])
    );
    for bad in [
        fov(5, 12.0),
        fov(1, oag_ext_abi::MAX_FOV_OFFSET_DEG * 2.0),
        fov(1, f32::NAN),
        sender(30, 5, 0, 0, 0x80ff_0000),
        sender(32, 1, 0, 0.0_f32.to_bits(), 0),
        sender(32, 5, 0, 20.0_f32.to_bits(), 0),
    ] {
        assert!(matches!(sends(&bad), Err(Fault::Reply(_))));
    }
    assert!(matches!(
        sends(&sender(30, 1, 0, 0, 0x80ff_0000)),
        Ok(commands) if commands.len() == 1
    ));
    assert!(matches!(
        sends(&sender(32, 1, 3, 20.0_f32.to_bits(), 0)),
        Ok(commands) if commands.len() == 1
    ));
}

mod engines;
mod hostile;

mod log;

mod race;

mod strike;

/// A guest that draws twice and stores both draws in the blob's first two words.
fn drawer() -> Vec<u8> {
    module(&format!(
        r#"(module (import "oag" "rng_next" (func $draw (result i32)))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {{ABI_WORD}})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32)
                (i32.store (i32.const {STATE}) (call $draw))
                (i32.store (i32.const {at}) (call $draw))
                i32.const 0))"#,
        at = STATE + 4
    ))
}

#[test]
fn rng_next_hands_the_guest_the_callers_stream_in_order_and_advances_it() {
    let module = Module::compile(&drawer(), Limits::default()).unwrap();
    assert!(module.draws());
    let mut mine = oag_core::Rng::new(7);
    let mut expected = oag_core::Rng::new(7);
    let mut state = [0; 8];
    for _ in 0..3 {
        module
            .tick(&observe(0), &mut state, &mut mine, &mut Vec::new())
            .unwrap();
        assert_eq!(state[..4], expected.next_u32().to_le_bytes());
        assert_eq!(state[4..], expected.next_u32().to_le_bytes());
    }
    assert_eq!(mine, expected);
}

#[test]
fn a_faulting_call_leaves_the_stream_where_it_was() {
    let wasm = module(
        r#"(module (import "oag" "rng_next" (func $draw (result i32)))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32) (drop (call $draw)) unreachable))"#,
    );
    let module = Module::compile(&wasm, Limits::default()).unwrap();
    let mut rng = oag_core::Rng::new(7);
    assert!(
        module
            .tick(&observe(0), &mut [0; 4], &mut rng, &mut Vec::new())
            .is_err()
    );
    assert_eq!(rng, oag_core::Rng::new(7));
}

#[test]
fn a_module_that_imports_no_draw_is_not_marked_as_drawing() {
    let module = Module::compile(&counter("(f32.const 1.0)"), Limits::default()).unwrap();
    assert!(!module.draws());
}

#[test]
fn only_the_named_imports_with_their_signature_load() {
    let nope = module(
        r#"(module (import "oag" "nope" (func (param i32)))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 0)
            (func (export "tick") (result i32) i32.const 0))"#,
    );
    assert_eq!(
        Module::compile(&nope, Limits::default()).unwrap_err(),
        LoadError::Import("`oag.nope`".to_string())
    );
    let wrong = module(
        r#"(module (import "oag" "rng_next" (func (param i32) (result i32)))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 0)
            (func (export "tick") (result i32) i32.const 0))"#,
    );
    assert!(matches!(
        Module::compile(&wrong, Limits::default()),
        Err(LoadError::Import(e)) if e.contains("oag.rng_next") && e.contains("signature")
    ));
}

#[test]
fn a_draw_in_the_race_check_is_a_fault_not_a_stream() {
    let wasm = module(
        r#"(module (import "oag" "rng_next" (func $draw (result i32)))
            (memory (export "memory") 1)
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "oag_wants_race") (result i32) (drop (call $draw)) i32.const 1)
            (func (export "tick") (result i32) i32.const 0))"#,
    );
    let module = Module::compile(&wasm, Limits::default()).unwrap();
    let race = RaceInfo {
        title: 0,
        class: 0,
        mode: oag_ext_abi::RaceMode::SingleRace,
        weapons: false,
        campaign: false,
        people: 1,
        crafts: 8,
        options: [0; 4],
    };
    assert!(matches!(module.wants_race(&race), Err(Fault::Trap(_))));
}
