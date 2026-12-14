//! The host's own checks on `fire-mod-effect-at`, `blast-push` and `stun`: the point effects'
//! cap a tick, one stun a craft a tick, and neither for a slot with no craft.

use super::*;
use oag_ext_abi::{BlastFrom, ModName, WorldPoint};

/// A guest that replies `commands` every tick, their names in the reply's pool.
fn replying(commands: &[Command]) -> Vec<u8> {
    let mut bytes = (commands.len() as u32).to_le_bytes().to_vec();
    let mut pool: Vec<u8> = Vec::new();
    for command in commands {
        bytes.extend(command.encode_pooled(0));
        if pool.is_empty()
            && let Some(name) = command.pooled_name()
        {
            pool.push(name.len() as u8);
            pool.extend(name.bytes());
        }
    }
    let escaped = |bytes: &[u8]| -> String { bytes.iter().map(|b| format!("\\{b:02x}")).collect() };
    let pool_at = REPLY - oag_ext_abi::REPLY_AT as i32 + oag_ext_abi::POOL_AT as i32;
    wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            (data $reply "{reply}")
            (data $pool "{pool_data}")
            (func (export "oag_abi") (result i32) i32.const {ABI_WORD})
            (func (export "oag_io") (result i32) i32.const 1024)
            (func (export "tick") (result i32)
              (memory.init $reply (i32.const {REPLY}) (i32.const 0) (i32.const {len}))
              (memory.init $pool (i32.const {pool_at}) (i32.const 0) (i32.const {pool_len}))
              i32.const 0))"#,
        reply = escaped(&bytes),
        pool_data = escaped(&pool),
        len = bytes.len(),
        pool_len = pool.len(),
    ))
    .unwrap()
}

fn slot(index: usize) -> Slot {
    Slot::new(index).unwrap()
}

fn rocket(index: usize) -> Command {
    Command::FireModEffectAt {
        slot: slot(index),
        effect: ModName::new("rocket").unwrap(),
        at: WorldPoint::new([1.0, 2.0, 3.0]).unwrap(),
    }
}

fn stun(index: usize) -> Command {
    Command::Stun {
        slot: slot(index),
        seconds: 0.5,
    }
}

#[test]
fn the_point_effects_cap_is_fine_and_one_past_it_is_a_fault() {
    let cap = vec![rocket(1); oag_ext_abi::MAX_POINT_EFFECTS_PER_TICK];
    assert_eq!(sends(&replying(&cap)).unwrap(), cap);
    let past = vec![rocket(1); oag_ext_abi::MAX_POINT_EFFECTS_PER_TICK + 1];
    let fault = sends(&replying(&past)).unwrap_err();
    assert!(
        matches!(&fault, Fault::Reply(e) if e.contains("fire-mod-effect-at")),
        "{fault}"
    );
}

#[test]
fn one_stun_a_craft_a_tick_and_blasts_that_add() {
    let push = Command::BlastPush {
        slot: slot(1),
        from: BlastFrom([0, 0, -64]),
        radius: 40.0,
        power: 300.0,
    };
    let fine = [stun(0), stun(1), push, push];
    assert_eq!(sends(&replying(&fine)).unwrap(), fine);
    let fault = sends(&replying(&[stun(1), stun(1)])).unwrap_err();
    assert!(
        matches!(&fault, Fault::Reply(e) if e.contains("two stun commands for slot 1")),
        "{fault}"
    );
}

#[test]
fn none_for_a_slot_with_no_craft() {
    for command in [rocket(2), stun(2)] {
        let fault = sends(&replying(&[command])).unwrap_err();
        assert!(
            matches!(&fault, Fault::Reply(e) if e.contains("holds no craft")),
            "{command:?}: {fault}"
        );
    }
}
