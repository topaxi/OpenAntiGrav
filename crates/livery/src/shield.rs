//! The shield pickup's two models: the per-team shell and the cockpit sphere.
//!
//! Split out of `livery` because the shield is the one model family that takes
//! a per-source branch at load on top of the PSP/PS3 geometry split: the PS2
//! disc's shield needs its external texture set, and its shell is a different
//! file from the PSP's. See [`shell`].

use super::*;
use oag_pulse::race::{COCKPIT_SHIELD, shield_entry_names};

/// One `.vex` by name, from whichever of the two geometry layouts the source
/// uses, or a sentence saying why not.
///
/// **The two layouts are a per-title fact, not a per-model one.** A PSP `.vex`
/// carries its own geometry; a PS3 one is a header whose vertices live in the
/// `.rcsmodel` beside it, which is why [`one`] already branches this way for the
/// hull. Every shield model this file loads needs the same branch, so it is here
/// once rather than copied per caller.
///
/// `Ok` carries a description of what was built, for the loader report; `Err`
/// carries the line to report instead.
pub(super) fn shield_model(
    archives: &mut oag_assets::Archives,
    name: &str,
    store: oag_display::scene_store::SceneStore,
    textures: &mut zone_livery::Reads,
) -> Result<(Model, String, Option<[f32; 4]>), String> {
    let blob = archives
        .read_name(name)
        .map_err(|_| format!("{name}: not in the archive set"))?;
    if !oag_vex::vex::geometry_is_external(&blob) {
        let mut model = mesh::build_with_textures(name, &blob, None)
            .map_err(|error| format!("{name}: {} bytes, does not parse ({error})", blob.len()))?;
        let mut note = format!("{} triangle(s)", model.indices.len() / 3);
        // The PS2 signature [`plume`] takes, on the same gate: every `Texture`
        // node present and none decoded. Both PS2 shield models - the per-team
        // shell and `vr_shield_cockpit.vex` - declare one `Texture` node and
        // carry no pixels, so without this they bind the white 1x1 and the
        // shell's `_ADD` texture never reaches the picture. A PSP shield has its
        // texture embedded and never enters the branch.
        if !model.textures.is_empty() && model.textures.iter().all(Option::is_none) {
            let mut skin = Vec::new();
            ps2_skin(archives, name, &blob, &mut model, &mut skin);
            for line in skin {
                note.push_str("; ");
                note.push_str(line.strip_prefix(&format!("{name}: ")).unwrap_or(&line));
            }
        }
        return Ok((model, note, None));
    }
    let sibling = mesh::rcs::sibling_name(name);
    let geometry = sibling
        .as_deref()
        .and_then(|s| archives.read_name(s).ok())
        .ok_or_else(|| {
            format!("{name}: a .vex with external geometry and no .rcsmodel beside it")
        })?;
    let psp2 = mesh::rcs::psp2::is_psp2(&geometry);
    let (mut model, built, colour) = if psp2 {
        let (mut model, built) = mesh::rcs::psp2::build(name, &geometry, None, &mut |path| {
            textures.read(archives, path)
        })
        .map_err(|error| format!("{name}: its .rcsmodel does not build ({error:#})"))?;
        // Both titles draw every model by its material's state word; the shells' `0x39` culls, so
        // the far side's ribbons do not show through the near side.
        model.honour_cull();
        let half = archives.layout.platform == oag_assets::Platform::Vita;
        (model, built.describe(), shield_colour_psp2(&geometry, half))
    } else {
        let (model, built) = mesh::rcs::build(
            name,
            &blob,
            &geometry,
            &mut |path| textures.read(archives, path),
            store,
            |c| c.mesh,
        )
        .map_err(|error| format!("{name}: its .rcsmodel does not build ({error})"))?;
        (model, built.describe(), shield_colour(&geometry))
    };
    if psp2_alpha_from_texture_alpha(&geometry) {
        for vertex in &mut model.vertices {
            vertex.slots =
                (vertex.slots & !mesh::slots::alpha_channel(3)) | mesh::slots::alpha_channel(3);
        }
    }
    if colour.is_some() {
        // The program multiplies its output by `ShieldColour`. The race writes
        // that colour into the vertex colour each frame, so the authored baked
        // light must not scale it.
        model.shield_shell = true;
        for vertex in &mut model.vertices {
            vertex.colour[..3].fill(1.0);
            // The PS3 program's alpha reads the stream's `VertexColour1.w`,
            // which the mesh build carries as the sun mask (`1.0` with no
            // stream); `docs/ghidra/functions/ps3-hdfury-eu/shield.md`.
            if !psp2 {
                vertex.colour[3] = vertex.sun_mask;
            }
        }
    }
    // **Said out loud because the picture does not say it.** A shield model
    // draws additively and `mesh::rcs` resolves no material - HD authors one per
    // team (`/data/materials/ships/<team>_shield.rcsmaterial`) and nothing here
    // reads it. So the geometry is the disc's and the *brightness* is not: an
    // untextured additive surface at full white washes the hull out, where the
    // PSP shell's own vertices carry a blue-violet at half alpha. Drawing it is
    // still right - it is real decoded geometry, and the substitute is for the
    // missing material alone - but a reviewer looking at an HD capture has to be
    // told which half is recovered.
    let colour_note = match colour {
        Some([r, g, b, a]) => format!("ShieldColour ({r:.3}, {g:.3}, {b:.3}, {a:.3})"),
        None => "no ShieldColour parameter".to_string(),
    };
    Ok((
        model,
        format!(
            "{}, and no material - HD's own .rcsmaterial is not read, so it is \
             brighter and flatter than the disc's; {colour_note}",
            built
        ),
        colour,
    ))
}

/// The `ShieldColour` a shell's `.rcsmodel` authors on its material: the colour
/// the raised shield settles to (`ShipShield_BindColourParam`,
/// `docs/ghidra/functions/ps3-hdfury-eu/shield.md`, "The steady-state colour is
/// read"). `None` when the file does not parse or no material carries it.
fn shield_colour(geometry: &[u8]) -> Option<[f32; 4]> {
    let model = oag_rcs::rcsmodel::Model::parse(geometry).ok()?;
    model
        .materials
        .iter()
        .flat_map(|material| material.parameters.iter())
        .find(|parameter| parameter.hash == oag_fx::absorb_shell::SHIELD_COLOUR)
        .map(|parameter| parameter.value)
}

/// [`shield_colour`] for the Vita/PS4 container (`oag_rcs::rcsmodel::psp2`):
/// four `f32` on PS4, four IEEE halves on the Vita widened by the reader.
///
/// **A half the game reads as zero reads as zero here.** The Vita's bind widens
/// a half with exponent `0` (subnormal) or `0x1f` (Inf/NaN) to `0.0`, which the
/// reader does not (`Feisar_c1`'s red is a subnormal), so `half` flushes both
/// (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`). A value that ends the
/// parameter pool loses its fourth component in the reader (the game copies all
/// sixteen bytes); that alpha is then `0.0`, unread. The only consumer is
/// the max with the cockpit sphere's alpha, which is `1`
/// wherever such a colour occurs (Omega's Zone, an HD-content shell).
fn shield_colour_psp2(geometry: &[u8], half: bool) -> Option<[f32; 4]> {
    let model = oag_rcs::rcsmodel::psp2::parse(geometry).ok()?;
    let value = model
        .materials
        .iter()
        .find_map(|material| material.param(oag_fx::absorb_shell::SHIELD_COLOUR))?;
    let flush = |x: f32| {
        if half && (!x.is_finite() || (x != 0.0 && x.abs() < HALF_MIN_NORMAL)) {
            0.0
        } else {
            x
        }
    };
    match value[..] {
        [r, g, b, a] => Some([flush(r), flush(g), flush(b), flush(a)]),
        [r, g, b] => Some([flush(r), flush(g), flush(b), 0.0]),
        _ => None,
    }
}

/// Whether a Vita/PS4 shell's material is `2048_shipshield_old` (or the cockpit sphere's
/// `hd_shipshield_old`, the same program), which takes its output alpha from the diffuse
/// texture's **alpha** channel (`image_sample ... dmask:0x8`) times `ShieldColour.a` and the
/// vertex alpha, or one of HD's materials a pack's craft keeps, whose Vita programs do the same;
/// the builder's default reads the red channel, which on the hexagon atlas is a
/// dim gradient. `2048_Magnetic_Shield` reads red, so it keeps the default
/// (`docs/ghidra/functions/ps4-omega-eu/shield.md`, "The two shell programs").
fn psp2_alpha_from_texture_alpha(geometry: &[u8]) -> bool {
    oag_rcs::rcsmodel::psp2::parse(geometry).is_ok_and(|model| {
        model.materials.iter().any(|material| {
            let name = material.name.to_ascii_lowercase();
            [
                "2048_shipshield_old.rcsmaterial",
                "hd_shipshield_old.rcsmaterial",
                "hexagonalshield_rich.rcsmaterial",
                "hexagonalshield_alpha.rcsmaterial",
                "zonebattle_shield.rcsmaterial",
            ]
            .iter()
            .any(|file| name.ends_with(file))
        })
    })
}

/// The smallest normal binary16, `2^-14`; anything under it is a subnormal.
const HALF_MIN_NORMAL: f32 = 6.103_515_6e-5;

/// The shell a fired Shield pickup raises, from the first of
/// [`oag_pulse::race::shield_entry_names`] the source actually carries.
///
/// **Absence is reported rather than fatal**, exactly as [`plume`]'s is: a
/// source without either model is a source without a shield visual, which is a
/// missing feature and not a broken load. The report names which of the two
/// names answered, because they mean different things - the per-team one is what
/// `ShipShield_Construct` (`0x0885db38`) assembles, the shared one is this
/// project's reading of what a Pure source must mean by the same effect.
///
/// **No texture-transform track and no vertex rework**, unlike the plume: the
/// model is one mesh with one `_ADD` texture, and the animation is entirely in
/// the transform and the vertex colour that
/// `oag_fx::shield::ShipShield` computes. Anything done to the mesh here
/// would be a second, invisible place for the look to come from. The PS2
/// branch in [`shield_model`] touches only which texture a draw binds, never a
/// vertex, and the PS2 shell is `extrashield.vex`, not the PSP's `shipshield.vex`
/// (see [`oag_pulse::race::shield_entry_names`]).
pub(super) fn shell(
    archives: &mut oag_assets::Archives,
    team: &str,
    ship_dir: &str,
    team_model: Option<&str>,
    store: oag_display::scene_store::SceneStore,
    report: &mut Vec<String>,
) -> Option<(Model, Option<[f32; 4]>)> {
    let names = shield_entry_names(ship_dir, team, archives.layout.platform, team_model);
    for (index, name) in names.iter().enumerate() {
        let provenance = if index == 0 {
            "the team's own"
        } else {
            "shared - this source carries no per-team shell"
        };
        match shield_model(archives, name, store, &mut zone_livery::Reads::new(None)) {
            Ok((model, note, colour)) => {
                report.push(format!("{name}: {note} - the shield shell, {provenance}"));
                return Some((model, colour));
            }
            Err(line) => report.push(line),
        }
    }
    report.push(format!(
        "{}: no shield shell for this team",
        names.join(" nor ")
    ));
    None
}

/// The sphere the original draws **instead of** the shell when the camera is
/// inside the craft, `Data\Weapons\vr_shield_cockpit.vex`.
///
/// Not per team and not per track - one entry serves every craft, which is why
/// it loads once beside the rocket's model rather than per [`Livery`]. On the
/// disc for all three titles: Pulse and Pure carry it whole, HD as the usual
/// `.vex`/`.rcsmodel` pair.
///
/// **`ShipShield_Update` chooses between the two on `craft+0x6d`**, the same
/// byte `oag_display::display::CameraView::draws_own_ship` reads - see that function,
/// whose confidence-70 note this is a second consumer for.
///
/// The second value is the sphere's `ShieldColour` alpha, which Omega's and
/// 2048's constructor takes the larger of with the shell's: `1.0` when the model
/// is missing or authors no such parameter (the object's white default).
pub fn cockpit_shield(
    archives: &mut oag_assets::Archives,
    entry: Option<&'static str>,
    store: oag_display::scene_store::SceneStore,
    report: &mut Vec<String>,
) -> (Option<Model>, f32) {
    let name = entry.unwrap_or(COCKPIT_SHIELD);
    match shield_model(archives, name, store, &mut zone_livery::Reads::new(None)) {
        Ok((model, note, colour)) => {
            report.push(format!(
                "{name}: {note} - the shield seen from inside the cockpit"
            ));
            (Some(model), colour.map_or(1.0, |colour| colour[3]))
        }
        Err(line) => {
            report.push(format!("{line} - no cockpit shield"));
            (None, 1.0)
        }
    }
}
