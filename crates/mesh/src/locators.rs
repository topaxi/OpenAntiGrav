//! The locator nodes of a hull that its effects hang on: the engine flare and the
//! `Ship Collision Fx` spark anchors. Read from the model's own bytes, so a renderer of its
//! own anchors its effects where the desktop's does.

use oag_core::math::Vec3;
use oag_vex::vex;

/// One `Ship Collision Fx` locator, in its hull's own model space: where a
/// spark burst spawns, and which way its authored `+Y` points.
///
/// Both fields come off the same 4x4 payload
/// [`oag_vex::vex::class_world_transforms`] decodes - `position` is the
/// matrix's row 3, `up` its row 1 (see `oag_vex::vex::transform`'s own doc
/// comment for the row convention). Composing `up` with the hull's own live
/// matrix, the way `position` already is every tick, is what lets a burst's
/// spray direction follow a banking craft instead of assuming world up -
/// see `oag_fx::psys::System::advance`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SparkAnchor {
    /// The locator's own position, model space.
    pub position: Vec3,
    /// The locator's authored `+Y` axis, model space. `(0, 1, 0)` on every
    /// locator measured so far - see `docs/formats/pob.md`'s "the authored
    /// emitter-node frame" section - but read from the file rather than
    /// assumed, so a hull whose locator is not a pure translation is still
    /// played correctly rather than silently flattened to world up.
    pub up: Vec3,
}

/// The `Engine Flare` locator's position and Z axis in a hull's own model
/// space - the matrix's row 3 and row 2, the same rows
/// `EngineFlare_SubmitSpuLight` reads off the node's world matrix
/// (`+0x30`/`+0x20`; `oag_livery::engine_light`).
///
/// Takes the **first** node if a model somehow had several. Every team checked
/// has exactly one, so this is a total order on a set of size one rather than a
/// policy.
#[must_use]
pub fn engine_flare(ship_blob: &[u8]) -> Option<(Vec3, Vec3)> {
    // The id from the file's own version word, not the version-6 constant: on a
    // version-4 ship `0x3bf` is some other class entirely, so a hit would be a
    // flare mounted on whatever that is. `None` means no flare, which is what an
    // unrecovered id honestly gives.
    let class = vex::classes_of(ship_blob).ok()?.engine_flare?;
    let nodes = vex::nodes(ship_blob).ok()?;
    let m = vex::class_world_transforms(ship_blob, &nodes, class)
        .into_iter()
        .next()?;
    Some((Vec3::new(m[12], m[13], m[14]), Vec3::new(m[8], m[9], m[10])))
}

/// Every `Ship Collision Fx` locator in a hull's own model space - the same
/// 4x4-payload decode as [`engine_flare`], kept all rather than first: the
/// original picks the nearest to each contact. [`SparkAnchor::up`] is read
/// off the same matrix `engine_flare` discards the rotation of, rather than
/// assumed - see [`SparkAnchor`]'s own doc comment.
#[must_use]
pub fn collision_fx_locators(ship_blob: &[u8]) -> Vec<SparkAnchor> {
    // Version-keyed, on the same terms as [`engine_flare`].
    let Ok(Some(class)) = vex::classes_of(ship_blob).map(|classes| classes.ship_collision_fx)
    else {
        return Vec::new();
    };
    let Ok(nodes) = vex::nodes(ship_blob) else {
        return Vec::new();
    };
    vex::class_world_transforms(ship_blob, &nodes, class)
        .into_iter()
        .map(|m| SparkAnchor {
            position: Vec3::new(m[12], m[13], m[14]),
            up: Vec3::new(m[4], m[5], m[6]),
        })
        .collect()
}
