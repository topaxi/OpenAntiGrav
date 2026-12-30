//! A console's Pure race throws every effect its weapons and wrecks have on the desktop: the
//! particle effects off `Data\Psys` and the models that stand for a blast or a disruption.

use std::collections::BTreeSet;

use n3ds_drive::field::{Choice, Field};
use oag_core::math::Mat4;
use oag_gameplay::InputSnapshot;
use oag_gameplay::input::Button;
use oag_raceplay::port_arming::EffectModel;
use oag_raceplay::weapon_fx::placed::models::{Which, standing};
use oag_tables::weapons::{DisruptorEffectKind, Weapon};

/// Red if Pure's race stops arming its weapon effects on the consoles: a trigger or a model that
/// is dropped names itself here.
#[test]
#[ignore = "needs the Pure PSP disc image"]
fn a_consoles_pure_race_throws_every_weapon_and_wreck_effect() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let source = image.to_str().expect("a path");
    let choice = Choice {
        track: r"Data\Environments\01_Vineta_K\track.vex".to_string(),
        ..Choice::default()
    };
    let mut field = Field::load(source, &choice).expect("loads");
    field.load_effects(source, &choice).expect("effects load");
    field.race.core.sim.set_autopilot(true);
    let player = field.race.core.player_slot();
    let weapons = [
        Weapon::Rocket,
        Weapon::Missile,
        Weapon::Plasma,
        Weapon::Disruptor,
        Weapon::Mine,
        Weapon::Bomb,
        Weapon::Quake,
        Weapon::Shield,
    ];
    let mut held = InputSnapshot::new();
    let mut claims = field.race.stage().claimed_after(u64::MAX).0;
    let mut names = BTreeSet::new();
    let mut models = Vec::new();
    let armed = 300..300 + 300 * weapons.len() as u64;
    let mut shells = false;
    for tick in 0..armed.end + 400 {
        let weapon = weapons[(tick.saturating_sub(300) / 300) as usize % weapons.len()];
        let fire = tick % 40 == 0 && armed.contains(&tick);
        if armed.contains(&tick) {
            field.race.core.sim.world.ships[player]
                .pickup
                .weapon
                .get_or_insert(weapon);
        }
        if tick == armed.end + 50 {
            let rival = (0..usize::from(field.race.core.sim.world.ship_count))
                .find(|&slot| slot != player && field.race.core.sim.world.ships[slot].in_world())
                .expect("a rival still in the race");
            field.race.core.sim.force_destroy(rival);
            let disruption = &mut field.race.core.sim.world.ships[player].disruption;
            disruption.kind = Some(DisruptorEffectKind::Stall);
            disruption.timer = 1.0;
        }
        if tick == armed.end + 100 {
            field.race.force_absorb(player);
        }
        held.buttons
            .begin_frame(if fire { Button::Square.bit() } else { 0 });
        field.tick(held);
        let (now, claimed) = field.race.stage().claimed_after(claims);
        claims = now;
        names.extend(claimed.into_iter().map(|(name, ..)| name.to_string()));
        for drawn in standing(&field.race, Mat4::IDENTITY) {
            match drawn.which {
                Which::Effect(model) if !models.contains(&model) => models.push(model),
                Which::Shell(_) => shells = true,
                Which::Effect(_) => {}
            }
        }
    }
    eprintln!("effects: {names:?}\nmodels: {models:?}, shells {shells}");
    for wanted in [
        "WO_ROCKET_FLARE",
        "WO_ROCKET_EXPLO",
        "WO_MISSILE_HEAD",
        "WO_MISSILE_EXPLO",
        "WO_MINE_EXPLO",
        "WO_BOMB_GLOW",
        "WO_BOMB_SMOKERING",
        "WO_PLASMA_HEAD",
        "WO_PLASMA_FLASH",
        "WO_DISRUPTOR_HEAD",
        "WO_DISRUPTOR_EXPLO",
        "WO_QUAKE",
        "WO_SHIP_FXNODE_EXPLO",
        "WO_SHIP_FXNODE_BIGEXPLO",
        "WO_SHIP_DEATH_SPARKS",
        "WO_SHIP_EXPLOSION_DEBRIS",
        "WO_SHIP_EXPLO_SMOKE",
        "WO_WEAPON_ABSORB",
    ] {
        assert!(names.contains(wanted), "no {wanted}: {names:?}");
    }
    for wanted in [
        EffectModel::PlasmaHalo,
        EffectModel::PlasmaOuter,
        EffectModel::PlasmaInner,
        EffectModel::BombHemisphere,
        EffectModel::BombShockwave,
        EffectModel::DisruptorHalo,
        EffectModel::DisruptorCraft,
    ] {
        assert!(models.contains(&wanted), "no {wanted:?}: {models:?}");
    }
    assert!(shells, "no shield shell");
}
