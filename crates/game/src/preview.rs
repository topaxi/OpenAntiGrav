//! A 3D model drawn inside a rectangle of a UI screen.
//!
//! What the race box's two selection screens need: `Team Selection` shows
//! the chosen craft's own front-end hull (`Data\Ships\<team>\ship_FE.vex`)
//! turning on a turntable, and `Track Creation` shows the circuit's outline
//! ribbon (`Data\Environments\<dir>\FE\<run>.vex`) on its info panel - both
//! the disc's own purpose-built preview meshes, both placed by code on the
//! original rather than by any widget, see `docs/formats/race-setup.md`.
//!
//! One model, one small pass with its own depth buffer, composited over
//! whatever the UI has already drawn - the same shape
//! [`oag_hud::Countdown`] takes for the start-line glyph, and the same
//! pipeline every mesh in this project draws through. The difference is the
//! camera: the countdown's is orthographic over the HUD grid, `Team
//! Selection`'s ship still frames the model from its own bounding sphere the
//! way the asset viewer does (`oag_mesh_render::mesh_render::write_uniforms`) and
//! confines the pass to a rectangle given in the screen's own grid, and
//! `Track Creation`'s outline ribbon uses the disc's own fixed `<Mode3D>`
//! camera instead - see [`mode3d_view_projection`].

use anyhow::{Context, Result};
use oag_core::math::{Mat4, Vec3, camera};
use oag_display::space::Space;
use oag_mesh::mesh::Model;
use oag_mesh::orbit::Orbit;
use oag_mesh_render::mesh_render::{
    Anisotropy, BuildOptions, Built, DEPTH_FORMAT, Light, NodeAnims, Scene, ShadowReceiver,
    TexAnims, UNIFORMS_SIZE, build, draw_cutout_then_transparent, write_uniforms,
    write_uniforms_raw,
};
use oag_ui_screens::picker::slideshow::Slideshow;

use crate::render::letterbox_in;

pub mod craft_frame;
pub mod hull_shine;
pub mod hull_swap;
pub mod psp2_scene;
pub mod ship_model;
pub mod stepped_hull;
pub mod track_model;
pub mod variant;

/// The craft's framing on a title whose `Team Selection` draws the race hull
/// ([`oag_title::FrontEnd::ship_preview_hull`]) **when the screen authors no
/// `ShipModel`**: fixed, not a turntable. The angles are **chosen, not
/// measured**. HD's screen authors one and is framed by [`ship_model`] instead.
#[must_use]
pub fn hull_orbit() -> Orbit {
    Orbit {
        yaw: 5.9,
        pitch: 0.5,
        zoom: 0.6,
        ..Orbit::default()
    }
}

/// Whether `title`'s `kind` selection screen draws the race hull as its craft
/// ([`oag_title::FrontEnd::ship_preview_hull`]) rather than a `ship_FE.vex`.
#[must_use]
pub fn draws_hull(title: &oag_title::Title, kind: oag_ui_screens::picker::Kind) -> bool {
    kind == oag_ui_screens::picker::Kind::Ship
        && title
            .front_end
            .is_some_and(|f| !f.preview_meshes && f.ship_preview_hull.is_some())
}

/// Whether `title`'s `kind` screen draws a model per circuit - the one test
/// the live picker and the capture both ask, see
/// [`oag_title::FrontEnd::circuit_models`].
#[must_use]
pub fn draws_circuit_model(
    front_end: Option<&oag_title::FrontEnd>,
    kind: oag_ui_screens::picker::Kind,
) -> bool {
    kind == oag_ui_screens::picker::Kind::Track
        && front_end.is_some_and(oag_title::FrontEnd::draws_circuit_models)
}

/// Whether `title`'s `kind` screen draws a mesh at all: the title's own
/// preview meshes, the race hull ([`draws_hull`]), or a per-circuit model
/// table ([`draws_circuit_model`]).
#[must_use]
pub fn draws_mesh(title: &oag_title::Title, kind: oag_ui_screens::picker::Kind) -> bool {
    title
        .front_end
        .is_some_and(|front_end| front_end.preview_meshes)
        || draws_hull(title, kind)
        || draws_circuit_model(title.front_end, kind)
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

/// The craft entry a `--menu-page ship-select` capture previews for a team at
/// `location`.
#[must_use]
pub fn ship_entry(title: &oag_title::Title, location: &str, mode: oag_race::Mode) -> String {
    let own = own_hull_file(title, mode);
    let file = title.front_end.and_then(|f| f.ship_preview_hull);
    format!(
        r"{location}\{}",
        own.as_deref().or(file).unwrap_or("ship_FE.vex")
    )
}

/// The hull a race flies, as a front-end twin of it needs it: where its flaps are seated from,
/// and the race's own hull geometry drawn on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaceHull {
    /// The race hull's entry ([`seat_flaps`]).
    pub entry: String,
    /// The hull files of this project's own the race draws on it
    /// ([`oag_title::DetonatorCraft::own_hull`]); empty for none.
    pub own_hull: &'static [&'static str],
}

/// The hull the race flies for `team` in `mode`, on a title whose Ship Select draws a front-end
/// twin of it (`ship_FE.vex`, [`draws_hull`] false): the file the twin's airbrake flaps are seated
/// from ([`seat_flaps`]), named by the race's own entry rule
/// ([`oag_title::race::ShipPaths::hull_entry_name`]), and the own hull the race draws on it.
#[must_use]
pub fn race_hull_entry(
    title: &oag_title::Title,
    team: &str,
    mode: oag_race::Mode,
) -> Option<RaceHull> {
    (!draws_hull(title, oag_ui_screens::picker::Kind::Ship)).then(|| {
        let ships = title.race.ships_for(team);
        RaceHull {
            entry: ships.hull_entry_name(team, oag_livery::entry::own_craft(ships, mode), None),
            own_hull: oag_livery::own_hull::files(ships, mode),
        }
    })
}

/// Draws the race's own hull ([`RaceHull::own_hull`]) on the front-end twin `model` read from
/// `entry`, with the flaps on its own hinges: `true` where it did, so the caller does not seat
/// them again. Each file that does not fit is a `warn`, as in a race.
pub fn own_hull_on(
    archives: &mut oag_assets::Archives,
    entry: &str,
    own_hull: &[&str],
    model: &mut Model,
) -> bool {
    if own_hull.is_empty() {
        return false;
    }
    let Ok(blob) = archives.read_name(entry) else {
        return false;
    };
    match oag_livery::own_hull::first_fitting(archives, own_hull, &blob) {
        Ok(Some(hull)) => {
            let mut report = Vec::new();
            let done = oag_livery::own_hull::apply(&hull, model, &blob, &mut report);
            for line in report {
                log::debug!("preview {line}");
            }
            done
        }
        Ok(None) => false,
        Err(outcomes) => {
            log::warn!(
                "preview {entry}: no own Detonator hull fits this model ({outcomes}) - the disc's hull draws"
            );
            false
        }
    }
}

/// Seats a front-end hull's airbrake flaps where `race_entry`'s model has them at rest.
///
/// A Pulse `ship_FE.vex` authors each flap with no locator above it, so its flap vertices are in
/// hinge space and, unplaced, draw at the model origin, mid-hull. The race hull carries the
/// locators, and the two agree vertex for vertex once the race hinge is applied. This reads the
/// race model's hinges and gives them to [`Model::seat_flaps_on`]; nothing about the placement is
/// this crate's own. A race hull that will not read leaves the flaps unseated and says so.
pub fn seat_flaps(archives: &mut oag_assets::Archives, race_entry: &str, model: &mut Model) {
    let race = archives
        .read_name(race_entry)
        .map_err(|error| format!("{error:#}"))
        .and_then(|blob| {
            oag_mesh::mesh::build(race_entry, &blob).map_err(|error| format!("{error:#}"))
        });
    match race {
        Ok(race) => {
            let seated = model.seat_flaps_on(&race);
            log::debug!(
                "preview {}: {seated} flap(s) seated on {race_entry}",
                model.label
            );
        }
        Err(error) => log::warn!(
            "preview {}: its airbrake flaps stay at the model origin, {race_entry} did not load: {error}",
            model.label
        ),
    }
}

/// The front-end craft file previewed for a mode that flies its own craft, `<hull>_FE.vex`, or
/// `None` for a mode that flies the team's hull and for a craft that is not a file in the team's
/// own directory ([`oag_title::ZoneCraft`]). Which modes those are is the race's own rule,
/// [`oag_livery::entry::own_craft`], so the screen cannot offer a hull the race does not fly.
///
/// Pulse's Zone hull is `Zone.vex` beside the team's `Ship.vex` and its front-end twin
/// `Zone_FE.vex` is on the disc for every team; the name follows the lobby's own
/// `%s\%s_FE.vex` template (`ship-skin.md`), which is read, not measured on Team Selection.
/// Its Detonator flies the same hull (`docs/gameplay/detonator-pulse.md`).
#[must_use]
pub fn own_hull_file(title: &oag_title::Title, mode: oag_race::Mode) -> Option<String> {
    oag_livery::entry::own_craft(title.race.ships(), mode)
        .and_then(oag_title::ZoneCraft::hull)
        .map(|hull| format!("{hull}_FE.vex"))
}

/// The entry Ship Select previews for `team` on a title that keeps `mode`'s own craft outside the
/// team's directory ([`oag_title::ZoneCraft::OwnShip`], `OwnShipAt`) and previews the race hull
/// itself ([`draws_hull`]): the hull the race flies, `None` for any other mode, title and craft.
///
/// Without it HD's and Omega's screen drew the team's own race hull in Zone and Detonator, a
/// craft the race does not fly. The hull is shared geometry, so every team previews the same
/// model, painted in the team's livery by [`variant::own_craft_folders`], the decision the race's
/// hull build takes.
#[must_use]
pub fn own_craft_entry(
    title: &oag_title::Title,
    team: &str,
    mode: oag_race::Mode,
) -> Option<String> {
    let ships = title.race.ships_for(team);
    let craft = oag_livery::entry::own_craft(ships, mode)?;
    let outside_the_team = matches!(
        craft,
        oag_title::ZoneCraft::OwnShip(_) | oag_title::ZoneCraft::OwnShipAt { .. }
    );
    (outside_the_team && draws_hull(title, oag_ui_screens::picker::Kind::Ship))
        .then(|| ships.hull_entry_name(team, Some(craft), None))
}

/// The orbit a capture frames a preview with: the fixed hull pose, or the
/// turntable at its first tick.
#[must_use]
pub fn capture_orbit(hull_only: bool, kind: oag_ui_screens::picker::Kind) -> Orbit {
    if hull_only {
        hull_orbit()
    } else {
        orbit_for(kind, 0.0)
    }
}

/// Frames a race hull from the bulk of its vertices instead of all of them.
///
/// HD's `ship.vex` carries one chunk with a stray vertex hundreds of units
/// from the craft (a bound of 257 against a hull some 13 units long, checked
/// on `Assegai`), and the bounding sphere the viewer frames from
/// then draws the craft as a speck. The 1st-to-99th percentile box of the
/// vertex positions is the hull's own extent; the stray triangle is left in
/// the mesh and simply sits outside the frame.
pub fn frame_hull(model: &mut Model) {
    let mut lo = [0.0f32; 3];
    let mut hi = [0.0f32; 3];
    for axis in 0..3 {
        let mut values: Vec<f32> = model.vertices.iter().map(|v| v.position[axis]).collect();
        if values.is_empty() {
            return;
        }
        values.sort_by(f32::total_cmp);
        lo[axis] = values[values.len() / 100];
        hi[axis] = values[values.len() * 99 / 100];
    }
    model.centre = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
    model.radius = (0..3)
        .map(|i| (hi[i] - lo[i]) * 0.5)
        .fold(0.0f32, f32::max)
        .max(0.001);
}

/// How a preview is framed at `seconds` into the screen when its own `screen.xml` authors no
/// `<Mode3D>` to place it (Pulse's craft on both pressings and its circuits author one, so
/// they never reach this).
///
/// **This build's own number, read off the capture rather than recovered from the
/// executable**: the craft turns once every twelve seconds seen slightly from above. That
/// turntable is a stand-in; the disc's craft pose is static and the hull sways on its own
/// `Anim Transform` - see `docs/ui/selection-screens.md`. See [`placed_mode3d`] and
/// [`mode3d_view_projection`] for the disc's own camera.
#[must_use]
pub fn orbit_for(kind: oag_ui_screens::picker::Kind, seconds: f32) -> Orbit {
    match kind {
        oag_ui_screens::picker::Kind::Ship => Orbit {
            yaw: -0.7 + seconds * std::f32::consts::TAU / 12.0,
            pitch: 0.35,
            zoom: 0.8,
            ..Orbit::default()
        },
        oag_ui_screens::picker::Kind::Track => Orbit {
            yaw: 0.3,
            pitch: 1.05,
            zoom: 0.4,
            ..Orbit::default()
        },
    }
}

/// The race box's own fixed `<Mode3D>` camera and the child `<Model>`'s own
/// pose, in place of [`orbit_for`]'s capture-read orbit - `None` when the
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
    let [near, far] = model.depth;
    if !(near > 0.0 && far > near) {
        return None;
    }
    let fov_y = 1.0; // radians, fixed - see this function's own doc.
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
/// The stills are read through [`oag_pulse::read_image`], which is what
/// finds a PS2 disc's `.pct` under a `.mip` name. One that is missing is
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
    let show = if zone {
        read(archives, "screen_zone.xml", "Zone")
            .or_else(|| read(archives, "screen_z.xml", "Info"))
            .or_else(|| read(archives, "screen.xml", "Zone"))
            .or_else(|| read(archives, "screen.xml", "Info"))
    } else {
        read(archives, "screen.xml", "Info")
    }
    .with_context(|| format!(r"{location}\screen.xml: no slideshow chain to read"))?;
    let blobs = read_stills(archives, show.sources(), report);
    Ok((show, blobs))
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
        match oag_pulse::read_image(archives, &src) {
            Ok(blob) => blobs.push((src, blob)),
            Err(error) => report.push(format!("{src}: {error} - that card draws nothing")),
        }
    }
    blobs
}

/// Seconds the hexagonal window's own stills take to fade in on a fresh
/// selection: the same linear ramp every later step of the slideshow takes,
/// [`oag_ui_screens::picker::slideshow::STEP_FADE_SECONDS`] (0.70 s, measured on Pulse
/// PSP's Track Select; Pure and the PS2 pressing inherit it unmeasured). The circuit's
/// own `screen.xml` authors no `transition` for them.
pub const CARD_FADE_SECONDS: f32 = oag_ui_screens::picker::slideshow::STEP_FADE_SECONDS;

/// `draw` with every colour it carries multiplied by `alpha` - [`CARD_FADE_SECONDS`]'s
/// own arrival fade, applied after [`Slideshow::draws`] since that method
/// reads no fade of its own. Shared by the live picker stage and the
/// `--menu-page` still capture so the two cannot draw the cards differently.
#[must_use]
pub fn fade_draw(draw: oag_ui::frontend::Draw, alpha: f32) -> oag_ui::frontend::Draw {
    use oag_ui::frontend::Draw;
    if alpha >= 1.0 {
        return draw;
    }
    let scale = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * alpha];
    match draw {
        Draw::Sprite { rect, uv, color } => Draw::Sprite {
            rect,
            uv,
            color: scale(color),
        },
        Draw::Fill { rect, color } => Draw::Fill {
            rect,
            color: scale(color),
        },
        Draw::Text {
            x,
            y,
            scale: text_scale,
            color,
            border,
            align,
            text,
            wrap_width,
        } => Draw::Text {
            x,
            y,
            scale: text_scale,
            color: scale(color),
            border,
            align,
            text,
            wrap_width,
        },
        other => other,
    }
}

/// Reads and decodes a preview mesh off the disc - the outline ribbon or
/// the front-end hull - with a PS2 disc's sibling texture set resolved the
/// way a race resolves its own hull's and circuit's
/// ([`oag_livery::entry::ps2_texture_set`]): only when the model's own texture
/// slots exist and are all empty, which is that disc's signature and never
/// a PSP model's. Without it both PS2 previews draw flat white. One
/// function so the live screen and the headless capture cannot disagree.
///
/// # Errors
///
/// The entry is missing, or will not decode as a mesh.
pub fn model(archives: &mut oag_assets::Archives, entry: &str) -> Result<Model> {
    model_in(archives, entry, None)
}

/// [`model`] painted from another livery folder ([`psp2_scene::model_in`]).
///
/// # Errors
///
/// As [`model`].
pub fn model_in(
    archives: &mut oag_assets::Archives,
    entry: &str,
    livery: Option<oag_livery::LiveryFolder<'_>>,
) -> Result<Model> {
    model_named_in(archives, entry, livery).map(|(model, _)| model)
}

/// [`model`], and the `.gtf` path of each texture slot in order - what a caller
/// that has to treat one texture's draws differently needs to find them. Empty
/// for a PSP or PS2 model, whose textures are embedded and carry no path.
///
/// # Errors
///
/// As [`model`].
pub fn model_named(
    archives: &mut oag_assets::Archives,
    entry: &str,
) -> Result<(Model, Vec<String>)> {
    model_named_in(archives, entry, None)
}

fn model_named_in(
    archives: &mut oag_assets::Archives,
    entry: &str,
    livery: Option<oag_livery::LiveryFolder<'_>>,
) -> Result<(Model, Vec<String>)> {
    let blob = archives
        .read_name(entry)
        .with_context(|| format!("reading the preview mesh {entry}"))?;
    // A PS3 `.vex` keeps its geometry in the `.rcsmodel` beside it, and its
    // materials and textures in other entries of the same archive set - which
    // is why this takes `Archives` rather than a blob. `build` below is the
    // PSP/PS2 path and cannot draw one.
    if oag_vex::vex::geometry_is_external(&blob) {
        return ps3_model(archives, entry, &blob, livery);
    }
    let named = |model| (model, Vec::new());
    let model = oag_mesh::mesh::build(entry, &blob)
        .with_context(|| format!("decoding the preview mesh {entry}"))?;
    if !model.textures.is_empty()
        && model.textures.iter().all(Option::is_none)
        && let Some(external) = oag_livery::entry::ps2_texture_set(archives, entry)
    {
        return oag_mesh::mesh::build_with_textures(entry, &blob, Some(&external))
            .map(|mut model| {
                model.keep_nearest();
                named(model)
            })
            .with_context(|| format!("decoding the preview mesh {entry} with its texture set"));
    }
    Ok(named(model))
}

/// [`model`]'s PS3 branch ([`oag_livery::entry::ps3_scene_model`]).
fn ps3_model(
    archives: &mut oag_assets::Archives,
    entry: &str,
    blob: &[u8],
    livery: Option<oag_livery::LiveryFolder<'_>>,
) -> Result<(Model, Vec<String>)> {
    let mut report = Vec::new();
    let built = oag_livery::entry::ps3_scene_model(archives, entry, blob, livery, &mut report)
        .with_context(|| format!("decoding the preview mesh {entry}"));
    for line in report {
        log::debug!("preview {line}");
    }
    built
}

/// Where a front-end model's exposure comes from, which decides what [`model_light`] folds in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tone {
    /// Drawn over the page: the tone stage's exposure is folded into the light, at the front
    /// end's adapted luma, or at the one stated (`--fury-adapted-luma`: a capture of a page whose
    /// backdrop is hidden, which the original adapts to differently;
    /// `docs/ghidra/functions/ps3-hdfury-eu/menu-backdrop.md`, "Hidden for a compare shot").
    Page(Option<f32>),
    /// Drawn into the scene the Fury backdrop's bloom chain reads
    /// ([`crate::render::SceneLayer`]), as the original draws its craft: the chain's own
    /// adapted exposure is the model's, so none is folded in
    /// (`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`, "The craft is in the
    /// scene the ladder reads").
    Scene,
}

/// The light a front-end screen's models are drawn in, or `None` where the title lights them
/// with the viewer's rig or the file does not read (the report says which).
///
/// The rig is the title's front-end `.envsettings` ([`oag_title::ModelLighting`]), through the
/// reader a circuit's file takes, at the title's lit-output scale, times, on [`Tone::Page`], the
/// front end's tone stage where the title has one: `oag_post::hd_bloom::exposure` at the front
/// end's adapted luma (the Fury style's is read; the HD style's page is white and is taken at the
/// clamp). The file's fog is not applied: with it the hull's box against the original's frame
/// goes from 4.62 to 6.48 (`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`,
/// "The frame check").
pub fn model_light(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    fury: bool,
    tone: Tone,
    report: &mut Vec<String>,
) -> Option<Light> {
    let lighting = title.front_end?.model_lighting?;
    let file = if fury {
        lighting.fury_file
    } else {
        lighting.hd_file
    };
    let Some(light) =
        oag_raceplay::authored_light(archives, file, lighting.ps4, lighting.ps4, report)
    else {
        report.push(format!(
            "{file}: not read; the front end's models draw with the stand-in rig"
        ));
        return None;
    };
    let halved = if title.looks.lit_output_halved.applies_everywhere() {
        0.5
    } else {
        1.0
    };
    let exposure = match (lighting.tone, tone) {
        (Some(_), Tone::Scene) | (None, _) => 1.0,
        (Some(stage), Tone::Page(adapted)) => {
            let adapted = if fury {
                adapted.unwrap_or(stage.adapted_fury)
            } else {
                stage.clamp / stage.boost
            };
            oag_post::hd_bloom::exposure(adapted, stage.boost, stage.clamp, stage.maximum)
        }
    };
    report.push(format!(
        "{file}: front-end models lit by it, output scale {halved} x exposure {exposure:.3} ({tone:?})"
    ));
    Some(light.with_output_scale(halved * exposure))
}

/// The source named by `source`, opened with `dlc`'s packs and the default cache, for a
/// screen that reads its own meshes (a capture's previews, the Select Team hull).
///
/// # Errors
///
/// The source will not open.
pub fn open_archives(source: &str, dlc: &[std::path::PathBuf]) -> Result<oag_assets::Archives> {
    let scan =
        oag_source::dlc::packs_from_defaults(dlc, &oag_source::cache::default_dlc_cache_dir());
    for problem in scan.problems {
        log::warn!("{problem}");
    }
    Ok(oag_source::title::open_source(source, scan.pulse, scan.pure)?.archives)
}

/// Paints the skin file `entry` onto a preview `model` built from
/// `model_name`, the same swap a race makes - the PSP's four-block upload or
/// the PS2's whole-atlas sibling, whichever the hull's own slots call for.
/// Returns the report lines; a skin that will not apply leaves the hull's
/// own paint and says so in them. See `oag_livery::ship_skin`.
pub fn paint(
    archives: &mut oag_assets::Archives,
    entry: &str,
    model_name: &str,
    model: &mut Model,
) -> Vec<String> {
    let mut report = Vec::new();
    oag_livery::ship_skin::apply(archives, entry, model_name, model, &mut report);
    report
}

/// One preview model and the GPU state that draws it.
pub struct Preview {
    model: Model,
    built: Built,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// This pass's own depth attachment, sized to the last target drawn into.
    depth: Option<(wgpu::TextureView, u32, u32)>,
    /// The circuit model's material, which colours its vertices afresh for
    /// every [`Self::draw_matrices`] - see [`track_model::Ramp`].
    ramp: Option<track_model::Ramp>,
    /// The model's own vertex colours (RGB) and the multiplier now written
    /// over them - see [`Self::set_tint`].
    base_colours: Vec<[f32; 3]>,
    tint: CardTint,
    /// The hull's extra pass, on a craft that authors one ([`Self::with_hull_shine`]).
    shine: Option<hull_shine::HullShine>,
    /// Whether the pass was posed for the draw in hand: only a draw that places the craft with
    /// a model matrix has the rotation its coordinates need.
    shine_posed: bool,
    /// The craft's batches in the original's order and depth steps, where the title draws it so
    /// ([`stepped_hull`]); needs [`Self::shine`].
    stepped: Option<stepped_hull::Order>,
}

impl std::fmt::Debug for Preview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Preview")
            .field("label", &self.model.label)
            .field("triangles", &(self.model.indices.len() / 3))
            .finish()
    }
}

/// A colour multiplier for a [`Preview`]: one for the picture, one for its
/// reflection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardTint {
    /// The picture's.
    pub front: [f32; 3],
    /// The reflection's.
    pub mirror: [f32; 3],
}

impl CardTint {
    /// The model's own colours.
    pub const NONE: Self = Self {
        front: [1.0; 3],
        mirror: [1.0; 3],
    };
}

/// Where a grid-space rectangle lands on the target, in pixels: the same
/// letterboxing `ui.wesl`'s `to_clip` applies to every UI quad, inverted, so
/// the preview sits exactly where the surrounding widgets say it does at any
/// window shape.
#[must_use]
pub fn pixel_rect(
    space: Space,
    viewport: (f32, f32, f32, f32),
    rect: [f32; 4],
) -> (f32, f32, f32, f32) {
    let [scale_x, scale_y] =
        letterbox_in((viewport.2 as u32, viewport.3 as u32), space.display_aspect);
    let to_pixels = |x: f32, y: f32| {
        let clip_x = (2.0 * (x / space.size.0) - 1.0) * scale_x;
        let clip_y = (1.0 - 2.0 * (y / space.size.1)) * scale_y;
        (
            viewport.0 + (clip_x * 0.5 + 0.5) * viewport.2,
            viewport.1 + (0.5 - clip_y * 0.5) * viewport.3,
        )
    };
    let (left, top) = to_pixels(rect[0], rect[1]);
    let (right, bottom) = to_pixels(rect[0] + rect[2], rect[1] + rect[3]);
    (left, top, (right - left).max(1.0), (bottom - top).max(1.0))
}

/// Where and how [`Preview::draw_posed_in_rect`] draws: the target's viewport and size, the
/// layout space, the rectangle in it, the camera and pose, and the animation clock.
#[derive(Debug, Clone, Copy)]
pub struct PosedInRect {
    pub viewport: (f32, f32, f32, f32),
    pub target_size: (u32, u32),
    pub space: Space,
    pub rect: [f32; 4],
    pub view_projection: Mat4,
    pub model_matrix: Mat4,
    pub seconds: f32,
}

impl Preview {
    /// Builds the pipelines for an already-loaded model.
    ///
    /// # Errors
    ///
    /// Propagates pipeline creation.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        anisotropy: Anisotropy,
        model: Model,
    ) -> Result<Self> {
        let built = build(
            device,
            queue,
            &model,
            BuildOptions {
                anisotropy,
                zone: &oag_mesh_render::mesh_render::zone::StageArt::NONE,
                shadow_maps: oag_mesh_render::mesh_render::ShadowMaps::NONE,
                receives_shadow: ShadowReceiver::Never,
                // No bloom behind a menu and one target, so no glow mask and no velocity; no Zone stage, shadow map or receiver.
                ..BuildOptions::new(format)
            },
        )?;
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("preview uniforms"),
            size: UNIFORMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("preview uniforms"),
            layout: &built.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        let base_colours = model
            .vertices
            .iter()
            .map(|vertex| [vertex.colour[0], vertex.colour[1], vertex.colour[2]])
            .collect();
        Ok(Self {
            model,
            built,
            uniform_buffer,
            bind_group,
            depth: None,
            ramp: None,
            base_colours,
            tint: CardTint::NONE,
            shine: None,
            shine_posed: false,
            stepped: None,
        })
    }

    /// Gives a craft its extra pass, where its model authors one: the glass and the gloss the
    /// original's `Team Selection` draws over it ([`hull_shine`]). Built for the format this
    /// preview was. With `steps`, the craft is drawn in the original's order into those depth
    /// steps ([`stepped_hull`]).
    ///
    /// # Errors
    ///
    /// Propagates pipeline creation.
    pub fn with_hull_shine(
        mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        anisotropy: Anisotropy,
        steps: Option<oag_mesh_render::mesh_render::stepped::Steps>,
    ) -> Result<Self> {
        self.shine = hull_shine::HullShine::build(
            device,
            queue,
            format,
            anisotropy,
            &self.model,
            &self.uniform_buffer,
        )?;
        self.stepped = match (&self.shine, steps) {
            (Some(shine), Some(steps)) => {
                let side = shine.side();
                stepped_hull::Order::build(
                    device,
                    (&self.model, &self.built),
                    (side.model, side.built),
                    steps,
                )
            }
            _ => None,
        };
        Ok(self)
    }

    /// Multiplies every vertex's colour (alpha untouched) by `tint` over the
    /// model's own, rewriting the vertex buffer only when `tint` changed. A
    /// no-op on a ramped model, which colours its vertices afresh every draw.
    pub fn set_tint(&mut self, queue: &wgpu::Queue, tint: CardTint) {
        if self.ramp.is_some() || self.tint == tint {
            return;
        }
        self.tint = tint;
        for (vertex, base) in self.model.vertices.iter_mut().zip(&self.base_colours) {
            // A vertex with alpha under one is a reflection's (`clip::reflect`
            // fades it from the card's edge); the picture's own are opaque.
            let by = if vertex.colour[3] < 1.0 {
                tint.mirror
            } else {
                tint.front
            };
            for channel in 0..3 {
                vertex.colour[channel] = base[channel] * by[channel];
            }
        }
        self.built.geometry.write_all(queue, &self.model.vertices);
    }

    /// Lights the model with `light` in place of `mesh.wesl`'s two-light stand-in, in the scene
    /// block every draw binds. A model nothing lights keeps the stand-in.
    #[must_use]
    pub fn lit_by(self, queue: &wgpu::Queue, light: Light) -> Self {
        let scene = Scene {
            light,
            ..Scene::off()
        };
        queue.write_buffer(&self.built.fog_buffer, 0, bytemuck::bytes_of(&scene));
        self
    }

    /// Gives this preview the circuit model's own material, taken out of the
    /// model before it was built - see [`track_model::Ramp::take`].
    #[must_use]
    pub fn with_ramp(mut self, ramp: track_model::Ramp) -> Self {
        self.ramp = Some(ramp);
        self
    }

    #[must_use]
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// A copy of the model as it was built, without the tint now written over its
    /// vertices: what a second target format's preview of the same card is built from.
    #[must_use]
    pub fn untinted_model(&self) -> Model {
        let mut model = self.model.clone();
        for (vertex, base) in model.vertices.iter_mut().zip(&self.base_colours) {
            vertex.colour[..3].copy_from_slice(base);
        }
        model
    }

    fn depth_view(&mut self, device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        let stale = !matches!(&self.depth, Some((_, w, h)) if *w == width && *h == height);
        if stale {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("preview depth"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.depth = Some((
                texture.create_view(&wgpu::TextureViewDescriptor::default()),
                width,
                height,
            ));
        }
        self.depth.as_ref().expect("just set above").0.clone()
    }

    /// Draws the model into `rect` of `space`'s grid, over whatever `view`
    /// already holds.
    ///
    /// `viewport` is the aspect rectangle the UI is drawn into and
    /// `target_size` is `view`'s own full size - the two differ on a
    /// pillarboxed window, and the depth attachment has to match the latter
    /// or the pass is invalid. `orbit` frames the model the asset viewer's
    /// way, and `seconds` places its authored texture and node animations.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
        space: Space,
        rect: [f32; 4],
        orbit: Orbit,
        seconds: f32,
    ) {
        if self.model.vertices.is_empty() || self.model.indices.is_empty() {
            return;
        }
        let (x, y, width, height) = pixel_rect(space, viewport, rect);
        // Clamped to the target: a rectangle authored past the grid's edge on
        // a narrow window would otherwise ask for a viewport outside it,
        // which is a validation error rather than a clipped picture.
        let (max_w, max_h) = (target_size.0 as f32, target_size.1 as f32);
        let x0 = x.clamp(0.0, max_w);
        let y0 = y.clamp(0.0, max_h);
        let x1 = (x + width).clamp(0.0, max_w);
        let y1 = (y + height).clamp(0.0, max_h);
        if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
            return;
        }

        write_uniforms(
            queue,
            &self.uniform_buffer,
            &self.model,
            width / height,
            orbit,
        );
        self.shine_posed = false;
        self.render(
            device,
            queue,
            encoder,
            view,
            target_size,
            seconds,
            (x, y, width, height),
            (x0, y0, x1, y1),
        );
    }

    /// [`Self::draw`] under a camera the caller built rather than the orbit: the model in
    /// `posed.rect` of `posed.space`, posed by `posed.model_matrix` and seen through
    /// `posed.view_projection`.
    pub fn draw_posed_in_rect(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        posed: &PosedInRect,
    ) {
        let PosedInRect {
            viewport,
            target_size,
            space,
            rect,
            view_projection,
            model_matrix,
            seconds,
        } = *posed;
        if self.model.vertices.is_empty() || self.model.indices.is_empty() {
            return;
        }
        let (x, y, width, height) = pixel_rect(space, viewport, rect);
        let (max_w, max_h) = (target_size.0 as f32, target_size.1 as f32);
        let x0 = x.clamp(0.0, max_w);
        let y0 = y.clamp(0.0, max_h);
        let x1 = (x + width).clamp(0.0, max_w);
        let y1 = (y + height).clamp(0.0, max_h);
        if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
            return;
        }
        write_uniforms_raw(queue, &self.uniform_buffer, view_projection, model_matrix);
        self.shine_posed = false;
        self.render(
            device,
            queue,
            encoder,
            view,
            target_size,
            seconds,
            (x, y, width, height),
            (x0, y0, x1, y1),
        );
    }

    /// [`Self::draw_mode3d`], falling back to [`Self::draw`] when `mode3d` is
    /// `None` or its own `screen.xml` authors no usable `<Mode3D>` - the one
    /// call both selection screens' draw sites make (live and `--menu-page`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_auto(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
        space: Space,
        mode3d: Option<&oag_ui::screen::Model>,
        rect: [f32; 4],
        orbit: Orbit,
        seconds: f32,
    ) {
        let drew_mode3d = mode3d.is_some_and(|model| {
            self.draw_mode3d(
                device,
                queue,
                encoder,
                view,
                viewport,
                target_size,
                space,
                model,
                seconds,
            )
        });
        if !drew_mode3d {
            self.draw(
                device,
                queue,
                encoder,
                view,
                viewport,
                target_size,
                space,
                rect,
                orbit,
                seconds,
            );
        }
    }

    /// [`Self::draw`], with the disc's own `<Mode3D>` camera in place of an
    /// [`Orbit`] - see [`mode3d_view_projection`]. `None` when the circuit's
    /// `screen.xml` authors no usable `<Mode3D>`, so a caller falls back to
    /// [`Self::draw`].
    ///
    /// **Draws into the full letterboxed screen, not `rect`** - unlike
    /// [`Self::draw`]'s panel-confined pass, this camera's own
    /// `OriginX`/`OriginY` are a shift of the *screen's* own centre (see
    /// [`mode3d_view_projection`]), so confining the viewport to the panel
    /// would apply that shift, and the fixed FOV/aspect, against the wrong
    /// rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_mode3d(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
        space: Space,
        model: &oag_ui::screen::Model,
        seconds: f32,
    ) -> bool {
        if self.model.vertices.is_empty() || self.model.indices.is_empty() {
            return false;
        }
        let Some((view_projection, model_matrix)) = mode3d_view_projection(model, space) else {
            return false;
        };
        self.draw_matrices(
            device,
            queue,
            encoder,
            view,
            viewport,
            target_size,
            space,
            view_projection,
            model_matrix,
            seconds,
        )
    }

    /// [`Self::draw_mode3d`]'s second half: draws into the full letterboxed
    /// screen under a camera the caller already built. One seam for every
    /// 3-D thing a menu places with a pose of its own - a circuit's
    /// `<Mode3D>` here, a campaign flyer in [`crate::flyer::flyer_view_projection`].
    ///
    /// `false` when the model is empty or the screen rectangle is degenerate.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_matrices(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
        space: Space,
        view_projection: Mat4,
        model_matrix: Mat4,
        seconds: f32,
    ) -> bool {
        if self.model.vertices.is_empty() || self.model.indices.is_empty() {
            return false;
        }
        let (x, y, width, height) =
            pixel_rect(space, viewport, [0.0, 0.0, space.size.0, space.size.1]);
        let (max_w, max_h) = (target_size.0 as f32, target_size.1 as f32);
        let x0 = x.clamp(0.0, max_w);
        let y0 = y.clamp(0.0, max_h);
        let x1 = (x + width).clamp(0.0, max_w);
        let y1 = (y + height).clamp(0.0, max_h);
        if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
            return false;
        }

        write_uniforms_raw(queue, &self.uniform_buffer, view_projection, model_matrix);
        self.shine_posed = self.shine.is_some();
        if let Some(shine) = &mut self.shine {
            shine.write(queue, model_matrix, seconds);
        }
        if let Some(ramp) = &self.ramp {
            ramp.shade(&mut self.model.vertices, model_matrix);
            self.built.geometry.write_all(queue, &self.model.vertices);
        }
        self.render(
            device,
            queue,
            encoder,
            view,
            target_size,
            seconds,
            (x, y, width, height),
            (x0, y0, x1, y1),
        );
        true
    }

    /// The render pass both [`Self::draw`] and [`Self::draw_mode3d`] run,
    /// once each has written its own uniforms - texture/node animation
    /// sampling, the pass itself, and the three draw-call lists in the
    /// model's own paint order. Split out so the two only duplicate the
    /// camera maths that actually differs between them.
    #[allow(clippy::too_many_arguments)]
    fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        target_size: (u32, u32),
        seconds: f32,
        viewport_px: (f32, f32, f32, f32),
        scissor_px: (f32, f32, f32, f32),
    ) {
        queue.write_buffer(
            &self.built.anim_buffer,
            0,
            bytemuck::bytes_of(&TexAnims::sample(&self.model, seconds)),
        );
        queue.write_buffer(
            &self.built.node_anim_buffer,
            0,
            bytemuck::bytes_of(&NodeAnims::sample(&self.model, seconds)),
        );

        let depth_view = self.depth_view(device, target_size.0.max(1), target_size.1.max(1));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("preview"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        // The viewport is the unclamped rectangle so the projection keeps its
        // aspect; the scissor is what actually confines the pixels.
        let (x, y, width, height) = viewport_px;
        pass.set_viewport(x, y, width, height, 0.0, 1.0);
        let (x0, y0, x1, y1) = scissor_px;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to the target above"
        )]
        pass.set_scissor_rect(x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32);

        if let (true, Some(shine), Some(order)) = (self.shine_posed, &self.shine, &self.stepped) {
            let hull = stepped_hull::Side {
                model: &self.model,
                built: &self.built,
                uniforms: &self.bind_group,
            };
            order.draw(&mut pass, &hull, &shine.side());
            return;
        }
        pass.set_bind_group(0, &self.bind_group, &[0]);
        pass.set_bind_group(2, &self.built.fog_bind, &[0]);
        pass.set_bind_group(3, &self.built.anim_bind, &[]);
        let mut cursor = self.built.geometry.cursor(&mut pass);
        pass.set_index_buffer(self.built.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        let bind = |draw: &oag_mesh::mesh::DrawCall| {
            let slot = draw.texture.map_or(0, |t| t + 1);
            &self.built.texture_binds[if slot < self.built.texture_binds.len() {
                slot
            } else {
                0
            }]
        };
        pass.set_pipeline(&self.built.pipeline);
        for draw in &self.model.draws {
            pass.set_bind_group(1, bind(draw), &[]);
            cursor.draw(&mut pass, &draw.range);
        }
        draw_cutout_then_transparent(
            &mut pass,
            &mut cursor,
            &self.model,
            self.built.cutout_set(),
            self.built.transparent_set(),
            bind,
        );
        if let (true, Some(shine)) = (self.shine_posed, &self.shine) {
            shine.draw(&mut pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_core::math::Vec4;

    #[test]
    fn a_grid_rect_lands_where_the_ui_draws_it() {
        let space = Space::PSP;
        // A window exactly the PSP's shape: the grid maps 1:1 scaled.
        let (x, y, w, h) = pixel_rect(space, (0.0, 0.0, 960.0, 544.0), [290.0, 25.0, 170.0, 200.0]);
        assert_eq!((x, y, w, h), (580.0, 50.0, 340.0, 400.0));
        // A wider window pillarboxes: the grid is centred and the rect moves
        // with it, keeping its size.
        let (x, y, w, h) = pixel_rect(space, (0.0, 0.0, 1920.0, 544.0), [0.0, 0.0, 480.0, 272.0]);
        assert!((x - 480.0).abs() < 0.5 && y.abs() < 0.5, "{x} {y}");
        assert!(
            (w - 960.0).abs() < 0.5 && (h - 544.0).abs() < 0.5,
            "{w} {h}"
        );
    }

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
