//! A mod's shaders in a race: the report names what did not load, `draw-beam` reaches the view's
//! surfaces between its two crafts, a fill naming a shader leaves the wash alone, and none of
//! it reaches the hash.

use std::sync::Arc;

use oag_core::math::Vec3;
use oag_ext_abi::{Command, ModName, Rgba, Slot};
use oag_gameplay::PlayerInputs;

use super::extension_faults::scripted;
use super::extensions::grid;
use super::extensions::on::prepared;
use crate::extension_shaders::ModShaders;
use crate::extensions::Source;

const GOOD: &str = "fn mod_fragment(input: ModInput) -> vec4<f32> { return input.colour; }\n";
const LOOPS: &str = "fn mod_fragment(input: ModInput) -> vec4<f32> { loop { if input.time < 0.0 { break; } } return input.colour; }\n";

fn slot(index: usize) -> Slot {
    Slot::new(index).unwrap()
}

/// A mod scripted to `commands`, its `[shaders]` a good file, one that loops and one missing.
fn shaded(commands: &[Command]) -> Source {
    shaded_by("", commands)
}

/// [`shaded`] whose module runs `guard` first.
fn shaded_by(guard: &str, commands: &[Command]) -> Source {
    let mut source = scripted("test.shaders", guard, commands, &[]);
    source.shaders = [
        ("a-good", "a.wgsl"),
        ("b-loops", "b.wgsl"),
        ("c-gone", "c.wgsl"),
    ]
    .map(|(name, path)| (name.to_string(), path.to_string()))
    .to_vec();
    source.files = Arc::new(|path| match path {
        "a.wgsl" => Ok(GOOD.as_bytes().to_vec()),
        "b.wgsl" => Ok(LOOPS.as_bytes().to_vec()),
        other => Err(format!("{other}: not in the mod")),
    });
    source
}

fn load(source: &Source, report: &mut Vec<String>) -> ModShaders {
    crate::extension_shaders::load(std::slice::from_ref(source), "wipeout-pulse", None, report)
}

fn race(commands: &[Command]) -> crate::Race {
    race_of(&shaded(commands))
}

fn race_of(source: &Source) -> crate::Race {
    let source = source.clone();
    let mut race = grid(prepared(std::slice::from_ref(&source)));
    let shaders = load(&source, &mut Vec::new());
    race.view.handles = std::mem::take(&mut race.view.handles).with_shaders(shaders);
    race
}

#[test]
fn a_file_that_does_not_load_keeps_its_place_and_the_report_says_why() {
    let mut report = Vec::new();
    let shaders = load(&shaded(&[]), &mut report);
    let loaded = |place: usize| shaders.list()[place].is_some();
    assert_eq!(shaders.list().len(), 4, "the flat draw and three places");
    assert!(loaded(0) && loaded(1) && !loaded(2) && !loaded(3));
    assert_eq!(shaders.place("test.shaders", 1), Some(2));
    assert_eq!(shaders.place("test.shaders", 3), None);
    assert_eq!(shaders.place("another.mod", 0), None);
    let said = report.join("\n");
    assert!(said.contains("shader a-good: a.wgsl loaded"), "{said}");
    assert!(said.contains("shader b-loops left out"), "{said}");
    assert!(said.contains("`mod_fragment` has a loop"), "{said}");
    assert!(
        said.contains("shader c-gone left out: c.wgsl: not in the mod"),
        "{said}"
    );
    assert!(said.contains("draws nothing"), "{said}");
}

#[test]
fn a_race_with_no_mod_lists_no_shader_and_builds_no_stage() {
    let shaders = crate::extension_shaders::load(&[], "wipeout-pulse", None, &mut Vec::new());
    assert!(shaders.list().is_empty());
}

fn beam(shader: Option<&str>) -> Command {
    Command::DrawBeam {
        slot: slot(1),
        to: slot(2),
        rgba: Rgba::new(255, 128, 0, 255),
        half_width: 1.5,
        shader: shader.and_then(ModName::new),
    }
}

#[test]
fn a_beam_reaches_the_views_surfaces_between_its_two_crafts() {
    let mut race = race(&[beam(None), beam(Some("a-good"))]);
    race.tick(&PlayerInputs::none());
    let eye = Vec3::new(0.0, 500.0, 0.0);
    let surfaces = race.mod_surfaces(Vec3::X, Vec3::Y, eye);
    let places: Vec<usize> = surfaces.iter().map(|(place, _)| *place).collect();
    assert_eq!(places, [0, 1], "flat, then the mod's first shader");
    let ends = [1, 2].map(|slot| {
        race.view
            .ship_model_matrix_of(&race.core, slot)
            .w_axis
            .truncate()
    });
    let (_, flat) = &surfaces[0];
    let first = Vec3::from_array(flat[0].position);
    let last = Vec3::from_array(flat[flat.len() - 2].position);
    assert!((first - ends[0]).length() <= 1.6, "{first:?} {:?}", ends[0]);
    assert!((last - ends[1]).length() <= 1.6, "{last:?} {:?}", ends[1]);
    assert_eq!(flat[0].colour[0], 1.0);
    assert_eq!(flat[0].colour[3], 1.0);
}

/// Out of the world at either end is no beam. A beam is this tick's: a module that stops
/// sending it stops drawing it.
#[test]
fn a_beam_draws_nothing_with_a_craft_out_of_the_world() {
    let mut race = race(&[beam(None)]);
    race.tick(&PlayerInputs::none());
    let eye = Vec3::new(0.0, 500.0, 0.0);
    assert_eq!(race.mod_surfaces(Vec3::X, Vec3::Y, eye).len(), 1);
    race.core.sim.world.ships[2].active = false;
    assert!(race.mod_surfaces(Vec3::X, Vec3::Y, eye).is_empty());
}

#[test]
fn a_shaded_fill_leaves_the_wash_alone_and_a_scalar_lands_on_its_shader() {
    let fill = Command::ScreenFill {
        slot: slot(0),
        rgba: Rgba::new(0, 255, 0, 255),
        shader: ModName::new("a-good"),
    };
    let param = Command::SetShaderParam {
        slot: slot(0),
        shader: ModName::new("a-good").unwrap(),
        index: 2,
        value: 0.75,
    };
    let other_view = Command::SetShaderParam {
        slot: slot(1),
        shader: ModName::new("a-good").unwrap(),
        index: 0,
        value: 9.0,
    };
    let mut race = race(&[fill, param, other_view]);
    race.tick(&PlayerInputs::none());
    assert_eq!(
        race.screen_wash(),
        None,
        "the shader draws it, not the wash"
    );
    let drawn = race.mod_fill().expect("a fill through the shader");
    assert_eq!((drawn.shader, drawn.colour), (1, [0.0, 1.0, 0.0, 1.0]));
    let params = race.mod_shader_params();
    assert_eq!(
        params[1],
        [None, None, Some(0.75), None],
        "this view's alone"
    );
}

/// A fill naming a shader the manifest lacks faults the module and draws nothing: never the
/// flat colour, never another shader.
#[test]
fn a_fill_naming_no_shader_of_the_mods_faults_it_and_draws_nothing() {
    let fill = Command::ScreenFill {
        slot: slot(0),
        rgba: Rgba::new(0, 255, 0, 255),
        shader: ModName::new("a-gone"),
    };
    let mut race = race(&[fill]);
    race.tick(&PlayerInputs::none());
    let (_, why) = race.core.sim.extension_reports()[0]
        .faulted
        .clone()
        .expect("faulted");
    assert!(
        why.contains("\"a-gone\"") && why.contains("[shaders]"),
        "{why}"
    );
    assert_eq!(race.screen_wash(), None);
    assert_eq!(race.mod_fill(), None);
}

#[test]
fn shader_draws_never_reach_the_hash() {
    let fill = Command::ScreenFill {
        slot: slot(0),
        rgba: Rgba::new(0, 255, 0, 255),
        shader: ModName::new("a-good"),
    };
    let param = Command::SetShaderParam {
        slot: slot(0),
        shader: ModName::new("a-good").unwrap(),
        index: 0,
        value: 1.0,
    };
    let hashes = |commands: &[Command]| {
        let mut race = race(commands);
        (0..30)
            .map(|_| {
                race.tick(&PlayerInputs::none());
                race.core.sim.state_hash()
            })
            .collect::<Vec<_>>()
    };
    let portal = Command::PortalView {
        slot: slot(0),
        entrance: 10.0,
        exit: oag_ext_abi::Distance::Progress(40.0),
        radius: 8,
        update: oag_ext_abi::ViewUpdate::Continuous,
        generation: 0,
    };
    assert_eq!(
        hashes(&[]),
        hashes(&[beam(Some("a-good")), fill, param, portal])
    );
}

/// One mod effect, a single particle through the shader "a-good" for 60 ticks, as the loader
/// builds it from `fx/*.toml`.
fn own_effect() -> crate::extension_effects::OwnEffect {
    let file = "toml-schema = { location = \"https://openantigrav.pages.dev/mods/schemas/v1/effect.tosd\", version = \"1.0.0\" }\n[[emitter]]\nduration = 1\nlifetime = [60, 0]\nlive-cap = 2\nsize = 4.0\nalpha = 1.0\ncolour = \"#ffffff\"\nshader = \"a-good\"\n";
    let parsed = oag_fx::psys::parametric::parse(
        file,
        &mut |_| Err("no textures".to_string()),
        &mut |name| {
            assert_eq!(name, "a-good");
            Ok(1)
        },
    )
    .unwrap();
    crate::extension_effects::OwnEffect {
        effect: Arc::new(parsed.effect),
        axis: parsed.axis,
        trail_tinted: parsed.trail_tinted,
    }
}

/// An effect file's `shader` key, played where `fire-mod-effect-ahead` plays it: its particles
/// land on the shader's list, and on neither blend class's.
#[test]
fn an_effect_naming_a_shader_lands_on_its_list_when_fired() {
    use crate::extension_effects::{Fired, ModEffects};
    let mut race = race(&[]);
    race.view.handles = std::mem::take(&mut race.view.handles).with_own(ModEffects(vec![(
        "test.shaders".to_string(),
        vec![Some(own_effect())],
    )]));
    race.tick(&PlayerInputs::none());
    let at = race.core.sim.world.ships[0].physics.body.position;
    race.view.play_fired(
        &race.core,
        0,
        &Fired::OwnAt {
            mod_id: "test.shaders".to_string(),
            index: 0,
            at,
            up: Vec3::Y,
        },
    );
    for _ in 0..3 {
        race.tick(&PlayerInputs::none());
    }
    let surfaces = race.mod_surfaces(Vec3::X, Vec3::Y, Vec3::new(0.0, 500.0, 0.0));
    let [(1, quad)] = &surfaces[..] else {
        panic!("one list, the shader's: {surfaces:?}");
    };
    assert_eq!(quad.len(), 6, "one particle");
    let (mut additive, mut alpha) = (Vec::new(), Vec::new());
    race.view.stage.extend_vertices(
        &mut additive,
        &mut alpha,
        Vec3::X,
        Vec3::Y,
        oag_fx::psys::Cull::NONE,
    );
    assert!(additive.is_empty() && alpha.is_empty());
}

/// The `MOD SHADERS` row off: the shaded fill is not drawn, a beam naming a shader is the flat
/// ribbon, a shader's particles are gone; on again, each is back.
#[test]
fn with_mod_shaders_off_no_mod_shader_draws() {
    use crate::extension_effects::{Fired, ModEffects};
    let fill = Command::ScreenFill {
        slot: slot(0),
        rgba: Rgba::new(0, 255, 0, 255),
        shader: ModName::new("a-good"),
    };
    let mut race = race(&[fill, beam(Some("a-good"))]);
    race.view.handles = std::mem::take(&mut race.view.handles).with_own(ModEffects(vec![(
        "test.shaders".to_string(),
        vec![Some(own_effect())],
    )]));
    race.tick(&PlayerInputs::none());
    let at = race.core.sim.world.ships[0].physics.body.position;
    race.view.play_fired(
        &race.core,
        0,
        &Fired::OwnAt {
            mod_id: "test.shaders".to_string(),
            index: 0,
            at,
            up: Vec3::Y,
        },
    );
    race.tick(&PlayerInputs::none());
    let eye = Vec3::new(0.0, 500.0, 0.0);
    let drawn = |race: &crate::Race| {
        let surfaces = race.mod_surfaces(Vec3::X, Vec3::Y, eye);
        let places: Vec<usize> = surfaces.iter().map(|(place, _)| *place).collect();
        (race.mod_fill().is_some(), places)
    };
    assert_eq!(drawn(&race), (true, vec![1]), "particle and beam, shaded");

    race.set_mod_shaders(false);
    assert_eq!(drawn(&race), (false, vec![0]), "the beam alone, flat");
    assert_eq!(race.screen_wash(), None, "no flat wash in the fill's place");

    race.set_mod_shaders(true);
    assert_eq!(drawn(&race), (true, vec![1]));
}

/// `stop-mod-effect` ends the surfaces the mod placed for that slot, particle and all, and only
/// those: another slot's and another effect's stand.
#[test]
fn a_stopped_effect_ends_its_surfaces_for_that_slot_alone() {
    use crate::extension_effects::{Fired, ModEffects};
    let mut race = race(&[]);
    race.view.handles = std::mem::take(&mut race.view.handles).with_own(ModEffects(vec![(
        "test.shaders".to_string(),
        vec![Some(own_effect()), Some(own_effect())],
    )]));
    race.tick(&PlayerInputs::none());
    let at = race.core.sim.world.ships[0].physics.body.position;
    let placed = |slot, index| {
        (
            slot,
            Fired::OwnAt {
                mod_id: "test.shaders".to_string(),
                index,
                at,
                up: Vec3::Y,
            },
        )
    };
    let stop = |index| Fired::Stop {
        mod_id: "test.shaders".to_string(),
        index,
    };
    let standing = |race: &mut crate::Race| {
        race.tick(&PlayerInputs::none());
        match &race.mod_surfaces(Vec3::X, Vec3::Y, Vec3::new(0.0, 500.0, 0.0))[..] {
            [] => 0,
            [(1, quad)] => quad.len() / 6,
            other => panic!("{other:?}"),
        }
    };
    for (slot, index) in [(0, 0), (1, 0), (0, 1)] {
        let (slot, fired) = placed(slot, index);
        race.view.play_fired(&race.core, slot, &fired);
    }
    assert_eq!(standing(&mut race), 3);
    race.view.play_fired(&race.core, 0, &stop(0));
    assert_eq!(standing(&mut race), 2, "slot 0's first effect is gone");
    race.view.play_fired(&race.core, 0, &stop(0));
    assert_eq!(standing(&mut race), 2, "none standing is not a fault");
    race.view.play_fired(&race.core, 1, &stop(1));
    assert_eq!(standing(&mut race), 2, "another effect of the slot stands");
    race.view.play_fired(&race.core, 1, &stop(0));
    race.view.play_fired(&race.core, 0, &stop(1));
    assert_eq!(standing(&mut race), 0);
}
