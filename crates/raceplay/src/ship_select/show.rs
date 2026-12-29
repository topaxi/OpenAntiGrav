//! What Pulse's `Team Selection` draws its craft and stills from: the screen's `screen.xml`
//! chain and its `<Mode3D>` camera.

use anyhow::{Context, Result};
use oag_core::math::{Mat4, Vec3, camera};
use oag_display::space::Space;
use oag_ui_screens::picker::slideshow::Slideshow;

/// The race box's own fixed `<Mode3D>` camera and the child `<Model>`'s own
/// pose, in place of the desktop's capture-read orbit - `None` when the
/// circuit's own `screen.xml` authors no usable one (no `<Mode3D>` at all, or
/// a degenerate `nearZ`/`farZ`), so a caller can fall back to the orbit.
///
/// **Measured off `psp-pulse-usa`'s own `Mode3D` widget class**
/// (`docs/ghidra/functions/psp-pulse-usa/race-box-screens.md`), not chosen:
///
/// - **The camera itself has no position or rotation of its own** - only
///   `OriginX`/`OriginY` (a viewport-centre shift, in the screen's own
///   pixels) and `nearZ`/`farZ`. It sits at the origin, always looking down
///   `-Z`; what moves is the `<Model>` child's own authored `x y z RotX
///   RotY`.
/// - **The projection is a standard symmetric perspective frustum**, vertical
///   FOV a fixed `1.0` radian (confirmed live: `FUN_088b8548`, the callback
///   `Gfx_FlushRenderManager` actually invokes when the queued draw replays -
///   the one that runs at polygon-submission time, after `FUN_088b7f24`'s
///   own earlier, superseded `~1.134` radian setup), aspect fixed to the
///   screen's own `480/272` regardless of the panel's shape.
/// - **`OriginX`/`OriginY` shift the projection's own centre**, not the
///   model - confirmed live via `FUN_08811220`'s default arguments
///   (`1808, 1912 == 2048 - 240, 2048 - 136`, the PSP's own screen half-
///   extents subtracted from the GE's `2048` viewport centre): a widget's
///   `OriginX`/`OriginY` are added to that pair before the same call, i.e. a
///   plain screen-pixel offset from centre. Applied here as a post-
///   projection NDC shift, the off-axis-frustum equivalent of the same GE
///   viewport-offset register.
///
/// **The PS2's own `OriginX`/`OriginY` are negated relative to the PSP's**,
/// not measured on `psp-pulse-eu`'s own PS2 sibling: this circuit's two
/// pressings' authored values (`-145, 13` PSP vs `193, -21` PS2, within
/// rounding of `-(-145, 13) * (640/480, 448/272)`) suggested it, and applying
/// the PSP's own sign to the PS2's raw values confirmed it live - the outline
/// lands bottom-left of the panel instead of inside it
/// before the flip
/// below. **What is not independently confirmed:** the `<Model>`'s own
/// rotation order and axis handedness - PSP code builds its transform in a
/// form consistent with row-vector composition, `v * RotY * RotX * T`, which
/// this reads into this renderer's column-vector convention as `T * RotX *
/// RotY` applied innermost-first the same way, a plausible transpose rather
/// than a breakpoint-confirmed one. A live PSP screenshot at this reading
/// looks right against a live PPSSPP capture of the same panel, which does not prove the
/// order - RotY here is `0.1` rad, small enough that a wrong order would be
/// hard to see on this circuit alone.
#[must_use]
pub fn mode3d_view_projection(model: &oag_ui::screen::Model, space: Space) -> Option<(Mat4, Mat4)> {
    mode3d_view_projection_fov(model, space, FOV_Y)
}

/// The vertical field of view, radians, of [`mode3d_view_projection`].
pub const FOV_Y: f32 = 1.0;

/// [`mode3d_view_projection`] under another vertical field of view, for a widget measured to
/// draw with one.
#[must_use]
pub fn mode3d_view_projection_fov(
    model: &oag_ui::screen::Model,
    space: Space,
    fov_y: f32,
) -> Option<(Mat4, Mat4)> {
    let [near, far] = model.depth;
    if !(near > 0.0 && far > near) {
        return None;
    }
    // The aspect is the grid's own, not the glass's: the PS2 draws 640x448 stretched to 16:9.
    let projection = camera::perspective(fov_y, space.size.0 / space.size.1, near, far);
    // The PS2 pressing's own OriginX/OriginY read negated relative to the
    // PSP's - see this function's own doc - confirmed live:
    // applying the PSP sign to the PS2's raw values landed the outline
    // bottom-left of the panel instead of inside it.
    let sign = if space.size == Space::PS2.size {
        -1.0
    } else {
        1.0
    };
    let ndc_shift = Vec3::new(
        sign * -2.0 * model.origin[0] / space.size.0,
        sign * 2.0 * model.origin[1] / space.size.1,
        0.0,
    );
    let view_projection = Mat4::from_translation(ndc_shift) * projection;

    let [x, y, z] = model.position;
    let [rot_x, rot_y] = model.rotation;
    let model_matrix = Mat4::from_translation(Vec3::new(x, y, z))
        * Mat4::from_rotation_x(rot_x)
        * Mat4::from_rotation_y(rot_y);

    Some((view_projection, model_matrix))
}

/// The `<Mode3D>` placement a picker draws a preview with: the screen's own, except that the
/// PS2's `Team Selection` draws its craft with **no `OriginX`/`OriginY` shift**.
///
/// The PS2's `Mode3D` draw callback (`FUN_001999c8`) adds `Origin * (scale, scale) + offset` to the
/// GS viewport offset only while the global at `0x0027f0f4` is set. `FUN_001993a8` writes it:
/// the circuit screen's controller (`FUN_001c11f8`, which loads the `%s\FE\%s.vex` circuit
/// model) sets it, and the generic screen setup clears it. A PCSX2 capture of `Ship Select`
/// reached from `Track Select` puts Assegai's hull where the authored `x -6 y 2 z -15` alone
/// places it (centroid 159 of 640 against the original's 148 to 164 over a sway cycle); the
/// authored `Origin 120, 20` would shift it a further 120 px, onto the stat panel with the
/// circuit's sign and off the left edge with the PSP's. The PSP applies the craft's `Origin`
/// (its frames match with it), so this is a PS2 fact. Which controller a screen name selects is
/// not traced, so the rule is per screen kind: confidence 70 for the craft, the circuit's
/// `Origin` stays applied (see [`mode3d_view_projection`]).
#[must_use]
pub fn placed_mode3d(
    model: &oag_ui::screen::Model,
    kind: oag_ui_screens::picker::Kind,
    space: Space,
) -> oag_ui::screen::Model {
    let origin = if kind == oag_ui_screens::picker::Kind::Ship && space.size == Space::PS2.size {
        [0.0, 0.0]
    } else {
        model.origin
    };
    oag_ui::screen::Model {
        origin,
        ..model.clone()
    }
}

/// The archive entry a circuit's selection screen draws as its model.
///
/// Pulse's is the outline ribbon, `<location>\FE\forward.vex` or
/// `reverse.vex`. A title with a [`oag_title::FrontEnd::circuit_models`]
/// table (HD) names each circuit's own scene, and a circuit with no row has
/// no model: `None`, and the screen draws nothing for it.
#[must_use]
pub fn track_entry(
    front_end: &oag_title::FrontEnd,
    location: &str,
    reversed: bool,
) -> Option<String> {
    if !front_end.draws_circuit_models() {
        let run = if reversed { "reverse" } else { "forward" };
        return Some(format!(r"{location}\FE\{run}.vex"));
    }
    front_end.circuit_model(location)
}

/// One still of a slideshow as read off the disc: its entry name and its
/// bytes, the pair `oag_hud::sprite::Sheet::extended` takes.
pub type Still = (String, Vec<u8>);

/// A circuit's slideshow - the stills behind `Track Creation`'s hexagonal
/// window - read off the disc, with every still it names as bytes.
///
/// `Data\Environments\<dir>\screen.xml` is what
/// `TrackDefinition_EnterScreenState` loads into the selected circuit's own
/// state machine; in Zone mode on a circuit that is `availableInZone` it
/// loads `screen_zone.xml` and enters `Zone` instead of `Info`. The PS2
/// authors both chains in the one `screen.xml`, which the fallback below
/// reads the same way: the Zone file first when Zone is asked for, then the
/// plain file, and within it the Zone chain if it has one. See
/// [`oag_ui_screens::picker::slideshow`].
///
/// **`location` is a craft's as readily as a circuit's**, and on Pure it has
/// to be: `Data\Ships\<team>\screen.xml` authors the three-still chain that
/// *is* that title's craft preview. Pulse's and HD's craft files author the
/// stat panel and no `<Image src=>` at all, so the same call returns an empty
/// still list there and their mesh preview stands alone - measured on all
/// three, not assumed.
///
/// **Pure names its Zone chain `screen_z.xml`** - the `%s\screen_z.xml`
/// template in its own executable - and starts it at `Info` like every other
/// chain, rather than at a `Zone` state. Its `screen_m.xml` and
/// `screen_tt.xml` (split screen, time trial) are **not** read: choosing
/// between them needs a race-mode parameter this function does not take, and
/// on the circuit checked all three name the same three stills.
///
/// `globals` are the front end's own `FEGlobals` table: a per-entity
/// `screen.xml` declares none and still names them for its stills' colour.
/// `strings` resolves the panel's own `idstring` labels - Pure's stat bars,
/// authored in this same file rather than in `Selection_Definition.xml`. See
/// [`oag_ui_screens::picker::slideshow::Slideshow::read`].
///
/// The stills are read through [`oag_assets::Archives::read_texture`], which is
/// what finds a PS2 disc's `.pct` under a `.mip` name. One that is missing is
/// reported and left out, and the card it would have been on is left empty
/// rather than substituted; a file that is missing altogether is an error
/// the caller logs.
///
/// # Errors
///
/// No `screen.xml` (or `screen_zone.xml`) for this circuit, or one with no
/// `Info`/`Zone` chain in it.
pub fn slideshow(
    archives: &mut oag_assets::Archives,
    location: &str,
    zone: bool,
    globals: &[(&str, &str)],
    strings: &oag_ui::language::StringTable,
    report: &mut Vec<String>,
) -> Result<(Slideshow, Vec<Still>)> {
    let show = chain(archives, location, zone, globals, strings)?;
    let blobs = read_stills(archives, show.sources(), report);
    Ok((show, blobs))
}

/// [`slideshow`] without its stills, for a caller that looks at the chain before it pays for
/// the pictures.
///
/// # Errors
///
/// No screen of the entry holds a chain to read.
pub fn chain(
    archives: &mut oag_assets::Archives,
    location: &str,
    zone: bool,
    globals: &[(&str, &str)],
    strings: &oag_ui::language::StringTable,
) -> Result<Slideshow> {
    let read = |archives: &mut oag_assets::Archives, file: &str, start: &str| {
        let entry = format!(r"{location}\{file}");
        let blob = archives.read_name(&entry).ok()?;
        let xml = if oag_tables::fexml::is_fexml(&blob) {
            oag_tables::fexml::expand(&blob).ok()?
        } else {
            String::from_utf8(blob).ok()?
        };
        Slideshow::read(&xml, location, start, globals, strings)
    };
    if zone {
        read(archives, "screen_zone.xml", "Zone")
            .or_else(|| read(archives, "screen_z.xml", "Info"))
            .or_else(|| read(archives, "screen.xml", "Zone"))
            .or_else(|| read(archives, "screen.xml", "Info"))
    } else {
        read(archives, "screen.xml", "Info")
    }
    .with_context(|| format!(r"{location}\screen.xml: no slideshow chain to read"))
}

/// Reads each of `sources` off the disc, in order. One that will not read is
/// reported and left out: its card draws nothing.
pub fn read_stills(
    archives: &mut oag_assets::Archives,
    sources: Vec<String>,
    report: &mut Vec<String>,
) -> Vec<Still> {
    let mut blobs = Vec::new();
    for src in sources {
        match archives.read_texture(&src) {
            Ok((_, blob)) => blobs.push((src, blob)),
            Err(error) => report.push(format!("{src}: {error} - that card draws nothing")),
        }
    }
    blobs
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_core::math::Vec4;

    fn assegai_on_the_ps2() -> oag_ui::screen::Model {
        oag_ui::screen::Model {
            src: r"Data\Ships\Assegai\ship_FE.vex".into(),
            position: [-6.0, 2.0, -15.0],
            rotation: [0.4, 0.7],
            origin: [120.0, 20.0],
            depth: [1.0, 100.0],
        }
    }

    /// Where the model's own origin lands, in the grid's pixels.
    fn landing(model: &oag_ui::screen::Model, space: Space) -> (f32, f32) {
        let (view_projection, placed) = mode3d_view_projection(model, space).expect("usable");
        let clip = view_projection * placed * Vec4::new(0.0, 0.0, 0.0, 1.0);
        (
            (clip.x / clip.w + 1.0) * 0.5 * space.size.0,
            (1.0 - clip.y / clip.w) * 0.5 * space.size.1,
        )
    }

    #[test]
    fn the_ps2s_ship_select_places_its_hull_from_the_authored_mode3d_without_the_origin() {
        use oag_ui_screens::picker::Kind;
        let authored = assegai_on_the_ps2();
        let placed = placed_mode3d(&authored, Kind::Ship, Space::PS2);
        assert_eq!(placed.origin, [0.0, 0.0]);
        assert_eq!(
            (placed.position, placed.rotation),
            (authored.position, authored.rotation),
            "the hull's own authored pose is played"
        );
        // The PCSX2 capture puts the hull's middle near x 159 of 640, left of the stat panel
        // (x 387): `x -6` at depth 15 under the 640x448 grid's aspect, and nothing else.
        let (x, y) = landing(&placed, Space::PS2);
        assert!(
            (140.0..180.0).contains(&x) && (150.0..210.0).contains(&y),
            "({x}, {y})"
        );
        // With the circuit's sign rule and the authored `Origin` the hull is 120 px further right.
        let (shifted, _) = landing(&authored, Space::PS2);
        assert!(shifted > x + 100.0, "{shifted} against {x}");
    }

    #[test]
    fn only_the_ps2_craft_drops_its_origin() {
        use oag_ui_screens::picker::Kind;
        let authored = assegai_on_the_ps2();
        assert_eq!(placed_mode3d(&authored, Kind::Ship, Space::PSP), authored);
        assert_eq!(placed_mode3d(&authored, Kind::Track, Space::PS2), authored);
    }
}
