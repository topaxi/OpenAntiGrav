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
/// `BlendMode="add"` is made [`unlit_additive`]. A medal whose
/// entry is absent or does not decode is reported and left out: that medal then draws nothing.
pub(super) fn medal_models(
    hud: &oag_hud::Assets,
    archives: &mut oag_assets::Archives,
    report: &mut Vec<String>,
) -> Vec<(oag_hud::ImageModel, Model)> {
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
                    if widget.additive {
                        unlit_additive(&mut model, widget.colour);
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

/// The blend a `BlendMode="add"` widget draws with: the texel added over what is under it, at
/// full weight. Not [`oag_mesh::mesh::Blend::ADDITIVE`]'s alpha-weighted add: the full-bar
/// glow's `nitro_gauge_glow.gtf` carries an alpha of about zero everywhere, so an alpha-weighted
/// add draws nothing (tried; the frame against the reference's frame 06 shows the strip only
/// under this one).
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
