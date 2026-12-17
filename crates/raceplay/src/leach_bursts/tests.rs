use super::*;

const DT: f32 = 1.0 / 60.0;

fn beam(kind: Kind) -> Beam {
    Beam {
        owner: 0,
        target: u8::from(kind == Kind::Locked),
        kind,
        age: 0.0,
        disconnected_at: None,
        first_drain: true,
        first_repair: true,
        damage: 1.0,
        repair: 1.0,
        range: 100.0,
        active_time: 5.0,
        energy_multiplier: 1.0,
        slow_ship_factor: 1.0,
        trip: None,
    }
}

/// Runs one beam that is cut at `cut` seconds and gone from the pool half a second later, as the
/// simulation retires one. The events raised, with the tick's own time.
fn run(kind: Kind, cut: f32) -> Vec<(Next, f32)> {
    let mut bursts = Bursts::default();
    let mut live = beam(kind);
    let mut raised = Vec::new();
    for tick in 0..240_u16 {
        let now = f32::from(tick) * DT;
        live.age = now;
        if now >= cut {
            live.disconnected_at.get_or_insert(now);
        }
        let gone = live.disconnected_at.is_some_and(|at| now > at + 0.5);
        bursts.meet_the_pool(&[None, (!gone).then_some(live)], DT);
        bursts.followed.retain_mut(|beam| {
            let due = beam.due();
            raised.extend(due.map(|event| (event, now)));
            !beam.done()
        });
    }
    assert!(
        bursts.followed.is_empty(),
        "a beam is followed past its end"
    );
    raised
}

/// `0x811e9984`: the launch on the first update, a hit on the target at 0.4 s, one on the shooter
/// 0.3 s later, and the break when the beam lets go.
#[test]
fn a_beam_raises_its_launch_two_hits_and_one_break() {
    let raised = run(Kind::Locked, 2.0);
    let events: Vec<Next> = raised.iter().map(|(event, _)| *event).collect();
    assert_eq!(
        events,
        [Next::Launch, Next::HitTarget, Next::HitShooter, Next::Break]
    );
    for ((event, at), due) in raised.iter().zip([0.0, 0.4, 0.7, 2.0]) {
        assert!((at - due).abs() < 1.5 * DT, "{event:?} at {at}, due {due}");
    }
}

/// The flags are read in the held state alone, so a beam cut in flight, and already retired by the
/// simulation, still raises both hits and breaks once it would have been held.
#[test]
fn a_beam_cut_in_flight_still_hits_and_then_breaks() {
    let raised = run(Kind::Locked, 0.1);
    let events: Vec<Next> = raised.iter().map(|(event, _)| *event).collect();
    assert_eq!(
        events,
        [Next::Launch, Next::HitTarget, Next::HitShooter, Next::Break]
    );
    let last = raised[3].1;
    assert!((last - 0.7).abs() < 2.5 * DT, "broke at {last}");
}

/// A beam fired at nothing starts held and broken with its no-break flag set (`0x811e9876`).
#[test]
fn a_beam_with_no_target_raises_nothing() {
    assert!(run(Kind::Unlocked, 0.75).is_empty());
}

/// A second beam in the same pool entry is a beam of its own, and the first one's break is kept.
#[test]
fn a_new_beam_in_the_entry_does_not_swallow_the_old_ones_break() {
    let mut bursts = Bursts::default();
    let mut old = beam(Kind::Locked);
    old.age = 0.6;
    bursts.meet_the_pool(&[Some(old)], DT);
    bursts.meet_the_pool(&[Some(beam(Kind::Locked))], DT);
    assert_eq!(bursts.followed.len(), 2);
    assert_eq!(bursts.followed[0].entry, None);
    assert_eq!(bursts.followed[1].entry, Some(0));
}
