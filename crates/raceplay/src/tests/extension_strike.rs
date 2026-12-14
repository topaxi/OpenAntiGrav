//! `blast-push`, `stun` and `fire-mod-effect-at` in a race: the push and the stun land on the
//! craft they name the tick they are sent, a running Shield refuses both, and the effect is
//! queued at the point the module gave (`docs/architecture/wasm-extensions/world-point.md`).

use oag_ext_abi::{BlastFrom, Command, Slot, WorldPoint};
use oag_gameplay::PlayerInputs;

use super::extension_faults::scripted;
use super::extensions::grid;
use super::extensions::on::prepared;

fn slot(index: usize) -> Slot {
    Slot::new(index).unwrap()
}

/// A blast 10 units behind slot 1's position, reaching 40.
fn push() -> Command {
    Command::BlastPush {
        slot: slot(1),
        from: BlastFrom::new([-10.0, 0.0, 0.0], 40.0).unwrap(),
        radius: 40.0,
        power: 300.0,
    }
}

const STUN: Command = Command::Stun {
    slot: Slot::new(1).unwrap(),
    seconds: 0.7,
};

/// Slot 1's stun and velocity after one tick of the fixture grid with `commands` sent, its
/// Shield pickup running or not, and slot 0's velocity.
fn one_tick(
    commands: &[Command],
    shielded: bool,
) -> (f32, oag_core::math::Vec3, oag_core::math::Vec3) {
    let extensions = if commands.is_empty() {
        crate::extensions::Prepared::default()
    } else {
        prepared(&[scripted("test.strike", "", commands, &[])])
    };
    let mut race = grid(extensions);
    if shielded {
        race.core.sim.world.ships[1].physics.shield_pickup_timer = 5.0;
    }
    race.tick(&PlayerInputs::none());
    let ships = &race.core.sim.world.ships;
    (
        ships[1].physics.stun_timer,
        ships[1].physics.body.linear_velocity,
        ships[0].physics.body.linear_velocity,
    )
}

#[test]
fn a_blast_push_shoves_its_craft_and_stuns_it_the_tick_it_is_sent() {
    let (calm, calm_velocity, calm_other) = one_tick(&[], false);
    let (stun, velocity, other) = one_tick(&[push()], false);
    assert!(
        (stun - calm - oag_physics::wall::STUN_PER_CONTACT).abs() < 1.0e-4,
        "the drain arms the blast's stun: {calm} -> {stun}"
    );
    assert!(
        (velocity - calm_velocity).length() > 0.1,
        "pushed: {calm_velocity:?} -> {velocity:?}"
    );
    assert_eq!(other, calm_other, "the craft it does not name is untouched");
}

#[test]
fn a_stun_adds_its_seconds_to_its_craft() {
    let (calm, ..) = one_tick(&[], false);
    let (stun, ..) = one_tick(&[STUN], false);
    // Applied before the step, which spends this tick's share of it.
    let spent = 1.0 / 60.0;
    assert!(
        (stun - calm - (0.7 - spent)).abs() < 1.0e-4,
        "{calm} -> {stun}"
    );
}

#[test]
fn a_running_shield_refuses_the_push_and_the_stun() {
    let (calm, calm_velocity, _) = one_tick(&[], true);
    let (stun, velocity, _) = one_tick(&[push(), STUN], true);
    assert_eq!((stun, velocity), (calm, calm_velocity));
}

#[test]
fn a_fire_effect_at_queues_the_mods_effect_at_its_point() {
    let point = WorldPoint::new([12.5, 30.0, -4.125]).unwrap();
    let at = Command::FireModEffectAt {
        slot: slot(1),
        effect: oag_ext_abi::ModName::new("b-rocket").unwrap(),
        at: point,
    };
    let mut source = scripted("test.rockets", "", &[at], &[]);
    source.effects = ["a-flash", "b-rocket"]
        .map(|name| (name.to_string(), format!("fx/{name}.toml")))
        .to_vec();
    let mut race = grid(prepared(&[source]));
    let before = race.core.sim.state_hash();
    race.tick_sim_only(&PlayerInputs::none());
    let queued = race.core.sim.extensions.effects_for_tests();
    assert_eq!(
        queued,
        [(
            1,
            crate::extension_effects::Fired::OwnPoint {
                mod_id: "test.rockets".to_string(),
                index: 1,
                at: oag_core::math::Vec3::from_array(point.to_array()),
            }
        )]
    );
    // An output: a race sending none hashes the same tick for tick.
    let mut quiet = grid(prepared(&[scripted("test.rockets", "", &[], &[])]));
    assert_eq!(quiet.core.sim.state_hash(), before);
    quiet.tick_sim_only(&PlayerInputs::none());
    assert_eq!(quiet.core.sim.state_hash(), race.core.sim.state_hash());
}
