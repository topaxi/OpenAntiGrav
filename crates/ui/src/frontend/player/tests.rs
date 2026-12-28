use super::*;

/// One frame of the PSP's backdrop, to the nanosecond.
const FRAME_SECONDS: f64 = 1001.0 / 30_000.0;

fn run(player: &mut Player, frames: usize) {
    for _ in 0..frames {
        player.update(FRAME_SECONDS);
    }
}

#[test]
fn a_carried_loop_goes_on_from_the_position_it_had() {
    let mut running = Player::new(270, true, FRAME_RATE);
    run(&mut running, 400);
    let mut carried = Player::carried_loop(Some(running), 270, FRAME_RATE);
    assert_eq!((carried.position(), carried.frame()), (400, 400 % 270));
    // And the next frame is the next of the same playback.
    run(&mut carried, 1);
    assert_eq!(carried.position(), 401);
}

#[test]
fn a_carried_loop_wraps_rather_than_ending() {
    let mut running = Player::new(270, true, FRAME_RATE);
    run(&mut running, 269);
    let mut carried = Player::carried_loop(Some(running), 270, FRAME_RATE);
    run(&mut carried, 1);
    assert_eq!((carried.position(), carried.frame()), (270, 0));
}

#[test]
fn with_nothing_to_carry_the_loop_starts_at_its_first_frame() {
    let fresh = Player::carried_loop(None, 270, FRAME_RATE);
    assert_eq!((fresh.position(), fresh.frames()), (0, 270));
    assert!(!fresh.is_finished(), "270 frames of loop are not an ending");
}

#[test]
fn rewinding_to_a_key_picture_keeps_the_position_in_step_with_the_frame() {
    let mut player = Player::new(270, true, FRAME_RATE);
    run(&mut player, 270 + 150);
    player.rewind_to(107);
    assert_eq!((player.frame(), player.position()), (107, 377));
    assert_eq!(player.position() % 270, player.frame() as u64);
    // A frame ahead of the one it is on is left alone.
    player.rewind_to(200);
    assert_eq!(player.frame(), 107);
}
