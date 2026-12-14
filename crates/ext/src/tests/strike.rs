//! `fire_mod_effect_at`, `blast_push` and `stun`: what each sends, and what each refuses
//! where the host would fault.

use super::*;
use crate::test::{CraftRecord, Race};

crate::blob! {
    #[derive(Debug, Default)]
    struct Nothing {
        unused: u8,
    }
}

fn slot1() -> Slot {
    Slot::new(1).unwrap()
}

fn racing() -> CraftRecord {
    CraftRecord {
        racing: true,
        shield: 100.0,
        shield_max: 100.0,
        ..CraftRecord::default()
    }
}

fn at(position: [f32; 3]) -> oag_ext_abi::Pose {
    oag_ext_abi::Pose {
        position,
        ..oag_ext_abi::Pose::default()
    }
}

#[test]
fn each_sends_its_command_with_the_point_and_offset_it_was_given() {
    struct Strike;
    impl Extension for Strike {
        type State = Nothing;
        fn tick(obs: &Observation<'_>, _: &mut Nothing, reply: &mut Reply<'_>) {
            let craft = obs.craft(slot1()).unwrap();
            reply
                .fire_mod_effect_at(&craft, "rocket", [10.0, 20.5, -30.125])
                .unwrap();
            reply
                .blast_push(&craft, [100.0, 0.0, -20.0], 40.0, 300.0)
                .unwrap();
            reply.stun(&craft, 0.7).unwrap();
        }
    }
    let mut race = Race::<Strike>::new()
        .with_craft(slot1(), racing())
        .with_pose(slot1(), at([100.0, 0.0, 0.0]));
    let sent = race.tick();
    assert_eq!(
        sent,
        [
            Command::FireModEffectAt {
                slot: slot1(),
                effect: ModName::new("rocket").unwrap(),
                at: oag_ext_abi::WorldPoint::new([10.0, 20.5, -30.125]).unwrap(),
            },
            Command::BlastPush {
                slot: slot1(),
                from: oag_ext_abi::BlastFrom([0, 0, -64]),
                radius: 40.0,
                power: 300.0,
            },
            Command::Stun {
                slot: slot1(),
                seconds: 0.7,
            },
        ]
    );
}

#[test]
fn each_refuses_what_the_host_would_fault_on() {
    struct Refusals;
    impl Extension for Refusals {
        type State = Nothing;
        fn tick(obs: &Observation<'_>, _: &mut Nothing, reply: &mut Reply<'_>) {
            let craft = obs.craft(slot1()).unwrap();
            let far = oag_ext_abi::MAX_POINT_COORD + 1.0;
            assert_eq!(
                reply.fire_mod_effect_at(&craft, "rocket", [far, 0.0, 0.0]),
                Err(Refused::Range)
            );
            assert_eq!(
                reply.fire_mod_effect_at(&craft, "rocket", [f32::NAN, 0.0, 0.0]),
                Err(Refused::Range)
            );
            for _ in 0..oag_ext_abi::MAX_POINT_EFFECTS_PER_TICK {
                reply
                    .fire_mod_effect_at(&craft, "rocket", [0.0; 3])
                    .unwrap();
            }
            assert_eq!(
                reply.fire_mod_effect_at(&craft, "rocket", [0.0; 3]),
                Err(Refused::Points)
            );
            // 50 units off along x is past a 40-unit blast.
            assert_eq!(
                reply.blast_push(&craft, [50.0, 0.0, 0.0], 40.0, 10.0),
                Err(Refused::Range)
            );
            assert_eq!(
                reply.blast_push(&craft, [0.0; 3], 40.0, 0.0),
                Err(Refused::Range)
            );
            assert_eq!(
                reply.blast_push(&craft, [0.0; 3], 0.0, 10.0),
                Err(Refused::Range)
            );
            assert_eq!(reply.stun(&craft, 0.0), Err(Refused::Range));
            assert_eq!(
                reply.stun(&craft, oag_ext_abi::MAX_STUN_SECONDS + 0.1),
                Err(Refused::Range)
            );
            reply.stun(&craft, 0.5).unwrap();
            assert_eq!(reply.stun(&craft, 0.5), Err(Refused::Repeated));
        }
    }
    let mut race = Race::<Refusals>::new().with_craft(slot1(), racing());
    assert_eq!(
        race.tick().len(),
        oag_ext_abi::MAX_POINT_EFFECTS_PER_TICK + 1
    );
}
