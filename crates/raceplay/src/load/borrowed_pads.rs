//! A title's own speed and weapon pads on a custom track file, where the title keeps pad
//! geometry in the `.rcsmodel` beside the `.vex` (HD, 2048, Omega)
//! (`docs/formats/track-file.md`, "Pads per race mode").

use oag_assets::Archives;
use oag_mesh::mesh::rcs::psp2::circuit_pads::{HidePads, PadBar, PadTrigger};
use oag_mesh::mesh::{self, DrawCall, Model, slots};
use oag_vex::pads::{PadClass, PadVolume};
use oag_vex::vex;

use crate::foreign::art::{Extras, HOST_PAD_LIFT};

/// One kind of pad to borrow.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Speed,
    Weapon,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Speed => "speed",
            Self::Weapon => "weapon",
        }
    }
}

/// A donor circuit, read once.
struct Donor {
    entry: String,
    vex: Vec<u8>,
    /// The whole circuit's pads and nothing else, where its container is 2048's or Omega's.
    psp2: Option<Model>,
    geometry: Vec<u8>,
}

/// Puts `title`'s own pad art on the pads a track file declares, in `extras`. `false`, having
/// done nothing, where the title keeps pad geometry in the `.vex` and
/// [`crate::foreign::art::host_pads`] is the way.
///
/// A kind whose plates carry a picture (`authored`) stays the author's. A kind that cannot be
/// borrowed keeps what `extras` holds, and `report` says why.
pub(super) fn apply(
    extras: &mut Extras,
    authored: [bool; 2],
    volumes: [&[PadVolume]; 2],
    title: &'static oag_title::Title,
    archives: &mut Archives,
    report: &mut Vec<String>,
) -> bool {
    let entry = title.race.pad_donor.unwrap_or(title.race.track);
    let Ok(blob) = archives.read_name(entry) else {
        return false;
    };
    if !vex::geometry_is_external(&blob) {
        return false;
    }
    let donor = match read(entry, blob, archives, report) {
        Ok(donor) => donor,
        Err(why) => {
            report.push(format!("host pads: {entry}: {why}"));
            return true;
        }
    };
    let slots = [
        (Kind::Speed, &mut extras.pads),
        (Kind::Weapon, &mut extras.weapon_pads),
    ];
    for (((kind, slot), volumes), authored) in slots.into_iter().zip(volumes).zip(authored) {
        if authored || volumes.is_empty() {
            continue;
        }
        match borrow(&donor, kind, volumes, title, archives, report) {
            Ok(model) => {
                report.push(format!(
                    "host {} pads: {entry}'s own pad on each of the file's {} volume(s), \
                     {} triangle(s)",
                    kind.name(),
                    volumes.len(),
                    model.indices.len() / 3
                ));
                *slot = Some(model);
            }
            Err(why) => report.push(format!(
                "host {} pads: {entry}: {why}; only the track's own plates are drawn",
                kind.name()
            )),
        }
    }
    true
}

fn read(
    entry: &str,
    vex: Vec<u8>,
    archives: &mut Archives,
    report: &mut Vec<String>,
) -> Result<Donor, String> {
    let (geometry, _) = super::geometry::sibling_model(archives, entry, false, report);
    let geometry = geometry.ok_or("no .rcsmodel beside it")?;
    let psp2 = if mesh::rcs::psp2::is_psp2(&geometry) {
        let (model, built) = mesh::rcs::psp2::build_race_circuit(
            entry,
            &geometry,
            None,
            &mut crate::stages::reader(archives),
            oag_display::display::Water::Off,
            HidePads::AllButPads,
        )
        .map_err(|e| format!("{e:#}"))?;
        report.push(format!("host pads: {entry}: {}", built.describe()));
        Some(model)
    } else {
        None
    };
    Ok(Donor {
        entry: entry.to_string(),
        vex,
        psp2,
        geometry,
    })
}

/// The donor's first pad of `kind` (for weapon pads an offensive one, by name) stamped onto
/// each of `volumes`, every copy of a weapon pad with glow entries of its own.
fn borrow(
    donor: &Donor,
    kind: Kind,
    volumes: &[PadVolume],
    title: &'static oag_title::Title,
    archives: &mut Archives,
    report: &mut Vec<String>,
) -> Result<Model, String> {
    let nodes = vex::nodes(&donor.vex).map_err(|e| format!("{e}"))?;
    let classes = vex::classes_of(&donor.vex).map_err(|e| format!("{e}"))?;
    let class = match kind {
        Kind::Speed => classes.speedup_pad,
        Kind::Weapon => classes.weapon_pad,
    };
    let class = class.ok_or("its version names no such pad")?;
    let pads = oag_vex::pads::named_volumes(&donor.vex, &nodes, class);
    if pads.is_empty() {
        return Err("it authors none".to_string());
    }

    let built;
    let template = match &donor.psp2 {
        Some(model) => model,
        None => {
            let store = super::environment::scene_store(title, &donor.vex, false);
            let build = match kind {
                Kind::Speed => mesh::rcs::build_pads,
                Kind::Weapon => mesh::rcs::build_weapon_pads,
            };
            // Outside any upload scope: a classed copy reads its mask's texels.
            let (model, stats) = mesh::texture_offer::without_scope(|| {
                build(
                    &donor.entry,
                    &donor.vex,
                    &donor.geometry,
                    // Only the pads' own pictures and lightmaps: the build would otherwise
                    // decode every texture of the donor circuit.
                    &mut |path: &str| {
                        let lower = path.to_ascii_lowercase();
                        let wanted = !lower.ends_with(".gtf")
                            || ["speedup", "weaponup", "/lmaps/"]
                                .iter()
                                .any(|part| lower.contains(part));
                        wanted
                            .then(|| crate::stages::reader(archives)(path))
                            .flatten()
                    },
                    store,
                )
            })
            .map_err(|e| format!("{e:#}"))?;
            report.push(format!("host pads: {}: {}", donor.entry, stats.describe()));
            built = model;
            &built
        }
    };
    stamp(template, kind, &pads, volumes)
}

/// The donor pad a volume of `class` takes: the first one whose name says so (never an
/// elimination twin), else the first offensive one, else the first.
fn donor_pad(pads: &[(&str, PadVolume)], class: PadClass) -> usize {
    let named = |word: &str| {
        pads.iter().position(|(name, _)| {
            let name = name.to_ascii_lowercase();
            name.contains(word) && !name.contains("elim")
        })
    };
    let own = match class {
        PadClass::Defensive => named("defensive"),
        PadClass::Offensive | PadClass::Other => None,
    };
    own.or_else(|| named("offensive")).unwrap_or(0)
}

/// One donor pad cut out of the template: its draws and how it lies.
struct Cut<'a> {
    draws: Vec<(usize, &'a DrawCall)>,
    local: [f32; 16],
    rise_x: f32,
    rise_z: f32,
    floor: f32,
}

fn indices_of<'a>(template: &'a Model, draw: &DrawCall) -> &'a [u32] {
    template
        .indices
        .get(draw.range.start as usize..draw.range.end as usize)
        .unwrap_or_default()
}

fn entry_of(template: &Model, vertex: u32) -> u32 {
    template
        .vertices
        .get(vertex as usize)
        .map_or(0, |v| slots::material_index(v.slots))
}

/// Whose bars a glow entry draws; an elimination twin stands on the same spot.
fn bar_of(template: &Model, entry: u32) -> Option<&PadBar> {
    template
        .pad_bars
        .iter()
        .find(|bar| bar.slot == entry && entry != 0)
}

/// The draws of `template` that are the donor pad `(name, pad)`'s.
fn cut<'a>(template: &'a Model, (name, pad): (&str, &PadVolume)) -> Result<Cut<'a>, String> {
    let theirs = |draw: &DrawCall| {
        let indices = indices_of(template, draw);
        if indices.is_empty() {
            return false;
        }
        let mut middle = [0.0f32; 3];
        for &i in indices {
            let at = template.vertices[i as usize].position;
            middle = std::array::from_fn(|k| middle[k] + at[k] / indices.len() as f32);
        }
        pad.contains(middle)
            && bar_of(template, entry_of(template, indices[0]))
                .is_none_or(|bar| bar.shape.eq_ignore_ascii_case(name))
    };
    let lists = [
        &template.draws,
        &template.alpha_tested_draws,
        &template.transparent_draws,
    ];
    let draws: Vec<(usize, &DrawCall)> = lists
        .iter()
        .enumerate()
        .flat_map(|(list, draws)| draws.iter().map(move |d| (list, d)))
        .filter(|(_, d)| theirs(d))
        .collect();
    if draws.is_empty() {
        return Err(format!("no geometry of its own stands on pad {name}"));
    }
    let local = inverse(&pad.to_world).ok_or("its pad's frame does not invert")?;
    let (rise_x, rise_z, floor) = level(draws.iter().flat_map(|(_, d)| {
        indices_of(template, d)
            .iter()
            .map(|&i| vex::transform_point(&local, template.vertices[i as usize].position))
    }));
    Ok(Cut {
        draws,
        local,
        rise_x,
        rise_z,
        floor,
    })
}

/// The donor's pads copied into each of `volumes`' frames, each volume taking the donor pad of
/// its class.
fn stamp(
    template: &Model,
    kind: Kind,
    pads: &[(&str, PadVolume)],
    volumes: &[PadVolume],
) -> Result<Model, String> {
    let mut cuts = Vec::new();
    for volume in volumes {
        let (name, pad) = &pads[donor_pad(pads, volume.set.class)];
        cuts.push(cut(template, (name, pad))?);
    }
    // A weapon pad's bars are recoloured pad by pad, so each copy takes entries of its own,
    // the bars' consecutive; a speed pad's copies share the donor's.
    let entries_of = |cut: &Cut<'_>| {
        let mut entries: Vec<u32> = cut
            .draws
            .iter()
            .flat_map(|(_, d)| {
                indices_of(template, d)
                    .iter()
                    .map(|&i| entry_of(template, i))
            })
            .filter(|&e| e != 0)
            .collect();
        entries.sort_unstable();
        entries.dedup();
        entries
    };
    let per_copy = |entry: u32| {
        kind == Kind::Weapon && (bar_of(template, entry).is_some() || template.pad_bars.is_empty())
    };

    let mut model = template.clone();
    model.vertices.clear();
    model.indices.clear();
    model.draws.clear();
    model.alpha_tested_draws.clear();
    model.transparent_draws.clear();
    model.shine_draws.clear();
    model.node_vertex_ranges.clear();
    model.pad_bars.clear();
    model.materials.clear();
    let mut shared: Vec<(u32, u32)> = Vec::new();
    for &entry in cuts
        .iter()
        .flat_map(|c| entries_of(c))
        .collect::<Vec<_>>()
        .iter()
    {
        if !per_copy(entry)
            && shared.iter().all(|&(old, _)| old != entry)
            && let Some(material) = template.materials.get(entry as usize - 1)
        {
            model.materials.push(*material);
            shared.push((entry, model.materials.len() as u32));
        }
    }

    for (place, (volume, cut)) in volumes.iter().zip(&cuts).enumerate() {
        let mut to = volume.to_world;
        for k in 0..3 {
            to[12 + k] += to[4 + k] * HOST_PAD_LIFT;
        }
        let mut mapped = shared.clone();
        for entry in entries_of(cut).into_iter().filter(|&e| per_copy(e)) {
            let Some(material) = template.materials.get(entry as usize - 1) else {
                continue;
            };
            if model.materials.len() + 1 >= mesh::rcs::EMISSIVE_LIMIT {
                return Err("the glow table is full".to_string());
            }
            let mut material = *material;
            material.pad_bars = (volume.set.class != PadClass::Other
                || !template.pad_bars.is_empty())
            .then_some(volume.set.class);
            model.materials.push(material);
            let slot = model.materials.len() as u32;
            mapped.push((entry, slot));
            if let Some(bar) = bar_of(template, entry) {
                let at = u32::try_from(place).unwrap_or(0);
                model.pad_bars.push(PadBar {
                    slot,
                    shape: bar.shape.clone(),
                    centre: [
                        volume.to_world[12],
                        volume.to_world[13],
                        volume.to_world[14],
                    ],
                    trigger: Some(PadTrigger {
                        armed: at,
                        authored: at,
                    }),
                });
            }
        }
        let start = model.vertices.len() as u32;
        for &(list, draw) in &cut.draws {
            let indices = indices_of(template, draw);
            let first = indices.iter().copied().min().unwrap_or(0);
            let end = indices.iter().copied().max().map_or(0, |i| i + 1);
            let base = model.vertices.len() as u32;
            let index_base = model.indices.len() as u32;
            for i in first..end {
                let mut v = template.vertices[i as usize];
                let mut at = vex::transform_point(&cut.local, v.position);
                at[1] -= cut.rise_x * at[0] + cut.rise_z * at[2] + cut.floor;
                v.position = vex::transform_point(&to, at);
                v.normal =
                    vex::transform_direction(&to, vex::transform_direction(&cut.local, v.normal));
                v.xform = 0;
                let entry = slots::material_index(v.slots);
                if let Some(&(_, slot)) = mapped.iter().find(|(old, _)| *old == entry) {
                    v.slots = (v.slots & !(slots::MATERIAL_MASK << slots::MATERIAL_SHIFT))
                        | (slot << slots::MATERIAL_SHIFT);
                }
                model.vertices.push(v);
            }
            model
                .indices
                .extend(indices.iter().map(|&i| i - first + base));
            let mut copy = draw.clone();
            copy.range = index_base..model.indices.len() as u32;
            copy.look.vertices = base..model.vertices.len() as u32;
            copy.bounds = bounds_of(&model.vertices[base as usize..]);
            copy.node = None;
            copy.chunk = None;
            [
                &mut model.draws,
                &mut model.alpha_tested_draws,
                &mut model.transparent_draws,
            ][list]
                .push(copy);
        }
        if !template.node_vertex_ranges.is_empty() {
            model
                .node_vertex_ranges
                .push(start..model.vertices.len() as u32);
        }
    }
    keep_drawn_textures(&mut model);
    if kind == Kind::Weapon && !model.node_vertex_ranges.is_empty() {
        light_whole_face(&mut model, volumes);
    }
    model.mesh_count = volumes.len();
    let whole = bounds_of(&model.vertices);
    model.centre = whole.centre;
    model.radius = whole.radius;
    Ok(model)
}

/// Drops the donor's textures no kept draw names, so only the pad's own are uploaded.
fn keep_drawn_textures(model: &mut Model) {
    let drawn: Vec<bool> = (0..model.textures.len())
        .map(|slot| {
            [
                &model.draws,
                &model.alpha_tested_draws,
                &model.transparent_draws,
            ]
            .iter()
            .any(|draws| draws.iter().any(|d| d.texture == Some(slot)))
        })
        .collect();
    for slots in [
        &mut model.textures,
        &mut model.lightmaps,
        &mut model.pad_masks,
        &mut model.wave_maps,
        &mut model.fifth_maps,
        &mut model.sixth_maps,
    ] {
        for (slot, picture) in slots.iter_mut().enumerate() {
            if !drawn.get(slot).copied().unwrap_or(false) {
                *picture = None;
            }
        }
    }
}

/// How much of the glow colour the whole face of an HD classed pad takes, on top of the light
/// bars its `_ne` mask lights: chosen so that the pad reads as its class's colour.
const FACE_GLOW: u8 = 55;

/// HD tints nothing but the thin light bars its mask marks, so a classed copy gets a mask of its
/// own with a floor under the alpha: the whole face takes the class's cycle and goes dim with it.
fn light_whole_face(model: &mut Model, volumes: &[PadVolume]) {
    let each = model.draws.len() / volumes.len().max(1);
    let mut lit: Vec<(usize, usize)> = Vec::new();
    for (place, volume) in volumes.iter().enumerate() {
        if volume.set.class == PadClass::Other {
            continue;
        }
        for draw in place * each..(place + 1) * each {
            let Some(slot) = model.draws.get(draw).and_then(|d| d.texture) else {
                continue;
            };
            let known = lit.iter().find(|(from, _)| *from == slot);
            let to = match known {
                Some(&(_, to)) => Some(to),
                None => add_lit_slot(model, slot).inspect(|&to| lit.push((slot, to))),
            };
            if let Some(to) = to {
                model.draws[draw].texture = Some(to);
            }
        }
    }
}

/// A copy of texture slot `slot` whose mask lights the whole face, and its index.
fn add_lit_slot(model: &mut Model, slot: usize) -> Option<usize> {
    let mask = model.pad_masks.get(slot)?.clone()?;
    let mut texels = mask.to_rgba()?.into_owned();
    for texel in texels.as_chunks_mut::<4>().0 {
        texel[3] = texel[3].max(FACE_GLOW);
    }
    let lit = mesh::ModelTexture::rgba8(
        format!("{} (whole face)", mask.label),
        mask.width,
        mask.height,
        texels,
        None,
    );
    let to = model.textures.len();
    for slots in [
        &mut model.textures,
        &mut model.lightmaps,
        &mut model.wave_maps,
        &mut model.fifth_maps,
        &mut model.sixth_maps,
    ] {
        if !slots.is_empty() {
            slots.resize(to, None);
            let same = slots.get(slot).cloned().flatten();
            slots.push(same);
        }
    }
    model.pad_masks.resize(to, None);
    model.pad_masks.push(Some(std::sync::Arc::new(lit)));
    Some(to)
}

/// How the donor's pad lies in its own frame: the slope along x and z of the road it was cooked
/// onto, and its lowest point once that slope is taken out. A copy is stood flat on the volume.
fn level(points: impl Iterator<Item = [f32; 3]> + Clone) -> (f32, f32, f32) {
    let count = points.clone().count().max(1) as f32;
    let mean = points.clone().fold([0.0f32; 3], |m, p| {
        std::array::from_fn(|k| m[k] + p[k] / count)
    });
    let [mut xx, mut xz, mut zz, mut xy, mut zy] = [0.0f32; 5];
    for p in points.clone() {
        let [x, y, z] = std::array::from_fn(|k| p[k] - mean[k]);
        xx += x * x;
        xz += x * z;
        zz += z * z;
        xy += x * y;
        zy += z * y;
    }
    let determinant = xx * zz - xz * xz;
    let (a, c) = if determinant.abs() < 1e-6 {
        (0.0, 0.0)
    } else {
        (
            (xy * zz - zy * xz) / determinant,
            (zy * xx - xy * xz) / determinant,
        )
    };
    let floor = points
        .map(|p| p[1] - a * p[0] - c * p[2])
        .fold(f32::MAX, f32::min);
    (a, c, floor)
}

/// The sphere round `vertices`.
fn bounds_of(vertices: &[mesh::GpuVertex]) -> mesh::Bounds {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for v in vertices {
        for k in 0..3 {
            lo[k] = lo[k].min(v.position[k]);
            hi[k] = hi[k].max(v.position[k]);
        }
    }
    let centre: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
    let radius = vertices
        .iter()
        .map(|v| {
            (0..3)
                .map(|k| (v.position[k] - centre[k]).powi(2))
                .sum::<f32>()
                .sqrt()
        })
        .fold(0.0f32, f32::max);
    mesh::Bounds { centre, radius }
}

/// The inverse of a row-major, row-vector affine matrix.
fn inverse(m: &[f32; 16]) -> Option<[f32; 16]> {
    let at = |r: usize, c: usize| m[r * 4 + c];
    let cofactor = |r: usize, c: usize| {
        let (r0, r1) = ((r + 1) % 3, (r + 2) % 3);
        let (c0, c1) = ((c + 1) % 3, (c + 2) % 3);
        at(r0, c0) * at(r1, c1) - at(r0, c1) * at(r1, c0)
    };
    let determinant: f32 = (0..3).map(|c| at(0, c) * cofactor(0, c)).sum();
    if determinant.abs() < 1e-9 {
        return None;
    }
    let mut out = [0.0f32; 16];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 4 + c] = cofactor(c, r) / determinant;
        }
    }
    for c in 0..3 {
        out[12 + c] = -(0..3).map(|k| m[12 + k] * out[k * 4 + c]).sum::<f32>();
    }
    out[15] = 1.0;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banked_raised_pad_levels_to_the_ground() {
        let points = [
            [-6.0, 0.9, -6.0],
            [6.0, 3.9, -6.0],
            [-6.0, 0.9, 6.0],
            [6.0, 3.9, 6.0],
        ];
        let (a, c, floor) = level(points.into_iter());
        for p in points {
            assert!(
                (p[1] - a * p[0] - c * p[2] - floor).abs() < 1e-4,
                "{a} {c} {floor}"
            );
        }
    }

    #[test]
    fn each_class_takes_the_donor_pad_named_for_it() {
        let pad = |name: &'static str| {
            (
                name,
                PadVolume {
                    to_world: [0.0; 16],
                    min: [0.0; 3],
                    max: [0.0; 3],
                    set: Default::default(),
                    disabled: Default::default(),
                },
            )
        };
        let pads = [
            pad("elim_weapon_pad_defensive_1"),
            pad("weapon_pad_offensive_1"),
            pad("weapon_pad_defensive_1"),
        ];
        assert_eq!(donor_pad(&pads, PadClass::Offensive), 1);
        assert_eq!(donor_pad(&pads, PadClass::Other), 1);
        assert_eq!(donor_pad(&pads, PadClass::Defensive), 2);
        assert_eq!(donor_pad(&pads[..1], PadClass::Defensive), 0);
    }

    #[test]
    fn a_frames_inverse_brings_a_point_back() {
        let m = [
            0.0, 0.0, -2.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 10.0, -3.0, 4.0, 1.0,
        ];
        let p = [1.0, 2.0, 3.0];
        let back = vex::transform_point(
            &inverse(&m).expect("invertible"),
            vex::transform_point(&m, p),
        );
        assert!(
            back.iter().zip(p).all(|(a, b)| (a - b).abs() < 1e-5),
            "{back:?}"
        );
    }
}
