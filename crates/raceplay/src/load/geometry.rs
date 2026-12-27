//! Which surface a circuit draws: its own art, or the ribbon this build derives.
//!
//! Its own module because `super` is at this project's 1,000-line ceiling, and
//! because the choice is one decision made in one place - a `.rcsmodel` that is
//! absent, one that will not decode, and one in a container this build reads
//! are three outcomes with one fallback between them.

use oag_mesh::mesh::rcs::psp2::circuit_pads::HidePads;
use oag_mesh::mesh::rcs::siblings::{Siblings, Spelling};
use oag_mesh::mesh::{self, Model};

/// The `.rcsmodel` beside a circuit's `.vex`, and the name it was found under.
///
/// Tried in the order `oag_mesh::mesh::rcs::siblings::Siblings::probe` lists
/// them: **`trackZone.rcsmodel` in a Zone race on Wipeout 2048, only when
/// [`super::Options::zone_model`] asks for it** (its road is `fc01_dummy`,
/// drawn as the fog colour), then `track.rcsmodel`, then the Omega Collection's
/// `track.final.rcsmodel`. No circuit ships both of the last two, so the order
/// only decides which title's lookup pays a second, failing read. The Zone
/// model is its own circuit art with its own skeleton, clip and PVS, found
/// by the same stem rule, so everything downstream that follows
/// `geometry_name` follows it too. A Zone model in any other container (the
/// Omega Collection ships some) is passed over, so Omega's racing does not
/// move and HD's and Pulse's, which name no such file, never reach it.
pub(super) fn sibling_model(
    archives: &mut oag_assets::Archives,
    track: &str,
    zone: bool,
    report: &mut Vec<String>,
) -> (Option<Vec<u8>>, Option<String>) {
    for set in Siblings::probe(track, zone) {
        let Ok(blob) = archives.read_name(&set.model) else {
            continue;
        };
        if set.spelling == Spelling::Zone {
            if !mesh::rcs::psp2::is_psp2(&blob) || oag_rcs::rcsmodel::psp2::is_ps4(&blob) {
                continue;
            }
            report.push(format!(
                "zone: {} is this circuit's Zone model, drawn in place of track.rcsmodel",
                set.model
            ));
        }
        return (Some(blob), Some(set.model));
    }
    report.push(format!(
        "{track}: a PS3 .vex with no .rcsmodel beside it - drawing the \
         derived ribbon instead, as --ribbon does"
    ));
    (None, None)
}

/// A `.vex` circuit's model with its batches' own cull bit honoured where the title's rule says
/// so (`oag_title::Looks::batch_back_face_cull`, `docs/rendering/batch-cull.md`). Where it does
/// not and the model already asks for culling, that is for the open sea alone
/// (`load::water`), so every other solid draw's bit is dropped.
pub(super) fn with_batch_cull(
    mut model: Model,
    looks: &oag_title::Looks,
    platform: oag_title::Platform,
) -> Model {
    let rule = looks.culls_batch_back_faces(platform);
    if !rule && model.per_batch_cull {
        mesh::vex_sea::keep_only_its_culling(&mut model);
    }
    model.per_batch_cull |= rule;
    model
}

/// The same rule on every craft a race draws whole: each livery's hull (own craft, opponents,
/// Concept and Zone hulls; the ghost borrows one) and its wreck
/// (`docs/rendering/batch-cull.md`, "Hulls").
pub(super) fn cull_hulls(
    liveries: &mut [oag_livery::Livery],
    looks: &oag_title::Looks,
    platform: oag_title::Platform,
) {
    let rule = looks.culls_batch_back_faces(platform);
    for livery in liveries {
        livery.hull.per_batch_cull |= rule;
        if let Some(wreck) = &mut livery.wreck {
            wreck.model.per_batch_cull |= rule;
        }
    }
}

/// Which of the circuit's own pads a race leaves out: both where it draws its own pad model in
/// their place, the weapon pads where weapons are off for the mode or the event
/// (`oag_race::Mode::weapons_enabled`), the sets the race's weapon pad mask leaves off
/// (`oag_raceplay::Options::weapon_pad_mask`), and the speed pads where the event switches them
/// off (`Options::speed_pads_off`), else none.
pub(super) fn hidden_pads(
    replaced: bool,
    weapons_on: bool,
    pad_mask: Option<u8>,
    speed_on: bool,
) -> HidePads {
    if replaced || (!weapons_on && !speed_on) {
        HidePads::All
    } else if !speed_on {
        HidePads::SpeedAndUnarmed(pad_mask.unwrap_or(0b1111))
    } else if !weapons_on {
        HidePads::Weapon
    } else if let Some(mask) = pad_mask {
        HidePads::Unarmed(mask)
    } else {
        HidePads::None
    }
}

/// The circuit's authored geometry, or `None` when the caller should draw the
/// derived ribbon instead.
///
/// **Two containers wear the `.rcsmodel` extension.** Wipeout HD's needs the
/// `.vex` beside it - a chunk is addressed by hash and its vertex stride comes
/// from the node's authored box - and Wipeout 2048's needs neither, so it takes
/// a builder of its own rather than a branch inside HD's. See
/// `oag_mesh::mesh::rcs::psp2`.
///
/// A sibling that will not decode falls back exactly as a missing one does, and
/// the report says which happened: they need different work to fix.
///
/// **Excludes both pad classes' chunks on a Wipeout HD source.**
/// `oag_mesh::mesh::rcs::build_scene`'s own doc comment explains why - a
/// caller that wants a circuit's `Weapon Pad`/`Speedup Pad` geometry reaches
/// it through `pads::ps3_pad_models` instead, which is what gives
/// `race::load` a tintable, gateable model rather than one baked
/// unremovably into this one.
///
/// **And the chunks the original draws only behind the glass** (Vineta K):
/// they come back as their own two models, for the scene's
/// behind-the-glass target - see `oag_mesh::mesh::rcs::build_scene_views`.
///
/// `mode` decides what 2048's and Omega's containers leave out: their Zone passes keep the
/// `wohdmeshrefract` meshes in the main view and draw no refraction target
/// (`psp2::refraction_only`), and a Detonator, graded by stage like Zone, keeps the road's Zone
/// flag, so its main view does not take the alternate fog.
///
/// `hide_pads` leaves circuit pads out of the world-space pass. 2048's and Omega's containers
/// hold both pad classes there, so this is also where a weapons-off race drops their weapon pads
/// (`mesh::rcs::psp2::circuit_pads::HidePads`); HD's weapon pads are a model of their own
/// (`pads::ps3_pad_models`), so only `All` reaches `mesh::rcs::build_scene_views`.
#[allow(clippy::too_many_arguments)]
pub(super) fn track_model(
    archives: &mut oag_assets::Archives,
    track: &str,
    track_blob: &[u8],
    geometry: &Option<Vec<u8>>,
    model_name: Option<&str>,
    looks: &oag_title::Looks,
    mode: oag_race::Mode,
    store: oag_display::scene_store::SceneStore,
    water: oag_display::display::Water,
    hide_pads: HidePads,
    report: &mut Vec<String>,
) -> (Option<Model>, crate::BehindGlassModels) {
    let none = crate::BehindGlassModels::default;
    // The title's LOD bias on its material textures
    // (`oag_title::Looks::material_lod_bias`) and its render-state rule
    // (`oag_title::Looks::material_render_state`), on every model this
    // circuit's geometry builds: the track and what it draws behind its glass.
    let material_lod_bias = looks.material_lod_levels();
    let render_state = looks.material_render_state.applies_everywhere();
    let biased = |mut model: Model| {
        model.material_lod_bias = material_lod_bias;
        if render_state {
            model.honour_render_state();
        }
        model
    };
    match geometry {
        None => (None, none()),
        // **Two containers wear this extension.** Wipeout HD's needs the `.vex`
        // beside it - a chunk is addressed by hash and its stride comes from the
        // node's box - and Wipeout 2048's needs neither, so it takes a builder
        // of its own rather than a branch inside HD's. See
        // `oag_mesh::mesh::rcs::psp2`.
        Some(geometry) if mesh::rcs::psp2::is_psp2(geometry) => {
            let animation = psp2_animation(archives, track, model_name, report);
            let built = mesh::rcs::psp2::build_race_circuit(
                track,
                geometry,
                animation.as_ref(),
                &mut crate::stages::reader(archives),
                water,
                hide_pads,
            );
            match built {
                Ok((mut model, built)) => {
                    report.push(format!("{track}: {}", built.describe()));
                    if hide_pads == HidePads::Weapon {
                        report.push(format!(
                            "{track}: weapons are off, the circuit's own weapon pads are not drawn"
                        ));
                    }
                    // 2048 and Omega draw a mesh named `wohdmeshrefract` only into their
                    // refraction target, never the main view, outside Zone mode
                    // (`psp2::refraction_only`); the target gets those meshes.
                    let split = if mode == oag_race::Mode::Zone {
                        mesh::rcs::psp2::refraction_only::Split::default()
                    } else {
                        mesh::rcs::psp2::refraction_only::split_refraction_target(
                            &mut model,
                            geometry,
                            mode != oag_race::Mode::Detonator,
                        )
                    };
                    let mut behind = none();
                    if split.out == 0 {
                        // No target, so nothing for the tunnel glass to sample.
                        mesh::rcs::psp2::refraction::clear(&mut model);
                    } else {
                        report.push(format!(
                            "{track}: {} mesh(es) named `wohdmeshrefract` left out of the main \
                             view and drawn into the refraction target with {} `0x30` mesh(es)",
                            split.out, split.in_target
                        ));
                        let mut groups = split.target;
                        for group in [&mut groups.alternate_fog, &mut groups.primary_fog]
                            .into_iter()
                            .flatten()
                        {
                            group.material_lod_bias = material_lod_bias;
                        }
                        let alternate_fog = (groups.alternate_fog.is_some()
                            || split.main_view_alternate > 0)
                            .then(|| {
                                super::environment::envsettings_alternate_fog(
                                    archives, track, true, report,
                                )
                            })
                            .flatten();
                        // The main view's tagged meshes take it as the model's second fog,
                        // under the same curve.
                        if split.main_view_alternate > 0
                            && let Some(fog) = alternate_fog
                        {
                            model.caustic.underwater_fog =
                                Some(oag_mesh::mesh::TrackFog::authored(fog.colour, fog.density));
                            report.push(format!(
                                "{track}: {} main-view vertex(es) named wohdsecondaryfog take \
                                 the alternate fog",
                                split.main_view_alternate
                            ));
                        }
                        behind = crate::BehindGlassModels {
                            groups,
                            alternate_fog,
                            mirror: None,
                            sky_floor: looks.glass_sky_only_above_water.applies_everywhere().then(
                                || {
                                    super::environment::water_plane_height(archives, track)
                                        .unwrap_or(
                                            crate::scene::behind_glass::Mirror::DEFAULT
                                                .plane_height,
                                        )
                                },
                            ),
                            size: mesh::rcs::psp2::refraction_only::target_size(
                                oag_rcs::rcsmodel::psp2::is_ps4(geometry),
                            ),
                            resolution: Default::default(),
                        };
                    }
                    // Both take the cull bit; 2048 also its depth-write bit, which
                    // its packet player is read to honour. Omega's reader is unread
                    // (`Model::honour_depth_write`).
                    model.material_lod_bias = material_lod_bias;
                    if render_state {
                        model.honour_cull();
                        if !oag_rcs::rcsmodel::psp2::is_ps4(geometry) {
                            model.honour_depth_write();
                        }
                    }
                    (Some(model), behind)
                }
                Err(error) => {
                    report.push(format!(
                        "{track}: the .rcsmodel beside it will not decode ({error:#}) - \
                         drawing the derived ribbon instead, as --ribbon does"
                    ));
                    (None, none())
                }
            }
        }
        Some(geometry) => {
            let built = mesh::rcs::build_scene_views(
                track,
                track_blob,
                geometry,
                &mut crate::stages::reader(archives),
                store,
                water,
                hide_pads == HidePads::All,
            );
            match built {
                Ok((model, mut groups, built)) => {
                    report.push(format!("{track}: {}", built.describe()));
                    // HD's sea samples the planar reflection target under `original`; a
                    // circuit with no behind-the-glass chunk fills that one target with it
                    // (`scene::behind_glass`, "The planar reflection").
                    let mirror = (groups.is_empty()
                        && water == oag_display::display::Water::Original
                        && built.water_chunks.sea > 0)
                        .then(|| super::environment::envsettings_mirror(archives, track, report));
                    if mirror.is_some() {
                        match mesh::rcs::build_reflection(track, track_blob, geometry, &model) {
                            Ok(reflected) => groups = reflected,
                            Err(error) => report.push(format!(
                                "{track}: the planar reflection's chunks will not build \
                                 ({error:#}); the target holds the sky alone"
                            )),
                        }
                    }
                    groups.alternate_fog = groups.alternate_fog.map(biased);
                    groups.primary_fog = groups.primary_fog.map(biased);
                    // The pair the target's alternate group is fogged with, read
                    // only for a circuit that has one, so no other report moves.
                    let alternate_fog = (!groups.is_empty())
                        .then(|| {
                            super::environment::envsettings_alternate_fog(
                                archives, track, false, report,
                            )
                        })
                        .flatten();
                    (
                        Some(biased(model)),
                        crate::BehindGlassModels {
                            groups,
                            alternate_fog,
                            size: if mirror.is_some() {
                                crate::scene::behind_glass::REFLECTION_SIZE
                            } else {
                                crate::BehindGlassModels::default().size
                            },
                            mirror,
                            sky_floor: None,
                            resolution: Default::default(),
                        },
                    )
                }
                Err(error) => {
                    report.push(format!(
                        "{track}: the .rcsmodel beside it will not decode ({error:#}) - \
                     drawing the derived ribbon instead, as --ribbon does"
                    ));
                    (None, none())
                }
            }
        }
    }
}

/// The `.rcsskeleton` and `.rcsanimclip` beside a Wipeout 2048 circuit, or
/// `None` with a report line saying which was missing or would not decode.
///
/// **A circuit with a skeleton and no clip still gets its skeleton**: the
/// nodes place the geometry even when nothing moves it, so the clip's
/// absence costs the motion and not the placement. A circuit with no
/// skeleton at all draws its node-bound meshes through the model's own bind
/// matrices - see `oag_mesh::mesh::rcs::psp2::placement`.
fn psp2_animation(
    archives: &mut oag_assets::Archives,
    track: &str,
    model_name: Option<&str>,
    report: &mut Vec<String>,
) -> Option<mesh::rcs::psp2::Animation> {
    // Beside the `.rcsmodel` that was actually found, so the Omega Collection's
    // `track.final.rcsmodel` reads `track.final.rcsskeleton` and not a
    // `track.rcsskeleton` that does not exist.
    let Siblings {
        skeleton: skeleton_name,
        clip: clip_name,
        ..
    } = match model_name {
        Some(model) => Siblings::beside(model)?,
        None => Siblings::plain(track)?,
    };
    let Ok(skeleton) = archives.read_name(&skeleton_name) else {
        report.push(format!(
            "{track}: no .rcsskeleton beside it - node-bound scenery is placed by the \
             model's own bind matrices and nothing moves"
        ));
        return None;
    };
    let clip = archives.read_name(&clip_name).ok();
    if clip.is_none() {
        report.push(format!(
            "{track}: no .rcsanimclip beside it - the scenery is placed and nothing moves"
        ));
    }
    match mesh::rcs::psp2::Animation::parse(&skeleton, clip.as_deref()) {
        Ok(animation) => {
            report.push(format!(
                "{track}: {} skeleton node(s), {} animated over {} track(s), {:.1} s loop",
                animation.skeleton.nodes.len(),
                animation.clip.as_ref().map_or(0, |c| c.tracks.len()),
                animation.clip.as_ref().map_or(0, |c| c.tracks.len()),
                animation.clip.as_ref().map_or(0.0, |c| c.duration),
            ));
            Some(animation)
        }
        Err(error) => {
            report.push(format!(
                "{track}: the .rcsskeleton/.rcsanimclip beside it will not decode ({error}) - \
                 node-bound scenery is placed by the model's own bind matrices and nothing moves"
            ));
            None
        }
    }
}

/// The second element of [`track_model`]'s return, folded into the load
/// report: whether it draws or was decoded and held back is
/// `oag_race::Mode::weapons_enabled`'s call, made at `Scene::new` rather than
/// here - see `race::load`'s own comment on `weapon_pad_model` for why the
/// decode itself stays unconditional.
///
/// **Its own function because the PS3 path used to have no branch at all.**
/// `oag_raceplay::load` set `weapon_pad_model` to `None` outright whenever
/// `!vex_geometry`, which is always true on the PS3 path - a circuit's weapon
/// pads there are baked into `rcs_model`'s own world-space chunk pass rather
/// than named by a PSP-shaped `Weapon Pad` node, so [`track_model`] pulls
/// them out as its own second element instead, and this is where that
/// element turns into the same report line the PSP-shaped path already
/// writes. Reported from play: HD drew weapon pads in every mode, because the
/// mode's own gate had nothing to act on.
pub(super) fn weapon_pad_model(
    pads: Option<Model>,
    weapons_on: bool,
    report: &mut Vec<String>,
) -> Option<Model> {
    match &pads {
        Some(pads) => report.push(format!(
            "{} the track's weapon pads: {} triangle(s), {} material(s)",
            if weapons_on {
                "drawing"
            } else {
                "decoded but not drawing (weapons off in this mode)"
            },
            pads.indices.len() / 3,
            pads.draws.len() + pads.alpha_tested_draws.len() + pads.transparent_draws.len(),
        )),
        None => report.push(
            "the track's .rcsmodel authors no Weapon Pad chunk this build could place - \
             no pickup plates are drawn"
                .to_string(),
        ),
    }
    pads
}
