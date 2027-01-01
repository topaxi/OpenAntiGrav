//! The console converter as a library: [`convert`] writes a whole data folder, and
//! [`pack_model`] one pack of it, through a [`store::Store`].
//!
//! `pack_model`'s arguments are `n3ds-packer`'s, `<image>:<archive> <track.vex> <out.pack>`
//! and its flags: one circuit's road and scenery, through `oag-mesh`, written as `oag-console-pack` reads it. With `--hull` a craft, with
//! `--sky` the circuit's sky, with `--gantry <entry>` the start gantry the track's manifest
//! names, drawn by its own camera into the card the slot 8 quad shows (`gantry.rs`).
//!
//! Beside the pack goes `<out>` with a `.move` extension: the circuit's animated nodes and
//! texture transforms, and which of them each draw hangs on (`oag_console_pack::moving`).
//! With `--weapon` a weapon: a craft whose moving parts are left for the console to place.
//! A moving draw's vertices stay in its node's own space.

/// `println!`, silent while [`convert`] packs.
macro_rules! say {
    ($($line:tt)*) => {
        if !crate::quiet() {
            println!($($line)*);
        }
    };
}

use std::cell::Cell;
use std::collections::BTreeMap;

use anyhow::{Context as _, Result};
use oag_console_pack as pack;
use oag_console_pack::craft;
use oag_mesh::mesh::{self, DepthPoint, DrawCall, Model, Texels};
use oag_mesh::pvs::{DrawSections, TrackSets};
use oag_vex::vex;

/// The viewer's own camera and view test, for the counts.
#[path = "../../app/src/camera.rs"]
#[allow(dead_code)]
mod camera;
mod convert;
mod count;
/// The viewer's two eyes, for the counts.
#[path = "../../app/src/eyes.rs"]
#[allow(dead_code)]
mod eyes;
mod glow;
/// What `camera.rs` takes from the simulation's math.
mod math {
    pub use oag_core::math::{Mat4, Vec3, camera};
    pub use std::{vec, vec::Vec};
    /// `std` has the methods `camera.rs` calls.
    pub trait F32Ext {}
}
mod gantry;
mod light;
mod moving;
mod music;
mod pads;
mod progress;
mod psp;
mod pure_menu;
mod ripple;
mod shadows;
mod store;

pub use convert::{EVERYTHING, Request, convert, everything, official_mods, tuning_of};
pub use progress::{Listener, Stage, Step};
pub use store::{Folder, Store};

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

fn quiet() -> bool {
    QUIET.get()
}

/// A directional light for the few vertices the file leaves unlit. **Chosen**, for the
/// picture only.
const SUN: [f32; 3] = [0.35, 0.86, 0.37];

fn morton(x: usize, y: usize) -> usize {
    (x & 1) | (y & 1) << 1 | (x & 2) << 1 | (y & 2) << 2 | (x & 4) << 2 | (y & 4) << 3
}

/// RGBA8 to the PICA200's 8x8 tiles of 16-bit texels.
fn tile(width: usize, height: usize, rgba: &[u8], format: pack::PicaFormat) -> Vec<u8> {
    let mut out = vec![0; width * height * 2];
    for y in 0..height {
        for x in 0..width {
            let p = &rgba[(y * width + x) * 4..][..4];
            let [r, g, b, a] = [p[0], p[1], p[2], p[3]].map(u16::from);
            let texel = match format {
                pack::PicaFormat::Rgba4444 => {
                    (r >> 4) << 12 | (g >> 4) << 8 | (b >> 4) << 4 | a >> 4
                }
                pack::PicaFormat::Rgb565 => (r >> 3) << 11 | (g >> 2) << 5 | b >> 3,
            };
            let at = (y / 8 * (width / 8) + x / 8) * 64 + morton(x % 8, y % 8);
            out[at * 2..][..2].copy_from_slice(&texel.to_le_bytes());
        }
    }
    out
}

fn resize(width: usize, height: usize, rgba: &[u8], to: (usize, usize)) -> Vec<u8> {
    let mut out = Vec::with_capacity(to.0 * to.1 * 4);
    for y in 0..to.1 {
        for x in 0..to.0 {
            let at = (y * height / to.1) * width + x * width / to.0;
            out.extend_from_slice(&rgba[at * 4..][..4]);
        }
    }
    out
}

struct Texture {
    width: u16,
    height: u16,
    format: pack::PicaFormat,
    lod_code: f32,
    levels: Vec<Vec<u8>>,
    /// The same levels as RGBA8, for a section that tiles them its own way.
    rgba: Vec<Vec<u8>>,
}

#[derive(Default)]
struct Counts {
    resized: usize,
    refused: usize,
    moved: usize,
    scrolling: usize,
    split: usize,
    rgba8_bytes: usize,
}

fn texture(model: &Model, slot: usize, counts: &mut Counts) -> Option<Texture> {
    let source = model.textures.get(slot)?.as_ref()?;
    let chain: Vec<&[u8]> = match &source.texels {
        Texels::Rgba8(base) => vec![base],
        Texels::Chain(levels) | Texels::Authored(levels) => {
            levels.iter().map(Vec::as_slice).collect()
        }
        _ => {
            counts.refused += 1;
            return None;
        }
    };
    let (width, height) = (source.width as usize, source.height as usize);
    counts.rgba8_bytes += chain[0].len();
    let fit = |side: usize| side.next_power_of_two().clamp(8, 1024);
    let size = (fit(width), fit(height));
    let format = if chain[0].as_chunks::<4>().0.iter().all(|p| p[3] == 255) {
        pack::PicaFormat::Rgb565
    } else {
        pack::PicaFormat::Rgba4444
    };
    let mut levels = Vec::new();
    let mut rgba = Vec::new();
    if size == (width, height) {
        for (level, bytes) in chain.iter().enumerate() {
            let (w, h) = (width >> level, height >> level);
            if w < 8 || h < 8 || bytes.len() < w * h * 4 {
                break;
            }
            levels.push(tile(w, h, bytes, format));
            rgba.push(bytes[..w * h * 4].to_vec());
        }
    } else {
        counts.resized += 1;
        let base = resize(width, height, chain[0], size);
        levels.push(tile(size.0, size.1, &base, format));
        rgba.push(base);
    }
    Some(Texture {
        width: size.0 as u16,
        height: size.1 as u16,
        format,
        lod_code: source.lod_code,
        levels,
        rgba,
    })
}

/// An open archive set reused across multiple [`pack_model_with`] calls.
pub(crate) struct PackSource<'a> {
    pub(crate) archives: &'a mut oag_assets::Archives,
    pub(crate) title: &'static oag_title::Title,
}

/// Pre-read circuit blob, unstripped road model, and loaded adverts shared across
/// `circuit.pack`, `sky.pack`, `gantry.pack`, and `advert*.pack`.
pub(crate) struct CircuitCache {
    pub(crate) blob: Vec<u8>,
    pub(crate) road: Model,
    pub(crate) adverts: Vec<oag_raceplay::adverts::Card>,
}

impl CircuitCache {
    pub(crate) fn load(source: &mut PackSource<'_>, entry: &str) -> Result<Self> {
        let blob = source.archives.read_name(entry)?;
        let road = mesh::build_with_textures(entry, &blob, None)?;
        let was = QUIET.replace(true);
        let adverts = if source.title.adverts.is_some() {
            gantry::adverts_on(source.archives, source.title, entry, &road)
        } else {
            Ok(Vec::new())
        };
        QUIET.set(was);
        Ok(Self {
            blob,
            road,
            adverts: adverts?,
        })
    }
}

pub fn pack_model(args: &[String], store: &dyn Store) -> Result<()> {
    let spec = args.first().map(String::as_str).unwrap_or_default();
    if let Some((image, _)) = spec.rsplit_once(':')
        && image.len() >= 2
        && let Ok(mut opened) = oag_source::title::open_source(image, Vec::new(), Vec::new())
    {
        let mut source = PackSource {
            archives: &mut opened.archives,
            title: opened.title,
        };
        return pack_model_with(args, store, Some(&mut source), None);
    }
    pack_model_with(args, store, None, None)
}

pub(crate) fn pack_model_with(
    args: &[String],
    store: &dyn Store,
    mut source: Option<&mut PackSource<'_>>,
    circuit_cache: Option<&CircuitCache>,
) -> Result<()> {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let after = |flag: &str| args.iter().skip_while(|a| *a != flag).nth(1).cloned();
    let usage = "usage: n3ds-packer <image>:<archive> <track.vex> <out.pack> [--psp] [--hull]";
    let [spec, name, out, ..] = args else {
        anyhow::bail!(usage);
    };
    let (spec, name, out) = (spec.clone(), name.clone(), out.clone());
    let for_psp = has("--psp");
    // `--hull`: a craft's model, which has no visibility sets and no camera path.
    let weapon = has("--weapon");
    // A weapon is a hull whose parts move: its vertices stay in their node's space and the
    // nodes go into the `.move` file beside the pack.
    let glowing = has("--glow");
    // `--plume`: a craft's boost plume, added over the picture, its texture track beside it
    // in the `.move` file.
    let plume = has("--plume");
    let hull = weapon || glowing || plume || has("--hull");
    let sky = has("--sky");
    let board = after("--gantry");
    let read_entry = |source: &mut Option<&mut PackSource<'_>>, entry: &str| -> Result<Vec<u8>> {
        if let Some(src) = source.as_deref_mut() {
            Ok(src.archives.read_name(entry)?)
        } else {
            mesh::read_blob(&spec, entry)
        }
    };
    let owned_blob;
    let blob: &[u8] = if let Some(cache) = circuit_cache {
        &cache.blob
    } else {
        owned_blob = read_entry(&mut source, &name)?;
        &owned_blob
    };
    // `--advert <slot>`: that slot's advert model, packed as the gantry's is.
    let advert = after("--advert");
    let gantry = match (&board, &advert) {
        (Some(board), _) => Some(match (source.as_deref_mut(), circuit_cache) {
            (Some(src), Some(cache)) => {
                gantry::load_on(src.archives, src.title, &cache.road, board)?
            }
            (Some(src), None) => {
                let road = mesh::build_with_textures(&name, blob, None)?;
                gantry::load_on(src.archives, src.title, &road, board)?
            }
            (None, _) => gantry::load(&spec, blob, &name, board)?,
        }),
        (None, Some(slot)) => {
            let slot: u32 = slot.parse().context("--advert takes a billboard slot")?;
            let card_gantry = if let Some(cache) = circuit_cache {
                let card = cache
                    .adverts
                    .iter()
                    .find(|card| card.slot == slot)
                    .with_context(|| format!("billboard slot {slot} has no advert"))?;
                gantry::Gantry::advert_ref(card)
            } else {
                let cards = match source.as_deref_mut() {
                    Some(src) => {
                        let road = mesh::build_with_textures(&name, blob, None)?;
                        gantry::adverts_on(src.archives, src.title, &name, &road)?
                    }
                    None => gantry::adverts(&spec, &name, blob)?,
                };
                let card = cards
                    .into_iter()
                    .find(|card| card.slot == slot)
                    .with_context(|| format!("billboard slot {slot} has no advert"))?;
                gantry::Gantry::advert(card)
            };
            Some(card_gantry)
        }
        (None, None) => None,
    };
    // Build the road once when there is no cache so adverts_on and model construction share it.
    let need_circuit_model = !hull && !sky && gantry.is_none();
    let built_road = if need_circuit_model && circuit_cache.is_none() {
        Some(mesh::build_with_textures(&name, blob, None)?)
    } else {
        None
    };
    let owned_adverts = if need_circuit_model && circuit_cache.is_none() {
        match source.as_deref_mut() {
            Some(src) => gantry::adverts_on(
                src.archives,
                src.title,
                &name,
                built_road.as_ref().expect("just built"),
            )?,
            None => gantry::adverts(&spec, &name, blob)?,
        }
    } else {
        Vec::new()
    };
    let adverts: &[oag_raceplay::adverts::Card] = match (need_circuit_model, circuit_cache) {
        (true, Some(cache)) => &cache.adverts,
        (true, None) => &owned_adverts,
        (false, _) => &[],
    };
    // The slots whose quads a card is drawn for: the gantry's, and each advert that loaded.
    let served: Vec<u32> = adverts.iter().map(|card| card.slot).chain([8]).collect();
    let mut model = if let Some(gantry) = &gantry {
        gantry.model.clone()
    } else if sky {
        let mut model = mesh::build_sky(&name, blob, None)?;
        let mut report = Vec::new();
        mesh::unlit_sky(&mut model, &mut report);
        report.iter().for_each(|line| say!("{line}"));
        model
    } else {
        let mut model = match (built_road, circuit_cache) {
            (Some(road), _) => road,
            (None, Some(cache)) if !hull => cache.road.clone(),
            _ => mesh::build_with_textures(&name, blob, None)?,
        };
        // A billboard slot's placeholder art is never shown by any version. A served slot's
        // quads sample its card, top row first as the original samples it.
        let stripped = oag_mesh::gantry::strip_unserved_slot_placeholders(&mut model, &served);
        let flipped = oag_mesh::gantry::flip_served_placeholder_v(&mut model, &served);
        say!("{stripped} advert draw(s) left out, {flipped} card vertices flipped");
        if !hull {
            match source.as_deref_mut() {
                Some(src) => {
                    shadows::apply_with(&mut model, src.title, src.archives.layout.platform, blob)?
                }
                None => shadows::apply(&mut model, &spec, blob)?,
            }
        }
        model
    };
    let (overlay, overlay_textures) = match glowing {
        true => {
            let (overlay, textures) = match source.as_deref_mut() {
                Some(src) => glow::Glow::load_with(src.archives, src.title, blob, &model)?,
                None => glow::Glow::load(&spec, blob, &model)?,
            };
            (Some(overlay), textures)
        }
        false => (None, Vec::new()),
    };
    // `--paint <entry>`: the skin a mode forces over a craft, on its hull's texture slots.
    if let Some(skin) = after("--paint") {
        let data = read_entry(&mut source, &skin)?;
        let painted =
            n3ds_drive::field::paint_hull(&mut model, &data, &skin).map_err(anyhow::Error::msg)?;
        anyhow::ensure!(painted > 0, "{skin} names no texture slot of {name}");
        say!("{painted} texture slot(s) repainted from {skin}");
    }
    // `--seat <race hull>`: a front-end hull's flaps, carried through the race hull's hinges.
    if let Some(race) = after("--seat") {
        let race_model = mesh::build(&race, &read_entry(&mut source, &race)?)?;
        let sides = model.seat_flaps_on(&race_model);
        say!("{sides} airbrake flap(s) seated");
    }
    // `--far`: a craft as its coarse tier, with the authored switch beside it in a `.lod`
    // file (position, then distance). Draws under no `LodGroup` are in both.
    let far = has("--far");
    if far {
        let groups = model.lod_groups.clone();
        let position = groups.position(0).context("no LodGroup")?;
        let distance = *groups.distances(0).first().context("no switch distance")?;
        let bytes: Vec<u8> = position
            .iter()
            .chain([&distance])
            .flat_map(|v| v.to_le_bytes())
            .collect();
        store.write(&std::path::Path::new(&out).with_extension("lod"), &bytes)?;
        say!("{} LodGroups, switch at {distance}", groups.len());
        model.lod_groups = Default::default();
        for list in [
            &mut model.draws,
            &mut model.alpha_tested_draws,
            &mut model.transparent_draws,
        ] {
            list.retain(|draw| groups.member_of(draw).is_none_or(|(_, child)| child > 0));
        }
    } else {
        model.keep_nearest();
    }
    let lights = if hull || sky || gantry.is_some() {
        None
    } else {
        light::Lights::of(&blob, &mut model)?
    };
    // A hull's sidecar: its normals, and the draws each airbrake flap is made of.
    let mut normals: Vec<u8> = Vec::new();
    let mut flaps = [craft::Flap::default(), craft::Flap::default()];
    for (flap, out) in model.airbrakes.iter().zip(&mut flaps) {
        if let Some(flap) = flap {
            out.hinge = flap.hinge.to_cols_array();
        }
    }
    let reach = if sky {
        let furthest = model
            .vertices
            .iter()
            .map(|v| v.position.iter().map(|c| c * c).sum::<f32>())
            .fold(0.0, f32::max)
            .sqrt();
        pack::SKY_REACH / furthest.max(1e-3)
    } else {
        1.0
    };

    let mut counts = Counts::default();
    let moved = model.sample_anim_nodes(0.0);
    let mut materials: Vec<pack::Material> = Vec::new();
    let mut textures: Vec<Texture> = overlay_textures;
    let mut slots: BTreeMap<usize, u16> = BTreeMap::new();
    let mut draws = Vec::new();
    let mut geometry: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut hung: Vec<(u16, u16)> = Vec::new();
    // The textures a card stands in for, on a circuit, and the slot whose card it is.
    let cards: BTreeMap<usize, u16> = oag_mesh::gantry::placeholder_texture_slots(&model)
        .into_iter()
        .filter(|&(_, number)| served.contains(&number) && gantry.is_none() && !hull && !sky)
        .map(|(texture, number)| (texture, gantry::shared_slot(adverts, number) as u16))
        .collect();
    let mut on_card: Vec<(u16, u16)> = Vec::new();
    // Each pack draw's name in a board's hidden sets.
    let mut keys: Vec<u32> = Vec::new();
    let mut queue: Vec<oag_console_pack::moving::Queue> = Vec::new();
    let mut surfaces: BTreeMap<String, usize> = BTreeMap::new();

    let circuit = !(hull || sky || gantry.is_some());
    let sets = if circuit {
        TrackSets::load(&blob).map_err(anyhow::Error::msg)?
    } else {
        None
    };
    let placed = match &sets {
        Some(sets) => {
            let nodes = vex::nodes(&blob)?;
            let governing = oag_vex::pvs::governing_sections(&blob, &nodes)?;
            let (sections, placement) = DrawSections::place(&model, &governing, sets.pvs());
            say!(
                "visibility: {} sections, {} draws placed, {} always drawn, {} swap pairs",
                sets.pvs().len(),
                placement.placed,
                placement.unplaced,
                sets.swaps().pair_count()
            );
            Some(sections)
        }
        None => None,
    };

    // The pads stand in no section: they go in behind the circuit's own draws, after
    // those have their sections.
    let own = [
        model.draws.len(),
        model.alpha_tested_draws.len(),
        model.transparent_draws.len(),
    ];
    let (weapon_pads, bases) = if circuit {
        pads::append(&mut model, &name, &blob)?
    } else {
        Default::default()
    };
    let mut road = if circuit && has("--ripple") {
        ripple::Road::of(&blob, bases)
    } else {
        ripple::Road::default()
    };
    // Each pack draw of a weapon pad, and which pad.
    let mut pad_draws: Vec<(u16, u16)> = Vec::new();

    // `--shine`: the extra pass's draws, behind the model's own blended ones. They read the
    // vertices they share through the hull's normals.
    let shine_from = model.transparent_draws.len();
    if has("--shine") {
        anyhow::ensure!(hull, "--shine needs the normals a hull or a weapon keeps");
        let mut shine = std::mem::take(&mut model.shine_draws);
        // A hull's pass weighted by its own texture's alpha needs a second texture, which this
        // pack has no place for; a cup's is drawn unweighted.
        if !weapon {
            let all = shine.len();
            shine.retain(|draw| !mesh::shine_pass::is_masked(&model, draw));
            if shine.len() < all {
                say!("  {} weighted gloss draw(s) left out", all - shine.len());
            }
        }
        model.transparent_draws.extend(shine);
    }

    let lists = [
        (
            pack::List::Opaque,
            &model.draws,
            placed.as_ref().map(|v| &v.opaque),
        ),
        (
            pack::List::Cutout,
            &model.alpha_tested_draws,
            placed.as_ref().map(|v| &v.alpha_tested),
        ),
        (
            pack::List::Transparent,
            &model.transparent_draws,
            placed.as_ref().map(|v| &v.transparent),
        ),
    ];
    for ((list, calls, masks), own) in lists.into_iter().zip(own) {
        for (at, call) in calls.iter().enumerate() {
            let masks = masks.filter(|_| at < own);
            let in_sections = masks.map_or(u64::MAX, |masks| DrawSections::at(masks, at));
            let call: &DrawCall = call;
            if overlay
                .as_ref()
                .is_some_and(|overlay| !overlay.covers(model.indices[call.range.start as usize]))
            {
                continue;
            }
            let look = call
                .look
                .index
                .checked_sub(1)
                .and_then(|at| model.looks.get(usize::from(at)));
            let surface = look.map_or_else(
                || "Lit".to_owned(),
                |look| {
                    let debug = format!("{:?}", look.surface);
                    debug
                        .split([' ', '(', '{'])
                        .next()
                        .unwrap_or_default()
                        .to_owned()
                },
            );
            *surfaces.entry(format!("{list:?} {surface}")).or_default() += 1;
            let glow = look.map_or(0.0, |look| match look.glow {
                mesh::material::Glow::Constant(value) => value,
                _ => 0.0,
            });
            let shine = list == pack::List::Transparent && at >= shine_from;
            let material = pack::Material {
                surface: match surface.as_str() {
                    _ if shine => pack::Surface::Environment,
                    "Lit" => pack::Surface::Lit,
                    "Water" => pack::Surface::Water,
                    _ => pack::Surface::Other,
                },
                blend: match call.blend {
                    _ if shine => pack::Blend::Additive,
                    Some(vex::BlendClass::Additive) => pack::Blend::Additive,
                    Some(vex::BlendClass::AlphaOver) => pack::Blend::Alpha,
                    _ => pack::Blend::Opaque,
                },
                // A cutout's own authored test reference, half a step above it because
                // both consoles truncate to a byte and keep what is greater
                // (`docs/formats/vex.md`, "A batch's own attributes decide its pipeline");
                // half where the file names none.
                alpha_ref: match (list, call.alpha_test_ref) {
                    (pack::List::Cutout, Some(r)) => r + 0.5 / 255.0,
                    (pack::List::Cutout, None) => 0.5,
                    _ => 0.0,
                },
                glow,
            };
            let material = match overlay {
                // Added whole over the hull it covers.
                Some(_) => pack::Material {
                    surface: pack::Surface::Other,
                    blend: pack::Blend::Additive,
                    alpha_ref: 0.0,
                    glow: 0.0,
                },
                None if plume => pack::Material {
                    surface: pack::Surface::Other,
                    blend: pack::Blend::Additive,
                    alpha_ref: 0.0,
                    glow: 0.0,
                },
                None => material,
            };
            let material = materials
                .iter()
                .position(|m| *m == material)
                .unwrap_or_else(|| {
                    materials.push(material);
                    materials.len() - 1
                });

            let slot = call.texture.filter(|_| overlay.is_none()).and_then(|slot| {
                if let Some(&at) = slots.get(&slot) {
                    return Some(at);
                }
                let made = texture(&model, slot, &mut counts)?;
                textures.push(made);
                let at = (textures.len() - 1) as u16;
                slots.insert(slot, at);
                Some(at)
            });
            // The absorb's; the LeachBeam's stands after it.
            let slot = overlay.as_ref().map(|_| 0).or(slot);

            // One draw's vertices, renumbered from zero; a draw too long for 16-bit indices
            // is split.
            let indices = &model.indices[call.range.start as usize..call.range.end as usize];
            // What the draw hangs on: one node and one transform for all of it.
            let of = |index: &u32| {
                let v = &model.vertices[*index as usize];
                (v.xform as u16, v.anim as u16)
            };
            let (node, track) = indices.first().map_or((0, 0), of);
            anyhow::ensure!(
                indices.iter().all(|i| of(i) == (node, track)),
                "a draw hangs on more than one node or transform"
            );
            let mut local: BTreeMap<u32, u16> = BTreeMap::new();
            let mut vertices = Vec::new();
            let mut list_indices: Vec<u8> = Vec::new();
            // Vertices that pack to the same bytes (and the same normal) are one vertex.
            let mut same: BTreeMap<([u8; pack::PICA_VERTEX + 4], u32), u16> = BTreeMap::new();
            let mut flush = |vertices: &mut Vec<u8>, list_indices: &mut Vec<u8>| {
                if list_indices.is_empty() {
                    return;
                }
                // The bounds of the vertices as packed: a node placed at time zero may
                // stand elsewhere than its draw's own bounds.
                let (centre, radius) = sphere(vertices);
                draws.push(pack::Draw {
                    list,
                    culled: call.culled,
                    writes_depth: !plume && (list != pack::List::Transparent || call.writes_depth),
                    material: material as u16,
                    texture: slot.unwrap_or(pack::NO_TEXTURE),
                    centre,
                    radius,
                    vertices: (vertices.len() / pack::PICA_VERTEX) as u32,
                    indices: (list_indices.len() / 2) as u32,
                    sections: in_sections,
                });
                geometry.push((std::mem::take(vertices), std::mem::take(list_indices)));
                if let Some(&card) = call.texture.and_then(|slot| cards.get(&slot)) {
                    on_card.push((hung.len() as u16, card));
                }
                hung.push((node, track));
                if let Some(pad) = weapon_pads.of(indices[0]) {
                    pad_draws.push((hung.len() as u16 - 1, pad));
                }
                for (flap, out) in model.airbrakes.iter().zip(&mut flaps) {
                    let swings = flap
                        .as_ref()
                        .is_some_and(|flap| flap.vertices.contains(&indices[0]));
                    if hull && swings {
                        out.draws.push(hung.len() as u16 - 1);
                    }
                }
                keys.push(call.range.start);
                queue.push(oag_console_pack::moving::Queue {
                    layer: call.layer,
                    depth_point: call.depth_point.and_then(|point| match point {
                        DepthPoint::ViewDepth(at) => Some(at),
                        DepthPoint::EyeDistance(_) => None,
                    }),
                });
            };
            for triangle in indices.as_chunks::<3>().0 {
                if local.len() + 3 > usize::from(u16::MAX) {
                    counts.split += 1;
                    road.draw_written(vertices.len() / pack::PICA_VERTEX);
                    flush(&mut vertices, &mut list_indices);
                    local.clear();
                    same.clear();
                }
                for &index in triangle {
                    let at = *local.entry(index).or_insert_with(|| {
                        let v = &model.vertices[index as usize];
                        // A craft or a sky stands as it is at time zero.
                        let mut position = v.position;
                        if let Some(matrix) =
                            v.xform.checked_sub(1).and_then(|n| moved.get(n as usize))
                        {
                            counts.moved += 1;
                            if (hull && !weapon) || sky {
                                position = vex::transform_point(matrix, position);
                            }
                        }
                        counts.scrolling += usize::from(v.anim != 0);
                        // A part that stands off its rest turns its normal with it.
                        let turned = match v
                            .xform
                            .checked_sub(1)
                            .filter(|_| !weapon)
                            .and_then(|n| moved.get(n as usize))
                        {
                            Some(m) => {
                                let at = |p| vex::transform_point(m, p);
                                let (to, from) = (at(v.normal), at([0.0; 3]));
                                [to[0] - from[0], to[1] - from[1], to[2] - from[2]]
                            }
                            None => v.normal,
                        };
                        let mut normal = [0; 4];
                        let mut colour = v.colour;
                        let mut light = 1.0;
                        let mut texcoord = v.texcoord;
                        if let Some(overlay) = &overlay {
                            colour = [1.0; 4];
                            texcoord = overlay.texcoord(position);
                        } else if hull {
                            let length = turned.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-6);
                            let [x, y, z] =
                                turned.map(|c| (c / length * 127.0).round() as i8 as u8);
                            normal = [x, y, z, if v.lit > 0.5 { 127 } else { 0 }];
                        } else if let Some(lights) =
                            lights.as_ref().filter(|_| v.lit == light::MARKED)
                        {
                            let [r, g, b] = lights.colour(turned);
                            colour = [r, g, b, colour[3]];
                        } else if v.lit > 0.5 {
                            let n = v.normal;
                            light = 0.45
                                + 0.55 * (n[0] * SUN[0] + n[1] * SUN[1] + n[2] * SUN[2]).max(0.0);
                        }
                        let mut key = [0; pack::PICA_VERTEX + 4];
                        let mut bytes = Vec::with_capacity(pack::PICA_VERTEX);
                        for value in position.map(|c| c * reach).into_iter().chain([
                            texcoord[0],
                            // The image's top row is stored first, which is `t = 1`.
                            1.0 - texcoord[1],
                        ]) {
                            bytes.extend_from_slice(&value.to_le_bytes());
                        }
                        let [r, g, b, a] = colour;
                        bytes.extend(
                            [r * light, g * light, b * light, a]
                                .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8),
                        );
                        key[..pack::PICA_VERTEX].copy_from_slice(&bytes);
                        key[pack::PICA_VERTEX..].copy_from_slice(&normal);
                        let mut new = false;
                        let packed = *same.entry((key, road.apart(index))).or_insert_with(|| {
                            new = true;
                            let next = (vertices.len() / pack::PICA_VERTEX) as u16;
                            vertices.extend_from_slice(&bytes);
                            if hull {
                                normals.extend(normal);
                            }
                            next
                        });
                        if new {
                            road.note(index, packed);
                        }
                        packed
                    });
                    list_indices.extend_from_slice(&at.to_le_bytes());
                }
            }
            road.draw_written(vertices.len() / pack::PICA_VERTEX);
            flush(&mut vertices, &mut list_indices);
        }
    }

    let path = if circuit {
        camera_path(&blob, sets.as_ref())?
    } else {
        Vec::new()
    };
    let built = pack::Pack {
        draws,
        materials,
        path,
        pica: pack::Pica {
            textures: textures
                .iter()
                .map(|t| pack::PicaTexture {
                    width: t.width,
                    height: t.height,
                    format: t.format,
                    levels: t.levels.iter().map(Vec::as_slice).collect(),
                })
                .collect(),
            geometry: geometry
                .iter()
                .map(|(vertices, indices)| pack::PicaGeometry { vertices, indices })
                .collect(),
        },
        psp: pack::Psp::default(),
    };
    let psp_blocks = for_psp.then(|| psp::Blocks::new(&textures, &geometry));
    let mut built = built;
    if let Some(blocks) = &psp_blocks {
        built.psp = blocks.section();
        built.pica = pack::Pica::default();
    }
    let bytes = pack::write(&built);
    pack::read(&bytes).map_err(|e| anyhow::anyhow!("the pack does not read back: {e}"))?;
    store.write(std::path::Path::new(&out), &bytes)?;
    if let Some(map) = road.sidecar() {
        store.write(&std::path::Path::new(&out).with_extension("ripple"), &map)?;
    }
    if hull {
        let out = std::path::Path::new(&out).with_extension("craft");
        let sidecar = craft::Craft {
            flaps,
            normals: &normals,
        };
        store.write(&out, &craft::write(&sidecar))?;
    }
    if weapon || plume || (!hull && !sky) {
        let hidden = gantry
            .as_ref()
            .map_or_else(Default::default, |g| g.hidden(&keys));
        let out = std::path::Path::new(&out);
        let card = moving::Card {
            view: gantry.as_ref().map(|g| g.view_projection),
            draws: on_card,
        };
        let draws = moving::Draws {
            hung,
            queue,
            pads: pad_draws,
        };
        let rig = lights.as_ref().map(light::Lights::rig);
        moving::write(&model, draws, hidden, card, rig, out, store)?;
    }
    if !quiet() && !hull && !sky && gantry.is_none() {
        count::report(&built);
    }
    if for_psp && !hull && !sky {
        // The PSP program's near plane, and the 3DS camera's.
        psp::clipping(&built, 4.0);
        psp::clipping(&built, 1.0);
    }

    let vertices: u32 = built.draws.iter().map(|d| d.vertices).sum();
    let indices: u32 = built.draws.iter().map(|d| d.indices).sum();
    let texture_bytes: usize = textures.iter().flat_map(|t| &t.levels).map(Vec::len).sum();
    say!("pack {} bytes", bytes.len());
    say!(
        "draws {}, vertices {vertices}, triangles {}, materials {}, path points {}",
        built.draws.len(),
        indices / 3,
        built.materials.len(),
        built.path.len()
    );
    say!(
        "textures {}: {texture_bytes} bytes packed (base levels {} bytes as RGBA8), {} resized, {} refused",
        textures.len(),
        counts.rgba8_bytes,
        counts.resized,
        counts.refused
    );
    say!(
        "vertex bytes {}, index bytes {}",
        vertices as usize * pack::PICA_VERTEX,
        indices * 2
    );
    say!(
        "vertices placed from an animated node {}, with a texture scroll {}, draws split {}",
        counts.moved,
        counts.scrolling,
        counts.split
    );
    for (surface, count) in surfaces {
        say!("surface {surface}: {count} draws");
    }
    Ok(())
}

/// The closed racing ring, lifted to the hover height, with each point's up taken from the
/// nearest spline point.
fn camera_path(blob: &[u8], sets: Option<&TrackSets>) -> Result<Vec<pack::PathPoint>> {
    let nodes = vex::nodes(blob)?;
    let node = oag_vex::track::find_node(blob, &nodes).context("no WO Track node")?;
    let payload = blob
        .get(node.payload())
        .context("the track payload is cut short")?;
    let ai = oag_vex::track::parse(payload).map_err(|e| anyhow::anyhow!("{e}"))?;
    let course = oag_race::course::Course::from_track(&ai, None)
        .context("the authored paths do not close into a lap")?;
    let points: Vec<_> = ai.paths.iter().flat_map(|path| &path.points).collect();
    (0..course.len())
        .map(|i| {
            let at = course.position(i).context("a ring point is missing")?;
            let distance = |p: &[f32; 3]| {
                (p[0] - at.x).powi(2) + (p[1] - at.y).powi(2) + (p[2] - at.z).powi(2)
            };
            let near = points
                .iter()
                .min_by(|a, b| distance(&a.lifted_pos()).total_cmp(&distance(&b.lifted_pos())))
                .context("the track has no spline")?;
            Ok(pack::PathPoint {
                position: at.to_array(),
                up: near.down.map(|v| -v),
                visible: sets.map_or(u64::MAX, |sets| sets.path_mask(at.to_array())),
            })
        })
        .collect()
}

/// A sphere about the middle of a draw's packed vertices.
fn sphere(vertices: &[u8]) -> ([f32; 3], f32) {
    let positions = || {
        vertices
            .as_chunks::<{ pack::PICA_VERTEX }>()
            .0
            .iter()
            .map(|v| {
                [0, 4, 8].map(|at| f32::from_le_bytes([v[at], v[at + 1], v[at + 2], v[at + 3]]))
            })
    };
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in positions() {
        for axis in 0..3 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    let centre = [0, 1, 2].map(|axis| (low[axis] + high[axis]) * 0.5);
    let radius = positions()
        .map(|p| (0..3).map(|a| (p[a] - centre[a]).powi(2)).sum::<f32>())
        .fold(0.0, f32::max)
        .sqrt();
    (centre, radius)
}
