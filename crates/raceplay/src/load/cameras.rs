//! The three in-race camera rigs, read from the team's own `stats.xml`.
//!
//! Split out of [`super`] under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. It is a fair
//! seam: everything here reads one document and produces the three rigs plus
//! the lines describing them, and nothing else in the loader touches it.

use super::*;
use oag_mesh::camera::backward::BackwardParams;
use oag_mesh::camera::internal::InternalParams;

/// The far chase rig, the close one, and the cockpit, with their report lines.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
pub(super) fn resolve(
    title: &oag_title::Title,
    platform: oag_title::Platform,
    stats: &oag_tables::handling::Stats,
    stats_name: &str,
    options: &Options,
    handling: &oag_physics::params::Handling,
    team: &str,
    zone_file_read: bool,
    report: &mut Vec<String>,
) -> (ChaseParams, ChaseParams, InternalParams, BackwardParams) {
    let far = stats.external_camera_far;
    // The title's view matrix: a shear where the original's camera node is one. The lock-on's
    // rig in the simulation load never draws, so it sets its own flag.
    let sheared = title
        .race
        .craft_laws
        .is_some_and(|laws| laws.chase_view_sheared.value);
    let shear = |params: ChaseParams| ChaseParams {
        view_sheared: sheared,
        ..params
    };
    let chase = shear(crate::camera::chase_params_for(far, title, options.mode));
    // The other two views the player can cycle to, read from the same document
    // and through the same conversion - so the sign convention is reconciled in
    // exactly one place for both external blocks, which is what
    // `chase_pos_length` exists for.
    let chase_close = shear(crate::camera::chase_params_for(
        stats.external_camera_close,
        title,
        options.mode,
    ));
    let internal = InternalParams {
        fov: stats.internal_camera.fov,
        headtilt: title
            .race
            .craft_laws
            .and_then(|laws| laws.cockpit_lean_tilt)
            .map(|tilt| tilt.value)
            .or(stats.internal_camera.headtilt),
        height: stats.internal_camera.height,
        length: stats.internal_camera.length,
        pitch: stats.internal_camera.pitch,
        up_through_transpose: title.looks.cockpit_up_through_transpose.applies(platform),
        aim_bob: title.looks.cockpit_aim_bob.applies(platform),
    };
    let backward = backward_params(title, &stats.backward_camera);
    report.push(format!(
        "{stats_name}: team {:?}, {:?} class, mass {}, ride_height {}",
        stats.team, options.class, handling.physical.mass, handling.antigrav.ride_height
    ));
    if !zone_file_read {
        report.extend(assets::zone_handling_note(options.mode, team));
    }
    // The eye offsets are reported **after** `craft_scale`, because that is
    // where the eye actually ends up, and the two differ now that the scale is a
    // rig parameter rather than a factor folded into the four offsets. Reporting
    // the authored numbers under the word "eye" would be a report that lies -
    // "eye 4 up" for a rig whose eye is 3 up.
    let eye_offsets = |chase: &ChaseParams| {
        (
            chase.pos_height * chase.craft_scale,
            chase.pos_length * chase.craft_scale,
        )
    };
    let (far_up, far_back) = eye_offsets(&chase);
    let (close_up, close_back) = eye_offsets(&chase_close);
    report.push(format!(
        "<ExternalCameraFar>: fov {} as vertical degrees (confirmed against the \
         original's own frame), pos_length {} on disc -> eye {far_up} up and \
         {far_back} back (authored offsets times the craft's {} scale)",
        chase.fov, far.pos_length, chase.craft_scale
    ));
    report.push(format!(
        "<ExternalCameraClose>: fov {}, eye {close_up} up and {close_back} back; \
         <InternalCamera>: fov {}, eye {} up and {} forward, pitch {} over {} units",
        chase_close.fov,
        internal.fov,
        internal.height,
        internal.length,
        internal.pitch,
        oag_mesh::camera::internal::AIM_DISTANCE,
    ));

    report.push(format!(
        "<BackwardCamera> (look back): fov {}, eye {} back and {} up, pitch {} over {} units; \
         the authored height {} is not read",
        backward.fov,
        backward.length,
        backward.rise,
        backward.pitch,
        oag_mesh::camera::internal::AIM_DISTANCE,
        stats.backward_camera.height,
    ));

    (chase, chase_close, internal, backward)
}

/// The team's `<BackwardCamera>` with the title's own rise and field. `height` is
/// parsed and not read: the rig rises by the title's literal instead.
pub(crate) fn backward_params(
    title: &oag_title::Title,
    camera: &oag_tables::handling::Camera,
) -> BackwardParams {
    let rig = title.race.look_back_rig;
    BackwardParams {
        fov: camera.fov,
        length: camera.length,
        pitch: camera.pitch,
        rise: rig.rise.value,
        speed_widen: rig.speed_widen.value,
        hides_hull_fx: rig.hides_hull_fx.value,
        hides_absorb: rig.hides_absorb.value,
    }
}
