//! What a fired weapon *shows*: the flare gate, the bounce gate and the
//! Missile's own orbiting-anchor geometry - the pure functions
//! `crate::weapons::visuals` exposes for exactly this, testable with
//! no disc.
//!
//! Split out of `race/tests/weapons.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use super::*;
use oag_fx::psys::streak::Kept;

/// Only the Rocket, the Missile, the Plasma and the Shuriken ride a flare, and
/// each rides its **own**: four separate authored files, not one generic
/// "something is in the air" marker.
///
/// **Regression test for a real bug, not a speculative one.** This gate used
/// to be `kind.is_none()`, true for *every* live projectile, which attached
/// the Rocket's looping flare to a Mine or a Bomb the instant it was laid -
/// a fire riding a charge from the moment it landed, reported from play
/// against real Pulse and impossible to reproduce headlessly because the
/// test harness's `psys::Library` carries no loaded effects (see
/// `RaceView::advance_projectile_flares`'s doc comment for why the gate itself,
/// rather than the attach, is what is tested here).
#[test]
fn each_projectile_rides_only_its_own_flare() {
    use oag_tables::weapons::Weapon;

    for weapon in Weapon::ALL {
        let expected = match weapon {
            Weapon::Rocket => Some(Trigger::RocketFlare),
            Weapon::Missile => Some(Trigger::MissileFlare),
            Weapon::Plasma => Some(Trigger::PlasmaFlare),
            Weapon::Shuriken => Some(Trigger::ShurikenFlare),
            Weapon::Bomb => Some(Trigger::BombGlow),
            Weapon::Mine => Some(Trigger::MineGlow),
            Weapon::Disruptor => Some(Trigger::DisruptorHead),
            _ => None,
        };
        assert_eq!(
            crate::weapon_fx::flare_effect_for(Some(weapon)),
            expected,
            "{weapon:?} rides the wrong flare"
        );
    }
    assert_eq!(
        crate::weapon_fx::flare_effect_for(None),
        None,
        "an empty slot rides nothing"
    );
}

/// Only a live Missile whose own counter just went up counts as a bounce -
/// not another kind sharing the same nonzero value, and not a Missile whose
/// counter fell (a fresh spawn landing in a slot the old one's `bounces`
/// snapshot was taken from).
#[test]
fn only_a_missiles_own_rising_counter_is_a_bounce() {
    use crate::weapon_fx::bounced_this_tick;
    use oag_tables::weapons::Weapon;

    assert!(
        bounced_this_tick(Some(Weapon::Missile), 1, 2),
        "the counter rose on a live Missile"
    );
    assert!(
        !bounced_this_tick(Some(Weapon::Missile), 2, 2),
        "an unchanged counter is not a new bounce"
    );
    assert!(
        !bounced_this_tick(Some(Weapon::Missile), 3, 0),
        "a falling counter is a fresh spawn in the slot, never a bounce"
    );
    assert!(
        !bounced_this_tick(Some(Weapon::Rocket), 1, 2),
        "a Rocket never bounces, whatever a stray counter says"
    );
    assert!(
        !bounced_this_tick(None, 1, 2),
        "an empty slot cannot have bounced"
    );
}

/// At the instant of launch (`age == 0`), the primary anchor sits exactly on
/// the missile - `sin(0) == 0` and `vertical == 0` zero out every offset
/// term - and the second sits one `lateral` unit out along the missile's own
/// right vector. Both are read off `Missile_Init`'s two `Psys_Spawn_q` calls
/// via `Missile_Update`'s formula; see `missile_flare_anchors`'s doc comment.
#[test]
fn the_missiles_flare_anchors_coincide_with_it_at_the_instant_of_launch() {
    use crate::weapon_poses::missile_flare_anchors;

    let position = Vec3::new(10.0, 2.0, -5.0);
    let velocity = Vec3::new(0.0, 0.0, -1.0);
    let (a, b) = missile_flare_anchors(position, velocity, 0.0);

    assert!(
        (a - position).length() < 1e-5,
        "the primary anchor must start exactly on the missile: {a:?}"
    );
    assert!(
        ((b - position).length() - 1.5).abs() < 1e-5,
        "the second anchor must start 1.5 units out along the right vector: {b:?}"
    );
}

/// The two anchors are always the same distance apart from `position` summed
/// together, whatever `θ` (the flight time) is - `sin(θ) + (1 - sin(θ))` and
/// `cos(θ) + (1 - cos(θ))` are both `1` for any `θ`. A rotation invariant
/// that holds without pinning a single trig value, so it exercises the whole
/// formula rather than one sampled angle.
#[test]
fn the_two_anchors_sum_to_a_theta_independent_point() {
    use crate::weapon_poses::missile_flare_anchors;

    let position = Vec3::new(-4.0, 1.0, 8.0);
    let velocity = Vec3::new(3.0, 0.5, -2.0);
    let lateral = 1.5;

    // Recomputed the same way the function does, so this checks the
    // invariant against the function's own (unexported) geometry rather
    // than hardcoding a basis of the test's own.
    let back = (-velocity).try_normalize().unwrap();
    let up = (Vec3::Y - back * Vec3::Y.dot(back))
        .try_normalize()
        .unwrap();
    let right = up.cross(back);

    for age in [0.0_f32, 0.05, 0.3, 1.0, 2.7] {
        let (a, b) = missile_flare_anchors(position, velocity, age);
        let vertical = (age * 6.0).min(3.0);
        // a + b = 2*position + right*lateral + up*vertical, independent of θ.
        let sum = a + b;
        let expected = position * 2.0 + right * lateral + up * vertical;
        assert!(
            (sum - expected).length() < 1e-4,
            "age {age}: anchors summed to {sum:?}, expected {expected:?}"
        );
    }
}

/// A missile flying exactly parallel to world up must not produce a NaN
/// basis - the primary degenerate case `missile_flare_anchors` names in its
/// own doc comment.
#[test]
fn a_missile_flying_straight_up_gets_a_finite_basis() {
    use crate::weapon_poses::missile_flare_anchors;

    let (a, b) = missile_flare_anchors(Vec3::ZERO, Vec3::Y, 0.4);
    assert!(a.is_finite(), "primary anchor went non-finite: {a:?}");
    assert!(b.is_finite(), "second anchor went non-finite: {b:?}");
}

/// Two weapons bounce and **each plays its own burst**, which is the same rule
/// the flares follow and is here for the same reason: reusing one weapon's
/// authored file for another is invention wearing a real asset.
#[test]
fn each_bouncing_weapon_plays_its_own_burst() {
    use crate::weapon_fx::bounce_effect_for;
    use oag_tables::weapons::Weapon;

    for weapon in Weapon::ALL {
        let expected = match weapon {
            Weapon::Missile => Some(Trigger::MissileBounce),
            Weapon::Shuriken => Some(Trigger::ShurikenBounce),
            _ => None,
        };
        assert_eq!(
            bounce_effect_for(Some(weapon)),
            expected,
            "{weapon:?} plays the wrong bounce burst"
        );
    }
    assert_eq!(bounce_effect_for(None), None, "an empty slot plays nothing");
}

/// A rising counter on a weapon that cannot bounce is not a bounce.
///
/// The gate generalised from "is it a Missile" to "does this weapon bounce at
/// all" when the Shuriken landed, and the failure mode that generalisation
/// could introduce is a Rocket - whose counter is always zero - being read as
/// bouncing if the test ever became `now > before` alone.
#[test]
fn a_weapon_that_cannot_bounce_never_reads_as_bouncing() {
    use crate::weapon_fx::bounced_this_tick;
    use oag_tables::weapons::Weapon;

    assert!(bounced_this_tick(Some(Weapon::Shuriken), 3, 4));
    assert!(!bounced_this_tick(Some(Weapon::Shuriken), 4, 4));
    assert!(!bounced_this_tick(Some(Weapon::Rocket), 0, 1));
    assert!(!bounced_this_tick(Some(Weapon::Plasma), 0, 1));
}

/// The riding flare's scale follows the charge for a Plasma alone -
/// `Plasma_UpdateCharge`'s `(1.0 - remaining) * 0.75`, ported in
/// `plasma_flare_scale` - and sits at the stage's neutral `1.0` for every
/// other weapon.
///
/// **A flying bolt is `0.75`, not `1.0`.** `Plasma_Launch`'s recovered body
/// (`plasma.md`) writes no severity field at all, so nothing resets the
/// value `Plasma_UpdateCharge` left behind when `charge` hit zero - see
/// `plasma_flare_scale`'s own doc comment for the screenshot evidence that
/// caught the earlier `1.0` guess as a visible, unexplained pop at release.
///
/// `cockpit` is `false` throughout this test - the external-view reading,
/// which is also every existing assertion's own expected value from before
/// the flag was ported, so this test still pins the un-halved shape.
/// [`the_plasma_flare_scale_halves_in_the_cockpit`] is the `cockpit: true` half.
#[test]
fn the_plasma_flare_scale_follows_the_charge() {
    use crate::weapon_fx::plasma_flare_scale;
    use oag_tables::weapons::Weapon;
    use oag_weapons::projectile::plasma::CHARGE_SECONDS;

    let half_charged = plasma_flare_scale(Some(Weapon::Plasma), CHARGE_SECONDS / 2.0, false);
    assert!(
        (half_charged - 0.375).abs() < 1e-6,
        "half-charged plasma flare should scale to 0.375, got {half_charged}"
    );

    let flying = plasma_flare_scale(Some(Weapon::Plasma), 0.0, false);
    assert!(
        (flying - 0.75).abs() < 1e-6,
        "a launched bolt's flare freezes at the wind-up's own maximum, got {flying}"
    );

    let just_pressed = plasma_flare_scale(Some(Weapon::Plasma), CHARGE_SECONDS, false);
    assert_eq!(
        just_pressed, 0.0,
        "the instant of the press should scale the flare to nothing yet"
    );

    for weapon in [Weapon::Rocket, Weapon::Missile, Weapon::Shuriken] {
        assert_eq!(
            plasma_flare_scale(Some(weapon), CHARGE_SECONDS / 2.0, false),
            1.0,
            "{weapon:?} never ramps, whatever charge it is handed"
        );
    }
    assert_eq!(
        plasma_flare_scale(None, CHARGE_SECONDS / 2.0, false),
        1.0,
        "an empty slot rides at neutral scale"
    );
}

/// The cockpit-view half of `craft+0x6d`'s reading: `Plasma_UpdateCharge`
/// halves the glow again when the firing craft's own flag is set, and this
/// engine's `cockpit` parameter is the caller's `!RaceView::draws_own_ship()` -
/// see `plasma_flare_scale`'s own doc comment for the two independent
/// consumers (`camera.md`, `shield-pickup.md`) that put the reading at
/// confidence 82.
///
/// **Never for a non-Plasma or an empty slot**, the same as the ramp itself -
/// `cockpit: true` on either is still neutral `1.0`, not `0.5`, since the
/// `kind != Plasma` guard returns before `cockpit` is ever read.
#[test]
fn the_plasma_flare_scale_halves_in_the_cockpit() {
    use crate::weapon_fx::plasma_flare_scale;
    use oag_tables::weapons::Weapon;
    use oag_weapons::projectile::plasma::CHARGE_SECONDS;

    let half_charged = plasma_flare_scale(Some(Weapon::Plasma), CHARGE_SECONDS / 2.0, true);
    assert!(
        (half_charged - 0.1875).abs() < 1e-6,
        "half-charged, in the cockpit, should scale to half of 0.375 = 0.1875, got {half_charged}"
    );

    let flying = plasma_flare_scale(Some(Weapon::Plasma), 0.0, true);
    assert!(
        (flying - 0.375).abs() < 1e-6,
        "a launched bolt's flare freezes at half the wind-up's own maximum, got {flying}"
    );

    assert_eq!(
        plasma_flare_scale(Some(Weapon::Rocket), CHARGE_SECONDS / 2.0, true),
        1.0,
        "a non-Plasma stays neutral even with cockpit set"
    );
    assert_eq!(
        plasma_flare_scale(None, CHARGE_SECONDS / 2.0, true),
        1.0,
        "an empty slot stays neutral even with cockpit set"
    );
}

/// Every weapon's detonation starts the flash `ScreenFlash_Start`'s caller
/// passes, and a Rocket that hit the track, a Cannon round and the Quake start
/// none from the impact path.
///
/// Drop a row from `flash_for` and the matching arm here fails: this is the
/// wiring's own guard, since the flash is render-only and nothing else in the
/// suite would notice one going quiet.
#[test]
fn each_detonation_starts_its_own_screen_flash() {
    use crate::weapons::flash_for;
    use oag_fx::flash;
    use oag_tables::weapons::Weapon;

    for weapon in Weapon::ALL {
        for struck in [false, true] {
            let expected = match (weapon, struck) {
                (Weapon::Rocket, true) => Some(flash::BLAST),
                (Weapon::Rocket, false) => None,
                (Weapon::Missile | Weapon::Shuriken, _) => Some(flash::BLAST),
                (Weapon::Plasma, _) => Some(flash::PLASMA),
                (Weapon::Bomb, _) => Some(flash::BOMB),
                (Weapon::Mine, _) => Some(flash::MINE),
                _ => None,
            };
            assert_eq!(
                flash_for(weapon, struck),
                expected,
                "{weapon:?} (struck: {struck}) starts the wrong flash"
            );
        }
    }
}

/// The Plasma's head carries particles in its own frame (flag `0x2`) and
/// `Plasma_Init` parents it to the craft's weapon node, so on Pulse's PSP file
/// the root's arcs ride the craft instead of strewing a trail behind it.
/// Dropping the ride leaves every earlier particle where it was born; another
/// source's head (unmeasured) keeps them where they were born.
#[test]
fn the_plasma_heads_arcs_ride_the_anchor_they_were_born_on() {
    use crate::weapon_fx::advance_one_flare;
    use oag_core::rng::Rng;

    let nearest_x = |pulse_psp: bool| -> f32 {
        let blob = super::respawn::one_emitter_pob("WO_PLASMA_HEAD", 0x2);
        let mut effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
            .expect("the hand-laid effect parses");
        if !pulse_psp {
            effect.without_pulse_psp_draw();
        }
        let mut handles = EffectHandles::default();
        handles.insert(Trigger::PlasmaFlare, effect);
        let mut stage = oag_fx::psys::Stage::new();
        let mut rng = Rng::new(5);
        let mut playing = None;
        for tick in 0..6 {
            let at = Vec3::new(tick as f32 * 10.0, 0.0, 0.0);
            advance_one_flare(
                &mut stage,
                &handles,
                Some(Trigger::PlasmaFlare),
                at,
                0.5,
                &mut playing,
            );
            stage.advance(1.0 / 60.0, &mut rng);
        }
        let (additive, alpha_over) = stage.vertices(Vec3::X, Vec3::Y);
        additive
            .iter()
            .chain(&alpha_over)
            .map(|v| v.position[0])
            .fold(f32::MAX, f32::min)
    };
    let riding = nearest_x(true);
    assert!(
        riding > 30.0,
        "a particle born at the press stayed behind at x {riding} while the head moved to 50"
    );
    let other = nearest_x(false);
    assert!(
        other < 5.0,
        "a source whose head was not measured rode the frame: x {other}"
    );
}

/// The head draws through the craft's weapon node while charging and the bolt's matrix
/// after `Plasma_Launch`, and both carry `g_craft_scale`: the head node's rows read
/// `0.7500` on all 60 charging frames. Only the Plasma
/// (`docs/ghidra/functions/psp-pulse-usa/plasma.md`, "the head's matrix and node").
#[test]
fn the_plasma_heads_matrix_carries_the_craft_scale_through_the_charge() {
    use crate::weapon_fx::plasma_ride_scale;
    use oag_tables::weapons::Weapon;
    assert_eq!(plasma_ride_scale(Some(Weapon::Plasma)), 0.75);
    assert_eq!(plasma_ride_scale(Some(Weapon::Rocket)), 1.0);
    assert_eq!(plasma_ride_scale(None), 1.0);
}

/// A charging Plasma's head sits on the craft's weapon node, its hull's `Ship Muzzle`
/// locator carried through the craft's model matrix (Assegai's `(0, 0, 5.653)` is 4.24
/// units ahead through the 0.75 rows), where the simulation holds the bolt too; a hull
/// with no locator keeps the bolt on the hold point 2.23 ahead, and a source whose head
/// was not measured draws its head on the bolt wherever that is
/// (`docs/ghidra/functions/psp-pulse-usa/plasma.md`, "the head's matrix and node").
#[test]
fn a_charging_plasma_head_is_drawn_on_the_crafts_weapon_node() {
    let anchor_ahead = |pulse_psp: bool, muzzle: Option<Vec3>| -> (f32, f32) {
        let blob = super::respawn::one_emitter_pob("WO_PLASMA_HEAD", 0x2);
        let mut effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
            .expect("the hand-laid effect parses");
        if !pulse_psp {
            effect.without_pulse_psp_draw();
        }
        let mut race =
            race_with_weapon_table(Mode::SingleRace, enveloping_pad(), 1.0, one_plasma_table());
        race.view.handles.insert(Trigger::PlasmaFlare, effect);
        for ship in &mut race.core.sim.world.ships {
            ship.muzzle = muzzle;
        }
        let mut buttons = Buttons::new();
        race.tick(&PlayerInputs::single(buttons.tick(0)));
        race.tick(&PlayerInputs::single(buttons.tick(SQUARE)));
        for _ in 0..5 {
            race.tick(&PlayerInputs::single(buttons.tick(0)));
        }
        let bolt = race.core.sim.world.projectiles.slots[0];
        assert!(bolt.charge > 0.0, "the bolt was released within six ticks");
        let instance = race.view.projectile_flare[0].expect("the head is playing");
        let anchor = race.view.stage.anchor_of(instance).expect("a live head");
        let body = race.core.ship().physics.body;
        (
            (anchor - body.position).dot(body.forward()),
            (bolt.position - body.position).dot(body.forward()),
        )
    };
    let assegai = Some(Vec3::new(0.0, 0.0, 5.653));
    let expected = 5.653 * 0.75;
    let (on_node, bolt) = anchor_ahead(true, assegai);
    assert!(
        (on_node - expected).abs() < 0.05,
        "the head sits {on_node} ahead of the body, not on the weapon node at {expected}"
    );
    assert!(
        (bolt - expected).abs() < 0.05,
        "the bolt is held {bolt} ahead of the body, not on the weapon node at {expected}"
    );
    let hold = oag_weapons::projectile::plasma::MUZZLE_FORWARD;
    let (no_locator, bolt) = anchor_ahead(true, None);
    assert!(
        (no_locator - hold).abs() < 0.05 && (bolt - hold).abs() < 0.05,
        "a hull with no Ship Muzzle moved the head or the bolt off the hold point: \
         {no_locator} and {bolt} ahead"
    );
    let (other, bolt) = anchor_ahead(false, assegai);
    assert!(
        (other - bolt).abs() < 0.05,
        "an unmeasured source's head left the bolt: {other} against {bolt} ahead"
    );
}

/// A released Plasma's head draws on the bolt, and the bolt left from the weapon node:
/// the original launches the bolt's matrix from the head's node and the head draws
/// through that matrix, so at draw time it sits 4.24, 4.43, 4.62, 4.81, 5.79 ... ahead
/// of the craft, never stepping back to the hold point 2.23 ahead
/// (`docs/ghidra/functions/psp-pulse-usa/plasma.md`, "the head after the release").
/// Fails with the bolt released on the hold point (the head would sit 2 units short
/// of the node's path) or the head anchored anywhere but the bolt.
#[test]
fn a_released_plasma_head_draws_on_the_bolt_that_left_from_the_weapon_node() {
    let released = |pulse_psp: bool, muzzle: Option<Vec3>| -> (f32, f32) {
        let blob = super::respawn::one_emitter_pob("WO_PLASMA_HEAD", 0x2);
        let mut effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
            .expect("the hand-laid effect parses");
        if !pulse_psp {
            effect.without_pulse_psp_draw();
        }
        let mut race =
            race_with_weapon_table(Mode::SingleRace, enveloping_pad(), 1.0, one_plasma_table());
        race.view.handles.insert(Trigger::PlasmaFlare, effect);
        for ship in &mut race.core.sim.world.ships {
            ship.muzzle = muzzle;
        }
        let mut buttons = Buttons::new();
        race.tick(&PlayerInputs::single(buttons.tick(0)));
        race.tick(&PlayerInputs::single(buttons.tick(SQUARE)));
        let mut released_for = 0;
        let mut at_release = 0.0;
        for _ in 0..90 {
            race.tick(&PlayerInputs::single(buttons.tick(0)));
            let bolt = race.core.sim.world.projectiles.slots[0];
            assert_eq!(
                bolt.kind,
                Some(oag_tables::weapons::Weapon::Plasma),
                "the bolt is alive"
            );
            if bolt.charge <= 0.0 {
                if released_for == 0 {
                    let body = race.core.ship().physics.body;
                    at_release = (bolt.position - body.position).dot(body.forward());
                }
                released_for += 1;
            }
            if released_for == 4 {
                break;
            }
        }
        assert_eq!(released_for, 4, "the bolt was released within ninety ticks");
        let bolt = race.core.sim.world.projectiles.slots[0];
        let instance = race.view.projectile_flare[0].expect("the head is playing");
        let anchor = race.view.stage.anchor_of(instance).expect("a live head");
        let heading = bolt.velocity.normalize();
        ((anchor - bolt.position).dot(heading), at_release)
    };
    let assegai = Some(Vec3::new(0.0, 0.0, 5.653));
    let node = 5.653 * 0.75;
    let (lead, at_release) = released(true, assegai);
    assert!(
        (at_release - node).abs() < 0.05,
        "the bolt was released {at_release} ahead of the body, not on the node at {node}"
    );
    assert!(
        lead.abs() < 0.05,
        "the released head leads the bolt by {lead}; it draws through the bolt's matrix"
    );
    let hold = oag_weapons::projectile::plasma::MUZZLE_FORWARD;
    let (lead, at_release) = released(true, None);
    assert!(
        (at_release - hold).abs() < 0.05 && lead.abs() < 0.05,
        "a hull with no Ship Muzzle: released {at_release} ahead, head leading by {lead}"
    );
    let (lead, _) = released(false, assegai);
    assert!(
        lead.abs() < 0.05,
        "an unmeasured source's head led the bolt by {lead}"
    );
}

/// The charging head's arcs draw at the head's severity of the moment, not the one they
/// were born with: `ParticleSystem_UpdateParticleFields` multiplies the size channel by
/// the instance's `+0x34` every update, and the original's strip grows 2.4, 5.4, 7.5
/// units across k20, 36, 44 while a spawn-time read gives 2.3, 3.1, 3.6. Dropping the
/// switch leaves old particles at the size they had at the press.
#[test]
fn the_plasma_heads_arcs_follow_the_charge_they_are_drawn_at() {
    use crate::weapon_fx::advance_one_flare;
    use oag_core::rng::Rng;

    let drawn_height = |pulse_psp: bool| -> f32 {
        let blob = super::respawn::one_emitter_pob("WO_PLASMA_HEAD", 0x2);
        let mut effect = oag_fx::psys::Effect::parse(&blob, oag_fx::psys::ColourScale::Full)
            .expect("the hand-laid effect parses");
        if !pulse_psp {
            effect.without_pulse_psp_draw();
        }
        let mut handles = EffectHandles::default();
        handles.insert(Trigger::PlasmaFlare, effect);
        let mut stage = oag_fx::psys::Stage::new();
        let mut rng = Rng::new(5);
        let mut playing = None;
        for tick in 0..10 {
            let scale = if tick < 9 { 0.1 } else { 1.0 };
            advance_one_flare(
                &mut stage,
                &handles,
                Some(Trigger::PlasmaFlare),
                Vec3::ZERO,
                scale,
                &mut playing,
            );
            stage.advance(1.0 / 60.0, &mut rng);
        }
        let (additive, alpha_over) = stage.vertices(Vec3::X, Vec3::Y);
        let ys = additive.iter().chain(&alpha_over).map(|v| v.position[1]);
        ys.clone().fold(f32::MIN, f32::max) - ys.fold(f32::MAX, f32::min)
    };
    let live = drawn_height(true);
    let born = drawn_height(false);
    assert!(
        live > born * 2.0,
        "a head rescaled to 1.0 from 0.1 drew {live} tall, a spawn-time read {born}"
    );
}

/// The loader hands the Plasma head's arcs to the layer before the alpha-over dark disc
/// on Pulse's PSP file alone: the original draws arcs, then the disc over them
/// (`docs/ghidra/functions/psp-pulse-usa/plasma.md`, "the head's draw order").
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_loader_draws_the_pulse_psp_heads_arcs_under_the_alpha_over_layer() {
    let Some(image) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("archives");
    let name = oag_title::engine_effects::PLASMA_FLARE_EFFECT;
    let under = |pulse_psp: bool, archives: &mut oag_assets::Archives| -> Vec<bool> {
        let (effect, _) = crate::assets::particle_effect(
            archives,
            r"Data\Psys",
            name,
            pulse_psp,
            pulse_psp,
            false,
            Kept::NONE,
        )
        .expect("the head loads");
        effect.emitters.iter().map(|e| e.under_alpha).collect()
    };
    let psp = under(true, &mut archives);
    assert_eq!(psp.iter().filter(|u| **u).count(), 1, "{psp:?}");
    assert!(psp[0], "the root emitter is the arcs");
    assert!(under(false, &mut archives).iter().all(|u| !u));
}

/// `WO_MISSILE_BOUNCE`'s class-7 emitter authors aspect 2, which Pulse's pool routine
/// (`FUN_08918160`) multiplies into each cap
/// (`docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md`, "The law").
#[test]
#[ignore = "needs a disc image in data/images/"]
fn pulses_missile_bounce_streak_caps_at_its_aspect() {
    use oag_fx::psys::streak::StreakDraw;
    let Some(image) = oag_testdata::image("pulse-psp-usa.chd") else {
        return;
    };
    let mut archives = oag_pulse::open(&image.display().to_string()).expect("archives");
    let (effect, _) = crate::assets::particle_effect(
        &mut archives,
        r"Data\Psys",
        oag_title::engine_effects::MISSILE_BOUNCE_EFFECT,
        true,
        true,
        false,
        Kept::NONE,
    )
    .expect("the bounce loads");
    let capped: Vec<StreakDraw> = effect
        .emitters
        .iter()
        .map(|e| e.streak)
        .filter(|draw| matches!(draw, StreakDraw::Capped { .. }))
        .collect();
    assert_eq!(capped, [StreakDraw::Capped { aspect: 2.0 }]);
    the_burst_leans_off_the_wall_it_hit(&std::sync::Arc::new(effect));
}

/// Fired for a wall facing `+X`, the burst's particles gather about the leaned frame's `+Y`
/// rather than world up (`missile.md`, "The bounce burst's frame").
fn the_burst_leans_off_the_wall_it_hit(effect: &std::sync::Arc<oag_fx::psys::Effect>) {
    use oag_core::math::Vec3;
    let mut projectile = oag_weapons::projectile::Projectile {
        kind: Some(oag_tables::weapons::Weapon::Missile),
        bounces: 1,
        ..Default::default()
    };
    projectile.set_bounce_normal(Vec3::X);
    let mut stage = oag_fx::psys::Stage::new();
    let mut rng = oag_core::Rng::new(11);
    crate::weapon_fx::play_bounce_burst(&mut stage, effect, &projectile);
    for _ in 0..8 {
        stage.advance(1.0 / 60.0, &mut rng);
    }
    let centre = stage
        .centroid_of_effect(effect)
        .expect("the burst has live particles");
    let up = crate::weapon_fx::missile_bounce_up(Vec3::X);
    assert!(
        centre.dot(up) > centre.y.abs(),
        "the burst is not about its leaned frame: centre {centre:?}, up {up:?}"
    );
}

/// The frame the original spawned a bounce in, read at `Psys_Spawn_q` on two boots: its row 1
/// for the wall normal that its rows 1 and 2 put at `(-0.5289, -0.2175, 0.8203)`.
#[test]
fn a_bounce_burst_frame_is_the_originals() {
    use oag_core::math::Vec3;
    let up = crate::weapon_fx::missile_bounce_up(Vec3::new(-0.5289, -0.2175, 0.8203));
    let measured = Vec3::new(-0.9215, -0.379, -0.0852);
    assert!(
        (up - measured).length() < 2e-3,
        "{up:?} against {measured:?}"
    );
    // Another wall: our own sweep's normal there, against the row a real press spawned with.
    let ours = crate::weapon_fx::missile_bounce_up(Vec3::new(-0.4766, -0.2448, 0.8444));
    let pressed = Vec3::new(-0.8798, -0.4736, -0.0407);
    assert!(
        (ours - pressed).length() < 0.025,
        "{ours:?} against {pressed:?}"
    );
    // Within `0.99` of +-Z there is no perpendicular to lean in: the normal itself.
    assert_eq!(crate::weapon_fx::missile_bounce_up(Vec3::Z), Vec3::Z);
    assert_eq!(
        crate::weapon_fx::missile_bounce_up(Vec3::NEG_Z),
        Vec3::NEG_Z
    );
}
