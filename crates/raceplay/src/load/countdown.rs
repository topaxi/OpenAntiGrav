//! The start countdown's `<Mode3D><Model>` meshes.

use super::*;

/// Loads the two models a mode's own layout places a start countdown by, found by
/// widget name: `Cockpit321Go` (Pulse's digits) and `ReadyGo` (the ring behind
/// them, and on Pure the whole of it). A layout with neither gets neither, and an
/// absent or undecodable entry is reported. What is shown when is the title's
/// (`oag_title::HudArt::start_countdown`).
pub(super) fn models(
    hud: &oag_hud::Assets,
    archives: &mut oag_assets::Archives,
    report: &mut Vec<String>,
) -> crate::StartArt {
    let mut named = |name: &str| {
        let widget = hud
            .layout
            .as_ref()
            .and_then(|layout| layout.models.iter().find(|model| model.name == name))
            .filter(|widget| !widget.src.is_empty())?;
        match archives.read_name(&widget.src) {
            Ok(blob) => match crate::hud::build_model(archives, &widget.src, &blob) {
                Ok(model) => {
                    report.push(format!(
                        "{}: {} triangle(s), radius {:.2} - the countdown's {name} Mode3D model",
                        widget.src,
                        model.indices.len() / 3,
                        model.radius,
                    ));
                    Some((model, widget.clone()))
                }
                Err(error) => {
                    report.push(format!("{}: did not decode ({error})", widget.src));
                    None
                }
            },
            Err(_) => {
                report.push(format!(
                    "{}: absent - the countdown draws without {name} this race",
                    widget.src
                ));
                None
            }
        }
    };
    crate::StartArt {
        digits: named("Cockpit321Go"),
        ring: named("ReadyGo"),
    }
}

/// Detonator's three medal `<ImageModel>`s (`DetonatorGoldMedal`, `Silver`, `Bronze`) and Zone
/// Battle's bar effects ([`oag_hud::zone_battle::MODELS`]), decoded through the HUD's
/// own model builder, each with the widget that places it. A widget authored
/// `BlendMode="add"` is made [`unlit_additive`], and any other's effect bodies
/// [`over_by_alpha`]. A medal whose
/// entry is absent or does not decode is reported and left out: that medal then draws nothing.
pub(super) fn medal_models(
    hud: &oag_hud::Assets,
    archives: &mut oag_assets::Archives,
    rig: Option<(&str, bool)>,
    report: &mut Vec<String>,
) -> Vec<(oag_hud::ImageModel, Model)> {
    let rig = rig.and_then(|(path, ps4)| crate::authored_light(archives, path, ps4, ps4, report));
    let probe = rig
        .is_some()
        .then(|| medal_probe(archives, report))
        .flatten();
    let Some(layout) = hud.layout.as_ref() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for widget in layout.image_models.iter().filter(|widget| {
        oag_hud::DETONATOR_MEDAL_WIDGETS
            .iter()
            .any(|(_, name)| *name == widget.name)
            || oag_hud::zone_battle::MODELS.contains(&widget.name.as_str())
    }) {
        match archives.read_name(&widget.src) {
            Ok(blob) => match crate::hud::build_model(archives, &widget.src, &blob) {
                Ok(mut model) => {
                    if let Some(probe) = &probe {
                        oag_mesh::mesh::rcs::medal::probe(&mut model, probe);
                    }
                    if let Some(rig) = &rig {
                        oag_mesh::mesh::rcs::medal::light(
                            &mut model.materials,
                            rig.direction,
                            rig.sun,
                            rig.ambient,
                        );
                    }
                    if widget.additive {
                        unlit_additive(&mut model, widget.colour);
                    } else {
                        over_by_alpha(&mut model);
                    }
                    report.push(format!(
                        "{}: {} triangle(s), radius {:.2} - {}'s ImageModel, in {:?}",
                        widget.src,
                        model.indices.len() / 3,
                        model.radius,
                        widget.name,
                        widget.rect
                    ));
                    out.push((widget.clone(), model));
                }
                Err(error) => report.push(format!(
                    "{}: did not decode ({error:#}) - {} draws nothing",
                    widget.src, widget.name
                )),
            },
            Err(_) => report.push(format!(
                "{}: absent - {} draws nothing this race",
                widget.src, widget.name
            )),
        }
    }
    out
}

/// The medal probe's last copy in search order (`oag_mesh::mesh::rcs::medal::PROBE`).
fn medal_probe(
    archives: &mut oag_assets::Archives,
    report: &mut Vec<String>,
) -> Option<oag_mesh::mesh::ModelTexture> {
    let path = oag_mesh::mesh::rcs::medal::PROBE;
    let copy = archives.read_every_name(path).pop();
    let picture = copy.and_then(|(label, blob)| {
        report.push(format!("{path}: the medal probe, read from {label}"));
        oag_mesh::mesh::ModelTexture::from_gtf(path, &blob)
    });
    if picture.is_none() {
        report.push(format!("{path}: the medal probe did not load"));
    }
    picture
}

/// The blend a `BlendMode="add"` widget draws with, primitive blend mode 1: `ONE`, `ONE`, no
/// alpha in it (`0x005e5e04`; `docs/ghidra/functions/ps3-hdfury-eu/zone-battle-hud-effects.md`,
/// "The widget").
const ADD: oag_mesh::mesh::Blend = oag_mesh::mesh::Blend::same(
    oag_mesh::mesh::BlendFactor::One,
    oag_mesh::mesh::BlendFactor::One,
);

/// A `BlendMode="add"` widget's model as the layout asks for it: every vertex in the widget's
/// `Colour` and emissive (`slots::EMISSIVE`, out of every scene light, so the texel is modulated
/// by that colour alone). A batch whose material already adds (`lightbarrierframeglow`, its
/// alpha-weighted add) keeps that; every other one draws with [`ADD`].
pub(crate) fn unlit_additive(model: &mut Model, colour: [f32; 4]) {
    for vertex in &mut model.vertices {
        vertex.colour = colour;
        vertex.lit = 0.0;
        vertex.slots |= oag_mesh::mesh::slots::EMISSIVE;
    }
    let mut draws = std::mem::take(&mut model.draws);
    draws.append(&mut model.alpha_tested_draws);
    model.transparent_draws.append(&mut draws);
    for draw in &mut model.transparent_draws {
        if draw
            .blend_state
            .is_none_or(|b| b.colour.dst != oag_mesh::mesh::BlendFactor::One)
        {
            draw.blend_state = Some(ADD);
        }
        draw.alpha_test_ref = None;
        draw.writes_depth = false;
    }
}

/// An effect body in a widget with no `BlendMode`: the original draws the model into a picture of
/// its own and lays that over the HUD by the picture's alpha (mode 4, `SRC_ALPHA`,
/// `ONE_MINUS_SRC_ALPHA`), which one draw of the body with that blend equals. Any other material
/// keeps its own blend.
fn over_by_alpha(model: &mut Model) {
    use oag_mesh::mesh::{BlendFactor, material::Surface};
    let materials = &model.materials;
    let is_gauge = |draw: &oag_mesh::mesh::DrawCall| {
        let vertex = model
            .indices
            .get(draw.range.start as usize)
            .and_then(|&index| model.vertices.get(index as usize));
        vertex
            .map(|v| oag_mesh::mesh::slots::material_index(v.slots))
            .and_then(|row| materials.get((row as usize).checked_sub(1)?))
            .is_some_and(|m| matches!(m.surface, Surface::HudGauge { .. }))
    };
    let (gauges, others) = std::mem::take(&mut model.draws)
        .into_iter()
        .partition::<Vec<_>, _>(is_gauge);
    model.draws = others;
    model
        .transparent_draws
        .extend(gauges.into_iter().map(|mut draw| {
            draw.blend_state = Some(oag_mesh::mesh::Blend::same(
                BlendFactor::SrcAlpha,
                BlendFactor::OneMinusSrcAlpha,
            ));
            draw.writes_depth = false;
            draw
        }));
}
