//! The `WO_QUAKE` fire riding the wave's fronts, for the desktop's view and a port alike.

use oag_core::math::Vec3;
use oag_fx::psys;
use oag_title::Trigger;

use crate::handles::EffectHandles;

/// Keeps one front's fire on the road section `(left, right, track_up)`: the wave's two edges
/// and the track's up there. `false` where the title plays no such effect or the stage is full.
///
/// **Recovered position, scale and orientation.** `Quake_Update` builds its transform from two
/// edge points sampled across the track at the wave's own position: position is their midpoint,
/// scale is their separation divided by `50.0`
/// (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`, "What `Quake_Update` builds
/// from those two points"). The original keeps a per-progress edge-point record (`SplinePt`);
/// this engine recovers the two points from the spline's own sample at the ring point nearest the
/// wave.
///
/// **What the `/ 50` scales, read:** the instance's extent co-factor (`+0x2c`) and nothing else,
/// so `WO_QUAKE`'s line emitters spread their fire edge to edge while each fireball keeps its
/// authored size - see `oag_fx::psys::spawn`. **Pulse on the PSP, and HD's `WO_QUAKE`**
/// (`oag_title::Effects::extents`, matched to a film of the original, not read): every other
/// source still feeds it in as severity, by choice, until its own executable is read
/// (`oag_fx::psys::Effect::without_extents`). **The frame's `X` is measured**,
/// `normalize(B - A)`; its `Y` is the track's own up at the midpoint on Pulse, read (see the
/// `orient` call below), and world `+Y` on Pure, whose anchor also sits `10` units above the road
/// (`oag_title::QuakeLook`, `psp-pure-usa/quake.md`).
pub(crate) fn ride_front(
    stage: &mut psys::Stage,
    handles: &EffectHandles,
    playing: &mut Option<psys::Playing>,
    (left, right, track_up): (Vec3, Vec3, Vec3),
) -> bool {
    let Some(effect) = handles.get(Trigger::Quake).cloned() else {
        return false;
    };
    let midpoint = (left + right) * 0.5;
    let scale = (right - left).length() / 50.0;
    // The frame's `X` runs edge to edge: `Quake_Update`'s basis starts from `normalize(B - A)`
    // as its first row (`0x0891da08`).
    let across = right - left;
    // Where the extent law is on (Pulse on the PSP), severity stays `1.0` and the `/ 50` lands on
    // the instance's extent co-factor, not on size or speed - see `oag_fx::psys::spawn`.
    let stretches = effect.has_extents();
    let severity = if stretches { 1.0 } else { scale };
    let frame = handles.quake_look();
    let frame_up = match frame.up {
        oag_title::QuakeUp::Track => track_up,
        oag_title::QuakeUp::World => Vec3::Y,
    };
    // The anchor above the road: `lift` along `frame_up` made perpendicular to the wave's across,
    // unnormalised as the original's `(across x up) x across` is.
    let anchor = match across.try_normalize() {
        Some(a) if frame.lift != 0.0 => midpoint + (frame_up - a * a.dot(frame_up)) * frame.lift,
        _ => midpoint,
    };
    match *playing {
        None => *playing = stage.attach(&effect, anchor, severity),
        Some(live) => {
            stage.follow(live, anchor);
            stage.rescale(live, severity);
        }
    }
    // `Quake_Update` (`0x0891d268`) takes row 1 from the track record `AiTrack_LocatePosition`
    // fills at the midpoint: `-(+0x20)`, the interpolated `down` axis negated (`vneg.q` at
    // `0x0891daac`). Row 2 is `across x Y`, row 0 `Y x row 2` - the frame `frame_x` builds.
    // Wherever the extent law is on (Pulse's PSP, and each title that lists `WO_QUAKE` in
    // `Effects::extents`): `frame_up` is the title's own.
    if let (true, Some(live)) = (stretches, *playing) {
        stage.stretch(live, scale, across);
        stage.orient(live, frame_up);
    }
    playing.is_some()
}

/// Hands back the fire of a front that ended: `Quake_Update` releases the handle
/// (`Psys_ReleaseHandle`) and the particles fade. A wave that only lost its road for a tick keeps
/// what it had, so this is for a front with no wave, or the second one.
pub(crate) fn release_front(stage: &mut psys::Stage, playing: &mut Option<psys::Playing>) {
    if let Some(live) = playing.take() {
        stage.release(live);
    }
}
