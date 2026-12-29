//! The `graphics.water` setting on a title's `.vex` circuit: the loader's half of
//! `oag_mesh::mesh::vex_water` and `oag_mesh::mesh::vex_sea`.

use oag_display::display::Water;
use oag_mesh::mesh::{self, Model};

/// Applies `law` to `track_model`: `off` holds an open sea still, `enhanced` draws an open sea
/// and the water surfaces `title` lists for this circuit (`oag_title::water`) as enhanced
/// water, and anything else leaves the model as built. Says what it did in the loader report.
pub(super) fn apply(
    track_model: &mut Model,
    law: Water,
    title: &oag_title::Title,
    track: &str,
    report: &mut Vec<String>,
) {
    underwater_fog(track_model, title, track, report);
    let sea = mesh::vex_sea::draws(track_model);
    if sea > 0 {
        let held = law == Water::Off;
        if held {
            mesh::vex_sea::still(track_model);
        }
        report.push(format!(
            "{track}: open sea, {sea} draw(s){}",
            if held { ", held still" } else { "" }
        ));
        // `enhanced` has its own look from below, so its sea stays two-sided.
        if law != Water::Enhanced && title.water.culls_sea(track) {
            // `geometry::with_batch_cull` keeps only the sea's cull flags where the title's
            // batch rule does not ask for all of them.
            track_model.per_batch_cull = true;
            report.push(format!("{track}: open sea, back faces culled"));
        }
    }
    if law != Water::Enhanced {
        return;
    }
    if sea > 0 {
        let tagged = mesh::vex_water::enhanced_sea(track_model);
        report.push(line(track, "the open sea", &tagged));
    }
    if let Some(names) = title.water.textures_of(track) {
        let tagged = mesh::vex_water::enhanced(track_model, names);
        let what = format!("{} texture(s)", tagged.slots);
        report.push(line(track, &what, &tagged));
    }
}

/// Under `enhanced`, takes the circuit's waterfalls out of `track_model` for the falls pass.
/// Called after [`reflection`], so the mirrored circuit keeps them.
pub(super) fn falls(
    track_model: &mut Model,
    law: Water,
    title: &oag_title::Title,
    track: &str,
    visibility: Option<&mut crate::visibility::TrackVisibility>,
    report: &mut Vec<String>,
) -> Option<Box<mesh::vex_falls::Falls>> {
    if law != Water::Enhanced {
        return None;
    }
    let mut falls = mesh::vex_falls::take(track_model, title.water.falls_of(track)?)?;
    if let Some(visibility) = visibility {
        falls.adopt_sections(visibility.sections_mut());
    }
    report.push(format!(
        "{track}: enhanced waterfalls, {} draw(s), {} vertex(es)",
        falls.sheets.len(),
        falls.vertices.len()
    ));
    Some(Box::new(falls))
}

/// The law a track file's water is drawn with: this engine's own water, unless the player's
/// setting is `off`. A track of ours has no original water for `original` to mean, and none of
/// another title's surfaces for a borrowed law.
fn own_law(law: Water) -> Water {
    match law {
        Water::Off => Water::Off,
        _ => Water::Enhanced,
    }
}

/// The law `options`' circuit draws its water with: the player's, or [`own_law`] on a track file.
pub(super) fn law_of(options: &super::Options) -> Water {
    match options.foreign_track {
        Some(_) => own_law(options.water),
        None => options.water,
    }
}

/// Draws the surfaces a track file's `art` calls water (`oag_water`) with [`own_law`]. The
/// art's texture `slots` are the last of `model`'s: its own textures and what the load added.
pub(super) fn apply_own(
    model: &mut Model,
    art: &oag_trackfile::art::Art,
    slots: usize,
    law: Water,
    report: &mut Vec<String>,
) {
    if own_law(law) == Water::Off || !art.meshes.iter().any(|m| m.material.water.is_some()) {
        return;
    }
    let mut wanted = vec![None; model.textures.len()];
    let first = wanted.len().saturating_sub(slots);
    for mesh in art.meshes.iter().filter(|m| m.material.water.is_some()) {
        if let Some(slot) = mesh
            .material
            .texture
            .and_then(|t| wanted.get_mut(first + t))
        {
            *slot = mesh.material.water;
        }
    }
    let tagged = mesh::vex_water::enhanced_slots(model, &wanted);
    report.push(line("art", "the track's own water", &tagged));
}

/// How far from its water a track file's mirror still draws the circuit, in units. The mirror
/// draws everything a second time, and a circuit of rooms hides what is farther behind walls.
const OWN_REACH: f32 = 400.0;

/// The planar reflection `enhanced` water samples, where `track_model` has water: the
/// circuit above the water mirrored into HD's reflection target (`scene::behind_glass`,
/// [`crate::scene::behind_glass::Mirror::enhanced`]).
pub(crate) fn reflection(
    track_model: &Model,
    law: Water,
    track: &str,
    resolution: oag_display::display::ReflectionResolution,
    reach: Option<f32>,
    report: &mut Vec<String>,
) -> Option<crate::BehindGlassModels> {
    if law != Water::Enhanced {
        return None;
    }
    let height = mesh::vex_water::height(track_model)?;
    let reflected = mesh::vex_water::reflected(track_model, height, reach);
    report.push(format!(
        "{track}: enhanced water reflects the circuit about y = {height:.2}, {} draw(s)",
        reflected.draws.len()
            + reflected.alpha_tested_draws.len()
            + reflected.transparent_draws.len()
    ));
    Some(crate::BehindGlassModels {
        size: crate::scene::behind_glass::REFLECTION_SIZE,
        groups: mesh::rcs::BehindGlass {
            primary_fog: Some(reflected),
            alternate_fog: None,
        },
        alternate_fog: None,
        mirror: Some(crate::scene::behind_glass::Mirror::enhanced(height)),
        sky_floor: None,
        resolution,
    })
}

/// Gives `loaded` the [`reflection`] of its circuit's water, where it has one.
pub(super) fn attach_reflection(loaded: &mut super::Loaded, options: &super::Options, track: &str) {
    let mirrored = reflection(
        &loaded.track_model,
        law_of(options),
        track,
        options.reflection_resolution,
        options.foreign_track.as_ref().map(|_| OWN_REACH),
        &mut loaded.report,
    );
    if let Some(mirrored) = mirrored {
        loaded.behind_glass = mirrored;
    }
}

/// Hands the model the title's underwater fog where a vertex of it is flagged for one. It is
/// the circuit's own picture, so the setting does not move it.
fn underwater_fog(
    track_model: &mut Model,
    title: &oag_title::Title,
    track: &str,
    report: &mut Vec<String>,
) {
    let Some(fog) = title.water.underwater_fog else {
        return;
    };
    let flagged = track_model
        .vertices
        .iter()
        .filter(|v| v.slots & mesh::slots::SECOND_FOG != 0)
        .count();
    if flagged == 0 {
        return;
    }
    track_model.caustic.underwater_fog = Some(oag_mesh::mesh::TrackFog::linear(
        fog.colour, fog.near, fog.far,
    ));
    report.push(format!(
        "{track}: underwater fog {:.0}..{:.0} on {flagged} vertex(es)",
        fog.near, fog.far
    ));
}

/// The loader report's line for one tagging.
fn line(track: &str, what: &str, tagged: &mesh::vex_water::Report) -> String {
    format!(
        "{track}: enhanced water on {what}, {} draw(s), {} vertex(es){}",
        tagged.draws,
        tagged.vertices,
        if tagged.missing.is_empty() {
            String::new()
        } else {
            format!(" ({} not bound here)", tagged.missing.join(", "))
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_trackfile::art::{Art, ArtMaterial, ArtMesh, Blend, ShadowRole, TextureSource};

    fn sheet(texture: usize, water: bool) -> ArtMesh {
        ArtMesh {
            name: String::new(),
            positions: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 9.0], [9.0, 0.0, 0.0]],
            normals: vec![[0.0, 1.0, 0.0]; 3],
            texcoords: vec![[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]],
            colours: vec![[1.0; 4]; 3],
            indices: vec![0, 1, 2],
            material: ArtMaterial {
                texture: Some(texture),
                blend: Blend::Opaque,
                culled: true,
                lit: false,
                alpha_ref: None,
                glow: None,
                shine: None,
                water: water.then_some(ArtMaterial::WAVES),
            },
            shadow: ShadowRole::None,
            layer: 0,
            scroll: Some([0.5, 0.0]),
            transform: None,
            pad: None,
            pad_index: None,
            section: None,
            shader: None,
        }
    }

    fn texel(label: &str) -> Option<std::sync::Arc<mesh::ModelTexture>> {
        Some(std::sync::Arc::new(mesh::ModelTexture {
            label: label.into(),
            width: 1,
            height: 1,
            texels: mesh::Texels::Rgba8(vec![10, 60, 70, 255]),
            mip_count: None,
            lod_code: 0.0,
        }))
    }

    /// A surface the file calls water is this engine's water under every setting but `off`,
    /// `original` included, and the surface beside it stays a plain one.
    #[test]
    fn a_track_file_s_water_is_ours_unless_the_player_turned_water_off() {
        let source = |name: &str| TextureSource::Image(name.into());
        let art = Art {
            meshes: vec![sheet(0, false), sheet(1, true)],
            textures: vec![source("road"), source("pool")],
            ..Art::default()
        };
        for (law, wet) in [
            (Water::Off, false),
            (Water::Original, true),
            (Water::Enhanced, true),
            (Water::Hd, true),
        ] {
            let textures = vec![texel("road"), texel("pool")];
            let mut model = crate::foreign::art::model("t", &art, textures, &mut Vec::new());
            apply_own(&mut model, &art, 2, law, &mut Vec::new());
            assert_eq!(mesh::vex_water::is_tagged(&model), wet, "{law:?}");
            let plain = oag_mesh::mesh::slots::DEFAULT;
            assert_eq!(model.vertices[0].slots, plain, "{law:?}: the road");
            assert_eq!(model.vertices[3].slots != plain, wet, "{law:?}: the pool");
        }
    }

    /// A screen in the scenery takes a texture slot of its own, and the pool stays the water.
    #[test]
    fn a_big_screen_does_not_move_the_water_to_another_surface() {
        let source = |name: &str| TextureSource::Image(name.into());
        let mut screen = sheet(0, false);
        screen.name = "screen".into();
        let mut art = Art {
            meshes: vec![screen, sheet(1, true), sheet(2, false)],
            textures: vec![source("advert"), source("pool"), source("road")],
            screen: Some(oag_trackfile::art::broadcast::Screen {
                mesh: "screen".into(),
            }),
            ..Art::default()
        };
        let mut textures = vec![texel("advert"), texel("pool"), texel("road")];
        let hung = crate::foreign::art::hang_screen(&mut art, &mut textures, &mut Vec::new());
        assert!(hung.is_some());
        let slots = textures.len();
        let mut model = crate::foreign::art::model("t", &art, textures, &mut Vec::new());
        apply_own(&mut model, &art, slots, Water::Enhanced, &mut Vec::new());
        let wet = |v: usize| model.vertices[v].slots != oag_mesh::mesh::slots::DEFAULT;
        assert_eq!([wet(0), wet(3), wet(6)], [false, true, false]);
    }
}
