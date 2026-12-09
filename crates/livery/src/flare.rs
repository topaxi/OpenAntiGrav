//! Wipeout HD's engine flare: the per-team model, and the two groups its own
//! node tree splits it into.
//!
//! **HD's flare is a model, not a sprite.** Pulse and Pure name one texture -
//! `grabbedEngineFlare128x64x8.mip` - and draw six camera-facing vertices with
//! it. HD carries no such name, which is why every HD load report used to say
//! "the flare falls back to a procedural glow". What it carries instead is
//! `Data\Ships\<Team>\engineflare.vex` and the `.rcsmodel` beside it, on all
//! fourteen craft: 961 to 2,141 triangles of authored flame geometry, every
//! one of them through the same shared material,
//! `data/materials/ships/engines/flame_test.rcsmaterial`, whose factor pair is
//! `SrcAlpha`/`One` - additive, the same equation the ribbon's material names.
//!
//! **And the boost plume is a subtree of it.** A sweep for a `shipboost.vex`
//! equivalent on the PS3 disc finds nothing, which read as "HD has no boost
//! plume" until the node tree was walked: `root` carries exactly two
//! `Transform` children, `EF_Main` and `EF_Boost`, five shapes each. The plume
//! is not a file there, it is a group. See
//! [`oag_title::flare::Authored`] for the tree and
//! `docs/rendering/trail-ribbon.md` for the evidence.

use super::*;

/// What one craft's `engineflare` pair yields: the always-on flame and the
/// boost group, each already at the nozzle.
#[derive(Debug, Default)]
pub(super) struct Flare {
    /// `EF_Main` - drawn for as long as the craft is in the race.
    pub always: Option<Model>,
    /// `EF_Boost` - this engine's boost gate is what reveals it; see
    /// [`per_team`]'s report line.
    pub boost: Option<Model>,
    /// The five spike shapes, each split out of its group so it can take its
    /// own flicker scale; see [`Spike`].
    pub spikes: Vec<Spike>,
    /// Where `EF_Main` sits in the hull's model space: the point its shapes
    /// are baked at and the group's length and cross-section scale about.
    pub always_origin: Option<Vec3>,
    /// The same for `EF_Boost`.
    pub boost_origin: Option<Vec3>,
}

/// One spike shape of the flare: a part of its own, and the group it left.
///
/// `EngineFlare_PlaceShapes` draws a fresh `Spikes Random Scale` factor for
/// each of these every frame and scales the shape uniformly by it, about the
/// nozzle, on top of the scale its group would have given it. The group
/// models ([`Flare::always`], [`Flare::boost`]) no longer carry them.
#[derive(Debug, Clone)]
pub struct Spike {
    /// The geometry of this one shape, at the nozzle.
    pub model: Model,
    /// Whether it hung under `EF_Boost` (revealed and scaled by the boost
    /// blend) rather than `EF_Main`.
    pub boost: bool,
    /// Its index among the five, in the executable's order (`Spikes1` to
    /// `Spikes3`, then `Left`, `Right`): the stream the flicker is keyed on.
    pub index: u32,
    /// Where the shape's own node sits in the hull's model space, which is the
    /// point it is baked at and its flicker scale is about.
    pub origin: Vec3,
    /// What scales it; see [`Scale`].
    pub scale: Scale,
}

/// The law a [`Spike`] part is scaled by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    /// One of the five spikes the original binds by name
    /// (`EngineFlare_PlaceShapes` finds `ef_Spikes<N>Shape` and nothing else):
    /// its group's uniform spike scale times a fresh flicker draw.
    Flicker,
    /// A shape the original's lookup does not bind but still submits, at its
    /// node's own matrix: the hull's scale alone, no group scale, no flicker.
    /// Feisar Fury's `ef_SpikesShape<N>` are such shapes; see
    /// [`oag_title::flare::Authored::main_spikes_alt`].
    Hull,
    /// A `Joint_*` shape of `EF_Boost`: its length scaled by the boost blend
    /// about its own joint ([`oag_title::flare::Authored::boost_shapes`]).
    BoostLength,
}

/// Loads a team's authored flare and splits it into its two groups.
///
/// **Placed by baking each group's origin into its vertices**, rather than by a
/// draw-time offset. The shapes are authored about their group's origin and the
/// group nodes say where that is on the hull (`EF_Main` is an `Anim Transform`),
/// which is where the original draws the flare's shapes; the craft's
/// `Engine Flare` locator places a node the file lacks and 2048's container. Baking keeps
/// the draw path identical to the plume's, which already takes the craft's own
/// model matrix and nothing else.
///
/// **No locator, nothing drawn**, on the same rule the flare quad follows: a
/// flare at the hull's origin sits in the middle of the fuselage, and a
/// plausible wrong picture is worse than a reported absence.
pub(super) fn per_team(
    archives: &mut oag_assets::Archives,
    team: &str,
    ship_dir: &str,
    authored: &oag_title::flare::Authored,
    nozzle: Option<Vec3>,
    store: oag_gpu::formats::SceneStore,
    report: &mut Vec<String>,
) -> Flare {
    let name = ship_entry_name_for(ship_dir, team, authored.stem);
    let Ok(blob) = archives.read_name(&name) else {
        report.push(format!(
            "{name}: not in the archive set - no engine flare model for this team"
        ));
        return Flare::default();
    };
    let Some(sibling) = mesh::rcs::sibling_name(&name) else {
        report.push(format!(
            "{name}: names no .rcsmodel beside it - no engine flare model for this team"
        ));
        return Flare::default();
    };
    let Ok(geometry) = archives.read_name(&sibling) else {
        report.push(format!(
            "{sibling}: named beside {name} but not in the archive set - no engine \
             flare model for this team"
        ));
        return Flare::default();
    };
    // **2048's container is a different file under the same extension**, and
    // its flare is the same two-group tree with the same shape names - read
    // off all 72 `EngineFlare.vex` the Vita build ships - so only the build
    // and the group join differ. See [`psp2_flare`].
    let vita = mesh::rcs::psp2::is_psp2(&geometry);
    let built = if vita {
        mesh::rcs::psp2::build(&name, &geometry, None, &mut |path| {
            archives.read_name(path).ok()
        })
        .map(|(model, built)| (model, built.describe()))
    } else {
        mesh::rcs::build(
            &name,
            &blob,
            &geometry,
            &mut |path| archives.read_name(path).ok(),
            store,
            |c| c.mesh,
        )
        .map(|(model, built)| (model, built.describe()))
    };
    let (mut model, built) = match built {
        Ok(pair) => pair,
        Err(error) => {
            report.push(format!(
                "{name}: does not build ({error}) - no engine flare model for this team"
            ));
            return Flare::default();
        }
    };
    report.push(format!("{name}: {built}"));
    let Some(nozzle) = nozzle else {
        report.push(format!(
            "{name}: this craft authors no Engine Flare locator, so the flare model \
             has nowhere to hang and is not drawn"
        ));
        return Flare::default();
    };
    if vita {
        psp2_flare(&mut model, &geometry, &name, archives, report);
    } else {
        alpha_ramp(&mut model);
        shading(&mut model, &geometry, report);
        if authored.front_faces_only {
            front_faces_only(&mut model);
        }
    }
    // A main-spike slot takes the first spelling this file's node tree carries.
    let tree = if vita {
        Vec::new()
    } else {
        vex::nodes(&blob).unwrap_or_default()
    };
    let has_node = |wanted: &str| {
        tree.iter().any(|n| {
            n.name
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(wanted))
        })
    };
    let unbound = |slot: usize| {
        authored
            .main_spikes
            .get(slot)
            .is_some_and(|first| !has_node(first))
    };
    let boost_shapes: &[&str] = if vita { &[] } else { authored.boost_shapes };
    let spike_names: Vec<&str> = authored
        .main_spikes
        .iter()
        .enumerate()
        .map(|(slot, first)| match authored.main_spikes_alt.get(slot) {
            Some(alt) if unbound(slot) && has_node(alt) => *alt,
            _ => *first,
        })
        .chain(authored.boost_spikes.iter().copied())
        .chain(boost_shapes.iter().copied())
        .collect();
    let groups: Vec<&str> = [authored.always, authored.boost]
        .into_iter()
        .chain(spike_names.iter().copied())
        .collect();
    let split = if vita {
        mesh::groups::split_psp2(&model, &geometry, &blob, &groups)
    } else {
        mesh::groups::split(&model, &blob, &groups)
    };
    let parts = match split {
        Ok(parts) => parts,
        Err(error) => {
            report.push(format!(
                "{name}: its node tree will not walk ({error}) - no engine flare model \
                 for this team"
            ));
            return Flare::default();
        }
    };
    // **Every shape is placed by its own node, not by the `Engine Flare`
    // locator.** The `.vex` authors the model's origin: `EF_Main` is an `Anim
    // Transform` whose single key puts it at Harimau's (0, -0.178, -5.911) in the
    // hull's model space, and the three spikes hang one level lower at -0.052 on
    // z. The running game's draws put every flame shape's matrix translation
    // exactly there (hull-local, four captures on two boots, at rest and at
    // thrust; Feisar Fury's body matches its own node too), 0.54 units ahead of
    // the locator - inside the nozzle opening where the locator sits behind it.
    // **The `EF_Boost` shapes hang under `Joint_*` nodes** (up to 2.16 units off
    // on Triakis) and the original draws each at its own joint: Feisar Fury's
    // three boost draws sit at (+-0.804, 0.0732, -4.6293) and (0, 0.1688, -5.8044),
    // the authored translations of `Joint_BoostLeft`/`Right` and `Joint_Diamonds`
    // to four decimals. The two boost spikes share their joint's node rule, which
    // no frame read separately. A node the file does not carry and 2048's
    // container keep the locator.
    let origins: Vec<Vec3> = if vita {
        mesh::groups::psp2_origins(&geometry, &blob, &groups)
            .unwrap_or_default()
            .into_iter()
            .map(|origin| origin.unwrap_or(nozzle))
            .collect()
    } else {
        let nodes = &tree;
        let world = vex::world_transforms(&blob, nodes);
        groups
            .iter()
            .enumerate()
            .map(|(index, group)| {
                if index == 1 {
                    return nozzle;
                }
                nodes
                    .iter()
                    .position(|n| {
                        n.name
                            .as_deref()
                            .is_some_and(|name| name.eq_ignore_ascii_case(group))
                    })
                    .and_then(|i| world.get(i))
                    .map_or(nozzle, |m| Vec3::new(m[12], m[13], m[14]))
            })
            .collect()
    };
    let mut out = Flare::default();
    for (index, mut part) in parts.into_iter().enumerate() {
        if !vita {
            translate(&mut part.model, origins[index]);
        }
        let triangles = part.triangles();
        if index >= 2 {
            let spike = index as u32 - 2;
            let boost = spike as usize >= authored.main_spikes.len();
            let scale =
                if spike as usize >= authored.main_spikes.len() + authored.boost_spikes.len() {
                    Scale::BoostLength
                } else if unbound(spike as usize) {
                    Scale::Hull
                } else {
                    Scale::Flicker
                };
            if triangles == 0 {
                report.push(format!(
                    "{name}: authors no geometry for {} - that shape draws nothing",
                    part.group
                ));
            } else {
                out.spikes.push(Spike {
                    model: part.model,
                    boost,
                    index: spike,
                    origin: origins[index],
                    scale,
                });
            }
            continue;
        }
        let what = if index == 0 { "always" } else { "boost" };
        if triangles == 0 && index == 1 && !boost_shapes.is_empty() {
            report.push(format!(
                "{name}: {} carries no geometry of its own; its {} shapes are parts placed \
                 at their own joints",
                part.group,
                boost_shapes.len()
            ));
            continue;
        }
        if triangles == 0 {
            report.push(format!(
                "{name}: authors no geometry under {} - the {what} half of this \
                 craft's flare draws nothing",
                part.group
            ));
            continue;
        }
        report.push(format!(
            "{name}: {} - {triangles} triangle(s), {}",
            part.group,
            if index == 0 {
                "drawn additively at the Engine Flare locator for as long as the craft \
                 is racing"
                    .to_string()
            } else {
                // **The reveal is a scale, not a gate, and its threshold is
                // Pulse's own.** `EngineFlare_PlaceShapes` scales this
                // subtree's length by `blend * 2.0` with no visibility branch
                // at all; the blend snaps to 1.0 while the timer at `+0x12c`
                // is above `EngineFlare_BoostGate` = 0.2 - the PSP's
                // `BOOST_GATE` value exactly - and decays `* 0.8` per 120 Hz
                // substep after. `exhaust::hd::Flame` reproduces that; what
                // *arms* the timer (pads, rolls, the start boost) is still
                // unread, so the boost's duration is this project's.
                // Confidence 92 - see
                // docs/ghidra/functions/ps3-hdfury-eu/engine-trail.md.
                "grown out of the nozzle by the boost blend (exhaust::hd::Flame, \
                 snap at the recovered 0.2 gate, x0.8-per-substep collapse) - \
                 what arms the timer is unread, so the boost's duration is this \
                 project's"
                    .to_string()
            }
        ));
        if index == 0 {
            out.always = Some(part.model);
            out.always_origin = Some(origins[0]);
        } else {
            out.boost = Some(part.model);
            out.boost_origin = Some(origins[1]);
        }
    }
    out
}

/// What 2048's flare needs that its container does not say: the blend.
///
/// **A material with an HD namesake takes HD's pair; the one 2048 names itself
/// is additive, chosen, not measured.** 2048's own `2048_engine_additive` has
/// no HD namesake, so [`oag_rcs::rcsmodel::psp2::lineage_blend`] holds no row
/// and the ordinary route would draw it alpha-over. HD's flare material of the
/// same role, `flame_test`, is `SrcAlpha`/`One` and the 2048 name says
/// additive in words, so every draw goes into the blended list with that
/// pair. `flame_test` itself - still on the base package's `Detonator` flare
/// and its thirteen livery flares the v1.04 patch replaces - is inherited.
///
/// **Not reproduced: the flame's own fragment program.** HD's `flame_test`
/// shades with a rim term and a scrolling noise tap (see [`mesh::Flame`]);
/// 2048's equivalent is a Vita `.gxp` this build does not translate, so the
/// flare is the authored geometry textured with the material's first texture,
/// and says so in the report.
fn psp2_flare(
    model: &mut Model,
    geometry: &[u8],
    name: &str,
    archives: &mut oag_assets::Archives,
    report: &mut Vec<String>,
) {
    use oag_rcs::rcsmodel::{Factor, psp2};
    let parsed = psp2::parse(geometry).ok();
    let material = parsed
        .as_ref()
        .and_then(|m| m.materials.first().map(|m| m.name.clone()))
        .unwrap_or_default();
    let mut facing = false;
    if let Some(first) = parsed.as_ref().and_then(|m| m.materials.first())
        && let Some(gradient) = first
            .textures
            .iter()
            .find(|path| path.to_ascii_lowercase().contains("facing_gradient"))
        && let Some(flame) = mesh::Flame::from_psp2_material(first)
        && let Some(picture) = archives
            .read_name(gradient)
            .ok()
            .and_then(|blob| mesh::rcs::psp2::decode_shared(gradient, &blob))
    {
        model.pad_masks = vec![Some(picture); model.textures.len()];
        report.push(format!("{material}: {}", flame.describe()));
        model.flame = Some(flame);
        facing = true;
    }
    let (src, dst, source) = match psp2::lineage_blend::inherited(&material) {
        Some((src, dst)) => (src, dst, "inherited from HD's material of the same name"),
        None => (
            Factor::SrcAlpha,
            Factor::One,
            "chosen, not measured: the name is 2048's own and says additive",
        ),
    };
    let blend = mesh::rcs::blend_state(src, dst);
    let draws = std::mem::take(&mut model.draws)
        .into_iter()
        .chain(std::mem::take(&mut model.alpha_tested_draws))
        .chain(std::mem::take(&mut model.transparent_draws));
    for mut draw in draws {
        draw.blend_state = Some(blend);
        // The capture's draws of this material cull back faces (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`,
        // "The engine additive draws").
        draw.culled |= facing;
        model.transparent_draws.push(draw);
    }
    report.push(format!(
        "{name}: {material} drawn {src:?}/{dst:?} ({source}), textured, without the flame \
         program's rim and noise terms (Vita .gxp, unread)"
    ));
}

/// Reads the flame's own shader parameters off the material and hangs them on
/// the model.
///
/// **The material record carries the values, not the `.rcsmaterial`.** The
/// shader file declares that the program takes a `power1` and a `scale1`; what
/// they *are* is authored per model, in the table
/// [`oag_rcs::rcsmodel::material::parameters`] reads. Every craft on the
/// disc ships the same six, and they are read per craft anyway - a shared value
/// that is read is a fact about the data, and a shared value that is assumed is
/// a constant in disguise.
///
/// **A material short one of them leaves the model shaded the ordinary way**,
/// and the report says so: see [`mesh::Flame::from_material`] for why the set
/// is all-or-nothing.
fn shading(model: &mut Model, geometry: &[u8], report: &mut Vec<String>) {
    let Ok(parsed) = oag_rcs::rcsmodel::Model::parse(geometry) else {
        return;
    };
    let Some(material) = parsed.materials.first() else {
        return;
    };
    match mesh::Flame::from_material(material) {
        Some(flame) => {
            report.push(format!("{}: {}", material.name, flame.describe()));
            model.flame = Some(flame);
        }
        None => report.push(format!(
            "{}: declares {} parameter(s) and not the set the flame program reads, so \
             this flare is shaded the ordinary way - see oag_mesh::mesh::Flame",
            material.name,
            material.parameters.len()
        )),
    }
}

/// Moves the colour set's fourth byte from the sun-occlusion slot into the
/// vertex **alpha**, which is where this material's own program reads it.
///
/// **Read out of the microcode rather than guessed.** `flame_test`'s vertex
/// program declares four attributes, and the hashes name three of them
/// outright - `position`, `normal`, `Uv1`, and slot 3 is `VertexColour1`
/// (`0x7493d450` = `~crc32("VertexColour1")`, the preimage technique
/// `docs/ghidra/functions/ps3-hdfury-eu/renderer.md` used for `fogColour`).
/// It writes `o[TC2] = (world position .xyz, VertexColour1.w)`, and the
/// fragment program's last two instructions are
///
/// ```text
/// @0x16  MOV H0.w, f[TC2]        <- the vertex colour's own alpha
/// @0x22  MUL H0.w, H1, H0 END    <- times the rim term, and that is the output
/// ```
///
/// so the fourth byte **is** the flame's opacity ramp: 1.0 at the nozzle, 0.0
/// at the tip on every craft measured. `mesh/rcs.rs` puts it in
/// [`GpuVertex::sun_mask`] instead, which is the right reading for the circuit
/// materials it was measured on (`renderer.md`, "The sun is real and it is
/// masked") and the wrong one here - it gates a sun term this program does not
/// have, and leaves `mesh.wgsl`'s `texel.a * in.colour.a` multiplying by a
/// constant 1.0. Left there the flame draws at the texture's own alpha
/// everywhere and has no shape at all.
///
/// **Model-scoped, and only for a model whose program was read.** Nothing
/// else is remapped: this is not a change to what the colour set means in
/// general. The second such program is HD's absorb shell,
/// `hd_absorbinternal`, whose vertex block #1 writes `o[TC2].w =
/// VertexColour1.w * ShieldColour` and whose fragment block moves `f[TC2]` into
/// `H0.w` the same way - see [`super::absorb::shell`].
pub(super) fn alpha_ramp(model: &mut Model) {
    for vertex in &mut model.vertices {
        vertex.colour[3] = vertex.sun_mask;
        // Unmasked, which is `sun_mask`'s own default for a chunk with no
        // colour set - the value it would carry if the sun term were the only
        // reader. See `mesh.wgsl`.
        vertex.sun_mask = 1.0;
    }
}

/// Marks every draw of the flare back-face culled.
///
/// The original's flare draws carry no GPU cull (`cull_face` disabled) and
/// still show one side: the shapes' vertices and indices are rebuilt every
/// frame and only the camera-facing triangles are submitted. Drawing both
/// sides of an additive shell, as the authored material's state says, doubles
/// every layer and is what made the blob glitter. See
/// [`oag_title::flare::Authored::front_faces_only`].
fn front_faces_only(model: &mut Model) {
    for call in model
        .draws
        .iter_mut()
        .chain(&mut model.alpha_tested_draws)
        .chain(&mut model.transparent_draws)
    {
        call.culled = true;
    }
}

/// Moves every vertex by `offset`, and the bounds that are derived from them.
///
/// Both are needed: a draw call's `bounds` is what a frustum check culls by, so
/// leaving it behind would cull the flare against the hull's origin instead of
/// against the nozzle.
fn translate(model: &mut Model, offset: Vec3) {
    for vertex in &mut model.vertices {
        vertex.position = (Vec3::from_array(vertex.position) + offset).to_array();
    }
    for call in model
        .draws
        .iter_mut()
        .chain(&mut model.alpha_tested_draws)
        .chain(&mut model.transparent_draws)
    {
        call.bounds.centre = (Vec3::from_array(call.bounds.centre) + offset).to_array();
    }
    model.centre = (Vec3::from_array(model.centre) + offset).to_array();
}

/// `<ship_dir>\<Team>\<stem>.vex`, the way every other per-team model is
/// composed - see `oag_title::race::ShipPaths::hull_entry_name`.
fn ship_entry_name_for(ship_dir: &str, team: &str, stem: &str) -> String {
    oag_title::race::entry_name_in(ship_dir, team, stem)
}
