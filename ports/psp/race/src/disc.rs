//! The circuit as the disc holds it: `track.vex`'s batches handed to the GE where they lie,
//! with its palettised textures. Only the finest tier of each detail group, culled by the
//! authored visibility sections and the frustum, its animated nodes and texture scrolls
//! sampled by the engine's own code.

use alloc::vec::Vec;
use core::ffi::c_void;

use glam::{Mat4, Vec3};
use oag_console_pack as pack;
use oag_mesh::mesh::{
    AnimNode, LodGroups, REFERENCE_FOV_DEGREES, collect_anim_nodes, compose_anim_nodes_where,
};
use oag_mesh::pvs::TrackSets;
use oag_raceplay::craft_light::CraftLight;
use oag_vex::vex;
use psp::sys::{self, ClutPixelFormat, GuPrimitive, MipmapLevel, TexturePixelFormat, VertexType};

mod overlay;

use crate::bands::Bands;
use crate::scene::Weight;
use crate::{camera, gu, lighting};

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

/// A copy of `bytes` on 16 bytes, for the GE to read.
struct Aligned(Vec<Block>);

impl Aligned {
    fn new(bytes: &[u8]) -> Self {
        let mut blocks = vec![Block([0; 16]); bytes.len().div_ceil(16)];
        // SAFETY: the blocks hold at least `bytes.len()` bytes.
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), blocks.as_mut_ptr().cast(), bytes.len());
        }
        Self(blocks)
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: the blocks' own bytes.
        unsafe { core::slice::from_raw_parts(self.at(0), self.0.len() * 16) }
    }

    fn at(&self, offset: usize) -> *const u8 {
        // SAFETY: the callers stay inside what was copied.
        unsafe { self.0.as_ptr().cast::<u8>().add(offset) }
    }

    fn at_mut(&mut self, offset: usize) -> *mut u8 {
        // SAFETY: the callers stay inside what was copied.
        unsafe { self.0.as_mut_ptr().cast::<u8>().add(offset) }
    }
}

struct Texture {
    width: u16,
    height: u16,
    bits: u8,
    swizzled: bool,
    palette: Aligned,
    entries: usize,
    /// Each level's offset in `texels` and its row in pixels.
    levels: Vec<(usize, u16)>,
    texels: Aligned,
    /// Where a copy of `texels` lies in video memory.
    video: Option<*const u8>,
    lod_code: f32,
}

impl Texture {
    /// How much of a list [`set`] takes, in sixteen bytes each: three words and a flush a
    /// level, and thirteen more with the return.
    fn room(&self) -> usize {
        self.levels.len() + 4
    }

    /// Where the chip reads the level at `offset`.
    fn at(&self, offset: usize) -> *const u8 {
        match self.video {
            // SAFETY: the copy is as long as the texels.
            Some(copy) => unsafe { copy.add(offset) },
            None => self.texels.at(offset),
        }
    }

    /// Puts the texels a file stores row by row into the chip's blocks, as the original does at
    /// load (`docs/formats/psp-texture.md`). The chip takes one order for all of a texture's
    /// levels, so one level that has no blocks keeps the whole texture as it is.
    fn in_blocks(mut self) -> Self {
        let height = |level: usize| usize::from((self.height >> level).max(1));
        let sixteens = |row: u16| usize::from(row) * usize::from(self.bits) / 128;
        let has_blocks = (self.levels.iter().enumerate())
            .all(|(level, &(_, row))| crate::texels::has_blocks(sixteens(row), height(level)));
        if self.swizzled || !has_blocks {
            return self;
        }
        for (level, &(at, row)) in self.levels.iter().enumerate() {
            let row = sixteens(row);
            let texels = &mut self.texels.0[at / 16..][..row * height(level)];
            crate::texels::into_blocks(texels, row);
        }
        self.swizzled = true;
        self
    }
}

/// Where a craft's `LodGroup` sits in the model, and the authored distance past which its
/// coarse tier draws.
#[derive(Clone, Copy)]
pub struct Far {
    position: Vec3,
    distance: f32,
}

impl Far {
    /// The converter's `.lod` file: the position, then the distance.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let (four, _) = bytes.as_chunks::<4>();
        let [x, y, z, distance] = <[[u8; 4]; 4]>::try_from(four).ok()?.map(f32::from_le_bytes);
        Some(Self {
            position: Vec3::new(x, y, z),
            distance,
        })
    }

    /// `LodGroup_SelectChild`, as `oag_mesh::mesh::LodGroups::child_at` has it, for two
    /// tiers. `fov` is vertical, in radians.
    pub fn beyond(&self, model_view: Mat4, fov: f32) -> bool {
        let z = model_view.transform_point3(self.position).z;
        -z * fov.to_degrees() / REFERENCE_FOV_DEGREES >= self.distance
    }
}

/// A solid pad's first [`Piece::order`].
const PADS: u8 = 2;

/// Every section, and what is in none.
pub const EVERYWHERE: u64 = u64::MAX;

struct Piece {
    /// Under a `LodGroup`, whether in a coarser child than its first.
    tier: Option<bool>,
    /// Where the vertices are in the file.
    at: usize,
    count: usize,
    strip: bool,
    kind: u32,
    /// Normals and no colour of its own: what a craft's lights light.
    normals: bool,
    model: Mat4,
    /// The animated node it hangs on; `model` and the bounds are then in that node's space.
    node: Option<usize>,
    /// Its material's texture transform, in [`Circuit::scrolls`].
    scroll: Option<usize>,
    centre: [f32; 3],
    radius: f32,
    texture: Option<usize>,
    /// The environment map its extra pass draws over it, for a batch that authors one.
    shine: Option<usize>,
    material: pack::Material,
    culled: bool,
    writes_depth: bool,
    /// The colour of a vertex that authors none.
    bare: u32,
    /// The visibility section its node is in, as a bit; every bit for one in none.
    sections: u64,
    /// Its quad shows the gantry's card, whose rows run the other way.
    card: bool,
    /// The airbrake flap it is part of, `0` the left one and `1` the right.
    flap: Option<u8>,
    /// Opaque, then cut out, then the pads, then blended; within one, by the mesh's layer.
    order: (u8, u32),
    /// The hull overlays cover it (`oag_fx::hull_overlay::node_overlaid`).
    overlaid: bool,
    /// The weapon pad it is part of, by its place among the file's, and where its
    /// vertices keep their colour.
    pad: Option<(u16, Option<vex::VertexLayout>)>,
}

impl Weight {
    fn count(&mut self, piece: &Piece) {
        self.draws += 1;
        self.vertices += piece.count as u32;
        self.triangles += piece.triangles();
    }
}

impl Piece {
    fn triangles(&self) -> u32 {
        if self.strip {
            self.count.saturating_sub(2) as u32
        } else {
            self.count as u32 / 3
        }
    }
}

/// What decides whether the camera sees a piece, apart from what draws it: the pieces' table is
/// many times the processor's cache, and most of a circuit is out of sight.
struct Bounds {
    centre: [f32; 3],
    radius: f32,
    /// The animated node it hangs on, [`Bounds::STILL`] for none.
    node: u16,
    weapon_pad: bool,
    /// Drawn after the circuit's shadows: a pad, or blended.
    over: bool,
}

impl Bounds {
    const STILL: u16 = u16::MAX;
}

/// What draws a piece the camera sees.
struct Near {
    /// Its place in [`Circuit::pieces`].
    piece: usize,
    /// Where its list is in [`Circuit::lists`], once written.
    list: Option<u32>,
    texture: Option<usize>,
    scroll: bool,
    count: u32,
    triangles: u32,
}

pub struct Circuit {
    file: Aligned,
    textures: Vec<Option<Texture>>,
    /// The textures that are the gantry card's placeholder, and where its target lies.
    card: Option<(Vec<usize>, usize)>,
    /// The disc's visibility sets, for a circuit that authors them, and what loading them
    /// took in milliseconds.
    pub sets: Option<TrackSets>,
    pub sets_ms: u32,
    pieces: Vec<Piece>,
    /// Each piece's [`Piece::sections`].
    sections: Vec<u64>,
    /// The pieces in a section of `near_to`, in their order.
    near: Vec<Near>,
    /// Where each of `near` is.
    bounds: Vec<Bounds>,
    /// Those of `near` that show the gantry's card.
    near_cards: Vec<usize>,
    near_to: Option<u64>,
    /// What draws each piece, written once by [`Circuit::record`]: all but its texture, the
    /// place of one that moves and the coordinates of one that scrolls. `list_at` has each
    /// piece's start.
    lists: Vec<u128>,
    list_at: Vec<u32>,
    /// Where in `lists` what sets each texture starts, for those there are.
    texture_at: Vec<Option<u32>>,
    /// Whether each of `nodes` moves something in `near`.
    moves: Vec<bool>,
    /// The sky's batches, scaled out to [`pack::SKY_REACH`] about the eye.
    sky: Vec<Piece>,
    pub vertices: usize,
    nodes: Vec<AnimNode>,
    scrolls: Vec<vex::TexTransform>,
    /// The switch to the coarse tier, for a craft that has one.
    pub far: Option<Far>,
    /// A hull's flap hinges in model space, left then right.
    hinges: [Mat4; 2],
    /// Where each animated node stands now.
    worlds: Vec<Mat4>,
    /// The pieces that are part of a weapon pad, apart from the others: a walk of
    /// [`Circuit::pieces`] costs more than the pads' colours.
    pad_pieces: Vec<usize>,
    /// Whether the race hands weapons out, which is when its weapon pads are drawn.
    pads_shown: bool,
    /// The circuit's own shadows, on a title that draws them.
    bands: Bands,
    /// Each texture transform now: scale, then offset.
    uv: Vec<([f32; 2], [f32; 2])>,
    /// What divides a model position into the overlays' texture input, where they can be
    /// projected onto it.
    overlay_scale: Option<f32>,
}

const LEVEL_NAMES: [MipmapLevel; 8] = [
    MipmapLevel::None,
    MipmapLevel::Level1,
    MipmapLevel::Level2,
    MipmapLevel::Level3,
    MipmapLevel::Level4,
    MipmapLevel::Level5,
    MipmapLevel::Level6,
    MipmapLevel::Level7,
];

/// The visibility section of a node `governed` by one, as a bit; every bit for a node in none.
fn section_bits(governed: Option<u8>, pvs: &oag_vex::pvs::TrackPvs) -> u64 {
    governed
        .filter(|&id| pvs.declares(id))
        .map_or(u64::MAX, |id| 1 << id)
}

impl Circuit {
    /// Nothing, to let a loaded one's memory go.
    pub fn empty() -> Self {
        Self {
            file: Aligned::new(&[]),
            textures: Vec::new(),
            card: None,
            sets: None,
            sets_ms: 0,
            pieces: Vec::new(),
            sections: Vec::new(),
            near: Vec::new(),
            bounds: Vec::new(),
            near_cards: Vec::new(),
            near_to: None,
            lists: Vec::new(),
            list_at: Vec::new(),
            texture_at: Vec::new(),
            moves: Vec::new(),
            sky: Vec::new(),
            vertices: 0,
            far: None,
            hinges: [Mat4::IDENTITY; 2],
            nodes: Vec::new(),
            scrolls: Vec::new(),
            worlds: Vec::new(),
            uv: Vec::new(),
            pad_pieces: Vec::new(),
            pads_shown: false,
            bands: Bands::default(),
            overlay_scale: None,
        }
    }

    /// Cuts the circuit's own shadows out of `data`, the file this circuit was read from,
    /// and says what became of it.
    pub fn lay_bands(&mut self, data: &[u8]) -> Result<std::string::String, std::string::String> {
        let nodes = vex::nodes(data).map_err(|e| e.to_string())?;
        let pvs = oag_vex::pvs::TrackPvs::from_nodes(data, &nodes).map_err(|e| e.to_string())?;
        let governing =
            oag_vex::pvs::governing_sections(data, &nodes).map_err(|e| e.to_string())?;
        let (bands, said) = Bands::load(data, |node| {
            section_bits(governing.get(node).copied().flatten(), &pvs)
        });
        self.bands = bands;
        Ok(said)
    }

    /// Writes `rgba` over every vertex colour, for a model drawn in one tint.
    pub fn tint(&mut self, rgba: [u8; 4]) {
        let file = &mut self.file;
        for piece in &self.pieces {
            let Ok(layout) = vex::VertexLayout::from_vertex_type(piece.kind as u16) else {
                continue;
            };
            let Some((colour, vex::ColourFormat::Abgr8888)) = layout.colour else {
                continue;
            };
            for vertex in 0..piece.count {
                // SAFETY: inside the batch's own vertices, which `from_vex` read from the file
                // this copy was made of.
                unsafe {
                    file.at_mut(piece.at + vertex * layout.stride + colour)
                        .copy_from_nonoverlapping(rgba.as_ptr(), 4);
                }
            }
            let len = piece.count * layout.stride;
            // SAFETY: the batch's vertices, inside the copy.
            unsafe { sys::sceKernelDcacheWritebackRange(file.at(piece.at).cast(), len as u32) };
        }
    }

    /// Each weapon pad's colour now, by its place in the race's list; with none, the
    /// weapon pads are not drawn. The colour goes into the file's copy of the vertices.
    ///
    /// Only those in a section of `in_sight` are gone over.
    pub fn colour_pads(&mut self, colours: &[[u8; 3]], in_sight: u64) {
        self.pads_shown = !colours.is_empty();
        let file = &mut self.file;
        if colours.is_empty() {
            return;
        }
        for &at in &self.pad_pieces {
            if self.sections[at] & in_sight == 0 {
                continue;
            }
            let piece = &self.pieces[at];
            let Some((pad, Some(layout))) = &piece.pad else {
                continue;
            };
            let (Some(&rgb), Some((colour, format))) =
                (colours.get(usize::from(*pad)), layout.colour)
            else {
                continue;
            };
            let len = piece.count * layout.stride;
            for vertex in 0..piece.count {
                let at = piece.at + vertex * layout.stride + colour;
                // SAFETY: inside the batch's own vertices, which `from_vex` read from
                // the file this copy was made of.
                unsafe { repaint(file.at_mut(at), format, rgb) };
            }
            // SAFETY: the batch's vertices, inside the copy.
            unsafe { sys::sceKernelDcacheWritebackRange(file.at(piece.at).cast(), len as u32) };
        }
    }

    /// The sections the disc's sets let a craft in `craft` with its camera in `camera` see
    /// into `view_projection`; every one where the file authors none.
    pub fn in_sight(&self, (craft, camera): (u8, u8), view_projection: &Mat4) -> u64 {
        self.sets.as_ref().map_or(EVERYWHERE, |sets| {
            (sets.around(craft, camera))
                .within_view(sets.pvs(), view_projection)
                .mask()
        })
    }

    /// The same for a camera over the grid, which draws by its own section alone.
    pub fn in_sight_of(&self, section: u8, view_projection: &Mat4) -> u64 {
        self.sets.as_ref().map_or(EVERYWHERE, |sets| {
            (sets.exact(section))
                .within_view(sets.pvs(), view_projection)
                .mask()
        })
    }

    /// Places the textures, and the animated nodes of what is in a section of `in_sight`, at
    /// `seconds`. A caller that then holds the time still has to place [`EVERYWHERE`] first.
    pub fn animate(&mut self, seconds: f32, in_sight: u64) {
        self.look(in_sight);
        let mut matrices = Vec::with_capacity(self.nodes.len());
        compose_anim_nodes_where(
            &self.nodes,
            seconds,
            &|_| None,
            |node| self.moves[node],
            &mut matrices,
        );
        self.worlds.clear();
        // A row-major matrix for row vectors is a column-major one for column vectors.
        self.worlds
            .extend(matrices.iter().map(Mat4::from_cols_array));
        self.uv.clear();
        self.uv.extend(self.scrolls.iter().map(|scroll| {
            let ([su, sv], [u, v]) = scroll.sample(seconds);
            ([su, sv], [u, v])
        }));
    }

    /// Notes the pieces in a section of `in_sight`, and the animated nodes they hang on.
    fn look(&mut self, in_sight: u64) {
        if self.near_to == Some(in_sight) {
            return;
        }
        self.near_to = Some(in_sight);
        self.near.clear();
        self.bounds.clear();
        self.near_cards.clear();
        self.moves.clear();
        self.moves.resize(self.nodes.len(), in_sight == EVERYWHERE);
        for (at, _) in (self.sections.iter().enumerate()).filter(|(_, s)| **s & in_sight != 0) {
            let piece = &self.pieces[at];
            if piece.card {
                self.near_cards.push(self.near.len());
            }
            self.bounds.push(Bounds {
                centre: piece.centre,
                radius: piece.radius,
                // No file has as many nodes as `STILL`.
                node: piece.node.map_or(Bounds::STILL, |node| node as u16),
                weapon_pad: piece.pad.is_some(),
                over: piece.order.0 >= PADS,
            });
            self.near.push(Near {
                piece: at,
                list: self.list_at.get(at).copied(),
                texture: piece.texture,
                scroll: piece.scroll.is_some(),
                count: piece.count as u32,
                triangles: piece.triangles(),
            });
            let mut node = piece.node;
            while let Some(at) = node.filter(|&at| at < self.moves.len()) {
                self.moves[at] = true;
                node = self.nodes[at].parent;
            }
        }
    }

    pub fn load(source: &str, track: &str) -> Result<Self, std::string::String> {
        let mut disc = oag_source::title::open_source(source, Vec::new(), Vec::new())
            .map_err(|e| format!("{e:#}"))?;
        let data = disc.archives.read_name(track).map_err(|e| e.to_string())?;
        Self::from_vex(&data, false)
    }

    /// A circuit's or a craft's `.vex` file.
    /// `both` keeps the coarse tiers too, for [`Circuit::draw_at`] to choose from.
    pub fn from_vex(data: &[u8], both: bool) -> Result<Self, std::string::String> {
        Self::from_vex_seated(data, both, &[None, None])
    }

    /// Puts the skin `skin` over this hull's `texture1`..`texture4` slots, as the desktop's
    /// `oag_mesh::mesh::ship_skin::apply` does; `data` is the `.vex` the hull was read from.
    /// Call before [`Circuit::record`]. A painted slot keeps level 0 alone, the only one a
    /// skin file holds (`docs/ghidra/functions/psp-pulse-usa/ship-skin.md`, "Mip levels on
    /// the PSP port"). Returns how many slots it repainted.
    pub fn paint(&mut self, data: &[u8], skin: &[u8]) -> Result<usize, std::string::String> {
        let text = |e: vex::Error| e.to_string();
        let skin = oag_texture::ship_skin::parse(skin).map_err(|e| e.to_string())?;
        let nodes = vex::nodes(data).map_err(text)?;
        let lods = vex::texture_lods(data).map_err(text)?;
        let mut painted = 0;
        for (i, stored) in vex::stored_textures(data, &nodes)
            .map_err(text)?
            .iter()
            .enumerate()
        {
            let Some(node) = stored.as_ref().map(|t| t.node) else {
                continue;
            };
            let path = vex::texture_asset_path(&data[node.payload()]).or_else(|| node.name.clone());
            let Some(block) = path
                .as_deref()
                .and_then(|path| path.rsplit(['/', '\\']).next())
                .and_then(oag_mesh::mesh::ship_skin::slot_of)
                .map(|slot| &skin.blocks[slot])
            else {
                continue;
            };
            let lod = lods.get(i).copied().flatten();
            let texture = block.with_stored(|stored| Texture {
                width: stored.width as u16,
                height: stored.height as u16,
                bits: stored.bits_per_pixel as u8,
                swizzled: stored.swizzled,
                palette: Aligned::new(stored.palette),
                entries: stored.palette.len() / 4,
                levels: vec![(0, stored.width as u16)],
                texels: Aligned::new(stored.texels),
                video: None,
                lod_code: oag_mesh::mesh::texlod_code::texlod_vertex_code(lod, stored.width),
            });
            let texture = texture.map(Texture::in_blocks);
            if let (Some(slot), Some(texture)) = (self.textures.get_mut(i), texture) {
                *slot = Some(texture);
                painted += 1;
            }
        }
        Ok(painted)
    }

    /// [`Circuit::from_vex`] for a front-end hull, whose flaps hang in their hinges' own space:
    /// each is carried through `flaps`, the race hull's (`oag_mesh::mesh::Flap::sites`), where
    /// that is where it belongs.
    pub fn from_vex_seated(
        data: &[u8],
        both: bool,
        flaps: &[Option<(Mat4, Vec3)>; 2],
    ) -> Result<Self, std::string::String> {
        let text = |e: vex::Error| e.to_string();
        let nodes = vex::nodes(data).map_err(text)?;
        let classes = vex::classes_of(data).map_err(text)?;
        let world = vex::world_transforms(data, &nodes);
        let anchors = vex::anim_anchors(data, &nodes);
        let (anim_nodes, slots) = collect_anim_nodes(data, &nodes, &anchors, classes);
        let mut scrolls: Vec<vex::TexTransform> = Vec::new();
        // The desktop's placement (`oag_mesh::pvs::DrawSections::place`).
        let pvs = oag_vex::pvs::TrackPvs::from_nodes(data, &nodes).map_err(|e| e.to_string())?;
        // Loaded before anything of this function's copies the file, which its swap pass
        // holds beside the file. `nopvs` in `quick.txt` leaves them out, to compare.
        let started = crate::now();
        let sets = if pvs.is_empty() || crate::has_word("nopvs") {
            None
        } else {
            TrackSets::load(data)?
        };
        let sets_ms = crate::now().wrapping_sub(started) / 1000;
        let textures = textures(data, &nodes).map_err(text)?;
        let governing =
            oag_vex::pvs::governing_sections(data, &nodes).map_err(|e| e.to_string())?;

        // Each node's place among its parent's children.
        let mut seen = vec![0_usize; nodes.len()];
        let ordinal: Vec<usize> = nodes
            .iter()
            .map(|node| {
                node.parent.map_or(0, |parent| {
                    seen[parent] += 1;
                    seen[parent] - 1
                })
            })
            .collect();
        let tier = |mut index: usize| {
            let mut found = None;
            while let Some(parent) = nodes[index].parent {
                if Some(nodes[parent].class_id) == classes.lod_group {
                    if ordinal[index] > 0 {
                        return Some(true);
                    }
                    found = Some(false);
                }
                index = parent;
            }
            found
        };
        let groups = LodGroups::collect(
            data,
            &nodes,
            classes,
            &anchors,
            &vex::anchor_world(data, &nodes, 0.0),
        );
        let far = match (both, groups.position(0), groups.distances(0).first()) {
            (true, Some(position), Some(&distance)) => Some(Far {
                position: position.into(),
                distance,
            }),
            _ => None,
        };

        let mut pieces = Vec::new();
        let mut sky = Vec::new();
        let mut hinges = [Mat4::IDENTITY; 2];
        // The sky's furthest corner from its origin.
        let mut furthest = 0.0_f32;
        let mut vertices = 0;
        // The race counts the weapon pads in the file's order, drawn or not.
        let mut weapon_pads = 0_u16;
        for (index, node) in nodes.iter().enumerate() {
            let is_sky = Some(node.class_id) == classes.skycube;
            let is_weapon_pad = Some(node.class_id) == classes.weapon_pad;
            let is_pad = is_weapon_pad || Some(node.class_id) == classes.speedup_pad;
            let pad = is_weapon_pad.then(|| {
                weapon_pads += 1;
                weapon_pads - 1
            });
            let tier = tier(index);
            let overlaid = overlay::covers(data, &nodes, classes, index);
            if !(is_sky || is_pad || Some(node.class_id) == classes.mesh)
                || (!both && tier == Some(true))
            {
                continue;
            }
            let payload = &data[node.payload()];
            let materials = vex::mesh_materials(payload);
            // The mesh word's own gate on the extra pass, as `oag_mesh::mesh` has it.
            let extra = u16::from_le_bytes([payload[0], payload[1]]) & 0x2000 != 0;
            let layer = vex::mesh_layer(payload, vex::LAYER_SCENE).unwrap_or(vex::LAYER_DEFAULT);
            let slot = anchors
                .get(index)
                .and_then(|a| a.anchor)
                .and_then(|a| slots.get(&a).copied());
            // Under an animated node the matrix is the one from that node down to the mesh.
            let place = Mat4::from_cols_array(match (slot, anchors.get(index)) {
                (Some(_), Some(anchored)) => &anchored.local,
                _ => &world[index],
            });
            let brake = oag_mesh::mesh::Flap::hinge_of(&nodes, classes, &anchors, node);
            if let Some((side, hinge)) = brake {
                hinges[side] = hinge;
            }
            let seat = brake
                .and_then(|(side, _)| flaps[side])
                .filter(|&(hinge, want)| {
                    oag_mesh::mesh::Flap::centre_of(payload, place)
                        .is_some_and(|have| oag_mesh::mesh::Flap::seats(hinge, have, want))
                });
            let place = seat.map_or(place, |(hinge, _)| hinge * place);
            let transforms = vex::mesh_tex_transforms(payload);
            // A pad stands outside the visibility partition, as on the desktop.
            let governed = governing.get(index).copied().flatten().filter(|_| !is_pad);
            let sections = section_bits(governed, &pvs);
            let grown = place
                .x_axis
                .truncate()
                .length()
                .max(place.y_axis.truncate().length())
                .max(place.z_axis.truncate().length());
            for list in [0, 1] {
                for span in vex::mesh_batch_spans(payload, list).map_err(text)? {
                    let batch = span.batch;
                    let (lo, hi) = (Vec3::from(batch.bounds.0), Vec3::from(batch.bounds.1));
                    let texture = materials
                        .get(usize::from(batch.material_index))
                        .copied()
                        .flatten()
                        .map(|m| m.texture as usize)
                        .filter(|&t| textures.get(t).is_some_and(Option::is_some));
                    let shine = (extra && batch.pass_mask & 0x2000 != 0)
                        .then(|| {
                            materials
                                .get(usize::from(batch.material_index))
                                .copied()
                                .flatten()
                                .map(|m| m.second_texture as usize)
                        })
                        .flatten()
                        .filter(|&t| textures.get(t).is_some_and(Option::is_some));
                    let blend = if !batch.is_transparent() {
                        pack::Blend::Opaque
                    } else if batch.blend_class() == Some(vex::BlendClass::Additive) {
                        pack::Blend::Additive
                    } else {
                        pack::Blend::Alpha
                    };
                    // Half a step above the authored reference: `material` truncates it.
                    let alpha_ref = batch
                        .alpha_test_reference()
                        .map_or(0.0, |r| (f32::from(r) + 0.5) / 255.0);
                    let scroll = transforms
                        .get(usize::from(batch.material_index))
                        .and_then(Option::as_ref)
                        .map(|transform| {
                            scrolls
                                .iter()
                                .position(|seen| seen == transform)
                                .unwrap_or_else(|| {
                                    scrolls.push(transform.clone());
                                    scrolls.len() - 1
                                })
                        });
                    let kind = u32::from(batch.vertex_type);
                    vertices += span.vertex_count;
                    if is_sky {
                        for corner in 0..8 {
                            let at = Vec3::select(
                                glam::BVec3::new(corner & 1 != 0, corner & 2 != 0, corner & 4 != 0),
                                hi,
                                lo,
                            );
                            furthest = furthest.max(place.transform_point3(at).length());
                        }
                    }
                    let into = if is_sky { &mut sky } else { &mut pieces };
                    into.push(Piece {
                        normals: !is_sky
                            && vex::VertexLayout::from_vertex_type(batch.vertex_type)
                                .is_ok_and(|l| l.normal.is_some() && l.colour.is_none()),
                        pad: pad.map(|pad| {
                            let layout =
                                vex::VertexLayout::from_vertex_type(batch.vertex_type).ok();
                            (pad, layout)
                        }),
                        tier,
                        // A sky is drawn unlit at the GE's white material
                        // (`oag_mesh::mesh::unlit_sky`).
                        bare: if is_sky { 0xffff_ffff } else { 0xffd1_c7bf },
                        at: node.payload().start + span.vertex_bytes.start,
                        count: span.vertex_count,
                        strip: batch.primitive_type == vex::PRIM_TRIANGLE_STRIP,
                        kind,
                        // The GE reads a 16-bit position as a fraction of 32768, as the
                        // batch's own scale expects.
                        model: place * Mat4::from_scale(Vec3::splat(batch.scale)),
                        node: slot,
                        scroll,
                        centre: place.transform_point3((lo + hi) * 0.5).to_array(),
                        radius: (hi - lo).length() * 0.5 * grown,
                        texture,
                        shine,
                        sections,
                        card: false,
                        overlaid,
                        flap: brake.map(|(side, _)| side as u8),
                        culled: batch.is_culled(),
                        writes_depth: !is_sky && blend == pack::Blend::Opaque,
                        // The pads follow the solid scenery, so the circuit's shadows can
                        // be drawn between the two.
                        order: (
                            match (blend, batch.is_alpha_tested()) {
                                (pack::Blend::Opaque, _) if is_pad => PADS,
                                (pack::Blend::Opaque, false) => 0,
                                (pack::Blend::Opaque, true) => 1,
                                _ => PADS + 1,
                            },
                            layer,
                        ),
                        material: pack::Material {
                            surface: pack::Surface::Other,
                            blend,
                            alpha_ref,
                            glow: 0.0,
                        },
                    });
                }
            }
        }
        pieces.sort_by_key(|p| p.order);
        sky.sort_by_key(|p| p.order);
        // The authored box is tens of units; it is drawn about the eye, out to the reach.
        let grow = Mat4::from_scale(Vec3::splat(pack::SKY_REACH / furthest.max(1e-3)));
        for piece in &mut sky {
            piece.model = grow * piece.model;
        }
        let pad_pieces = (pieces.iter().enumerate())
            .filter_map(|(i, p)| p.pad.is_some().then_some(i))
            .collect();
        let mut circuit = Self {
            file: Aligned::new(data),
            textures,
            card: None,
            sets,
            sets_ms,
            sections: pieces.iter().map(|p| p.sections).collect(),
            pieces,
            near: Vec::new(),
            bounds: Vec::new(),
            near_cards: Vec::new(),
            near_to: None,
            lists: Vec::new(),
            list_at: Vec::new(),
            texture_at: Vec::new(),
            moves: Vec::new(),
            sky,
            vertices,
            far,
            hinges,
            nodes: anim_nodes,
            scrolls,
            worlds: Vec::new(),
            uv: Vec::new(),
            pad_pieces,
            pads_shown: false,
            bands: Bands::default(),
            overlay_scale: overlay::scale(data),
        };
        circuit.animate(0.0, EVERYWHERE);
        Ok(circuit)
    }

    /// The quads that bind `textures` show the target `at` bytes into video memory. Before
    /// [`Circuit::record`].
    pub fn set_card(&mut self, textures: Vec<usize>, at: usize) {
        for piece in &mut self.pieces {
            piece.card = piece.texture.is_some_and(|t| textures.contains(&t));
        }
        self.card = Some((textures, at));
        self.near_to = None;
    }

    /// The texture a piece binds, by its place in the file.
    pub fn texture_of(&self, piece: usize) -> Option<usize> {
        self.pieces.get(piece)?.texture
    }

    /// A vertex with no colour and no normal is prelit, so white.
    pub fn prelit_white(&mut self) {
        for piece in &mut self.pieces {
            let Ok(layout) = vex::VertexLayout::from_vertex_type(piece.kind as u16) else {
                continue;
            };
            if layout.colour.is_none() && layout.normal.is_none() {
                piece.bare = 0xffff_ffff;
            }
        }
    }

    /// Each piece's place in the board's plane where it now stands, after [`Self::animate`],
    /// named by its place among the pieces.
    pub fn midpoints(&self) -> Vec<(u32, [f32; 2])> {
        (self.pieces.iter().enumerate())
            .filter_map(|(at, piece)| {
                let layout = vex::VertexLayout::from_vertex_type(piece.kind as u16).ok()?;
                let model = self.placed(piece);
                let points = (0..piece.count).map(|vertex| {
                    let from = piece.at + vertex * layout.stride + layout.position;
                    // SAFETY: inside the batch's own vertices, which `from_vex` read from
                    // the file this copy was made of.
                    let [x, y, z] =
                        unsafe { self.file.at(from).cast::<[i16; 3]>().read_unaligned() };
                    model.transform_point3(Vec3::new(x.into(), y.into(), z.into()) / 32768.0)
                });
                oag_mesh::gantry::panel::midpoint(points).map(|middle| (at as u32, middle))
            })
            .collect()
    }

    /// What moves a picture of the whole model: where its nodes stand and its textures' scale
    /// and offset.
    pub fn placing(&self, into: &mut Vec<u32>) {
        let worlds = self.worlds.iter().flat_map(Mat4::to_cols_array);
        let uv = self.uv.iter().flat_map(|(s, o)| [s[0], s[1], o[0], o[1]]);
        into.extend(worlds.chain(uv).map(f32::to_bits));
    }

    /// Every piece but those of `hidden`, in their order, with no camera of its own.
    pub fn draw_pieces(&self, screen: &mut gu::Gpu, hidden: &[u32], weight: &mut Weight) {
        let mut bound = None;
        for (at, piece) in self.pieces.iter().enumerate() {
            if !hidden.contains(&(at as u32)) {
                self.submit(screen, piece, self.placed(piece), &mut bound, weight);
            }
        }
    }

    /// A piece's matrix where its node now stands.
    fn placed(&self, piece: &Piece) -> Mat4 {
        piece
            .node
            .and_then(|node| self.worlds.get(node))
            .map_or(piece.model, |world| *world * piece.model)
    }

    pub fn batches(&self) -> usize {
        self.pieces.len()
    }

    pub fn has_sky(&self) -> bool {
        !self.sky.is_empty()
    }

    /// The sky, with a view that only turns.
    pub fn draw_sky(&self, screen: &mut gu::Gpu, weight: &mut Weight) {
        let mut bound = None;
        for piece in &self.sky {
            self.submit(screen, piece, piece.model, &mut bound, weight);
        }
    }

    /// One tier of a craft that `place` puts in the world, its pieces with normals and no
    /// colour lit by `light` on the GE's four lights where the circuit authors any.
    pub fn draw_at(
        &self,
        screen: &mut gu::Gpu,
        place: Mat4,
        swing: &[Mat4; 2],
        far: bool,
        light: Option<&CraftLight>,
        weight: &mut Weight,
    ) {
        let mut bound = None;
        // What the material held before the first lit piece, to put back.
        let mut before = None;
        if let Some(light) = light {
            // SAFETY: inside a frame.
            unsafe { lighting::set(light) };
        }
        for (at, piece) in
            (self.pieces.iter().enumerate()).filter(|(_, p)| p.tier.is_none_or(|t| t == far))
        {
            if piece.normals {
                let on = light.is_some();
                before = before.or(on.then_some(piece.bare));
                // SAFETY: state calls inside a frame.
                unsafe {
                    lighting::lit(on);
                    sys::sceGuColor(if on { lighting::MATERIAL } else { piece.bare });
                }
            } else if before.is_some() {
                // SAFETY: a state call inside a frame.
                unsafe { lighting::lit(false) };
            }
            let model = match piece.flap {
                Some(side) => place * swing[usize::from(side)] * piece.model,
                None => place * piece.model,
            };
            let Some(&list) = self.list_at.get(at) else {
                self.submit(screen, piece, model, &mut bound, weight);
                continue;
            };
            self.bind(screen, piece.texture, &mut bound);
            weight.count(piece);
            // SAFETY: inside a frame, and a list `record_placed` wrote, which lives as long
            // as `self`.
            unsafe {
                sys::sceGuSetMatrix(sys::MatrixMode::Model, &gu::matrix(model));
                screen.call(self.lists.as_ptr().add(list as usize));
            }
        }
        if let Some(bare) = before {
            // SAFETY: state calls inside a frame.
            unsafe {
                lighting::lit(false);
                sys::sceGuColor(bare);
            }
        }
    }

    /// A model whose parts move, that `place` puts in the world, after [`Self::animate`].
    pub fn draw_moving_at(&self, screen: &mut gu::Gpu, place: Mat4, weight: &mut Weight) {
        let mut bound = None;
        for piece in &self.pieces {
            let model = piece
                .node
                .and_then(|node| self.worlds.get(node))
                .map_or(piece.model, |world| *world * piece.model);
            self.submit(screen, piece, place * model, &mut bound, weight);
        }
    }

    /// Every piece added over the frame by its texture's and vertices' alpha, as the desktop
    /// draws a boost plume, after [`Self::animate`]. `place` puts it in the world.
    #[inline(never)]
    pub fn draw_added_at(&self, screen: &mut gu::Gpu, place: Mat4, weight: &mut Weight) {
        let added = pack::Material {
            surface: pack::Surface::Other,
            blend: pack::Blend::Additive,
            alpha_ref: 0.0,
            glow: 0.0,
        };
        let mut bound = None;
        for piece in &self.pieces {
            screen.material(&added, piece.culled, false);
            self.bind(screen, piece.texture, &mut bound);
            weight.count(piece);
            self.scroll(piece);
            // SAFETY: a state call inside a frame.
            unsafe {
                sys::sceGuSetMatrix(
                    sys::MatrixMode::Model,
                    &gu::matrix(place * self.placed(piece)),
                );
            }
            self.vertices(piece);
        }
    }

    /// The extra pass of the pieces that author one, over what [`Self::draw_moving_at`] drew:
    /// the second texture under environment mapping with the camera's X and Y axes as its two
    /// lights, added, as the original draws it (`docs/formats/pure-campaign.md`, "The cup's
    /// camera and size"). The view has to be the identity, so those are the world's axes.
    #[inline(never)]
    pub fn draw_shine_at(&self, screen: &mut gu::Gpu, place: Mat4) {
        let additive = pack::Material {
            surface: pack::Surface::Other,
            blend: pack::Blend::Additive,
            alpha_ref: 0.0,
            glow: 0.0,
        };
        let axes = [(1.0, 0.0), (0.0, 1.0)];
        // SAFETY: state calls inside a frame.
        unsafe {
            for (at, (x, y)) in axes.into_iter().enumerate() {
                sys::sceGuLight(
                    at as i32,
                    sys::LightType::Directional,
                    sys::LightComponent::DIFFUSE,
                    &sys::ScePspFVector3 { x, y, z: 0.0 },
                );
            }
            sys::sceGuTexMapMode(sys::TextureMapMode::EnvironmentMap, 0, 1);
        }
        let mut bound = None;
        for piece in &self.pieces {
            let Some(texture) = piece.shine else { continue };
            screen.material(&additive, piece.culled, false);
            self.bind(screen, Some(texture), &mut bound);
            // SAFETY: state calls inside a frame.
            unsafe {
                // The material's additive blend weighs by the source's alpha; this one adds.
                sys::sceGuBlendFunc(
                    sys::BlendOp::Add,
                    sys::BlendFactor::Fix,
                    sys::BlendFactor::Fix,
                    0xff_ffff,
                    0xff_ffff,
                );
                sys::sceGuTexScale(1.0, 1.0);
                sys::sceGuTexOffset(0.0, 0.0);
                sys::sceGuSetMatrix(
                    sys::MatrixMode::Model,
                    &gu::matrix(place * self.placed(piece)),
                );
            }
            self.vertices(piece);
        }
        // SAFETY: a state call inside a frame.
        unsafe { sys::sceGuTexMapMode(sys::TextureMapMode::TextureCoords, 0, 0) };
    }

    /// What swings each flap when it stands at `levels` (`0..=100`, left then right) and
    /// `amount` radians is a full one.
    pub fn swing(&self, levels: [f32; 2], amount: f32) -> [Mat4; 2] {
        [0, 1].map(|side| {
            oag_mesh::mesh::swing_about(self.hinges[side], amount * levels[side] / 100.0)
        })
    }

    /// How far the model reaches from its origin, as authored.
    pub fn reach(&self) -> f32 {
        self.pieces
            .iter()
            .map(|p| Vec3::from_array(p.centre).length() + p.radius)
            .fold(0.0, f32::max)
    }

    /// The sphere of a piece near by, where its node stands now.
    fn stands(&self, bounds: &Bounds) -> ([f32; 3], f32) {
        let (mut centre, mut radius) = (bounds.centre, bounds.radius);
        if let Some(world) = self.worlds.get(usize::from(bounds.node)) {
            centre = world.transform_point3(centre.into()).to_array();
            radius *= [world.x_axis, world.y_axis, world.z_axis]
                .map(|axis| axis.truncate().length())
                .into_iter()
                .fold(0.0, f32::max);
        }
        (centre, radius)
    }

    /// Whether [`Circuit::draw`] would draw a quad that shows the card.
    pub fn card_in_sight(&mut self, view: &Mat4, tan: (f32, f32), in_sight: u64) -> bool {
        self.look(in_sight);
        self.near_cards.iter().any(|&at| {
            let (centre, radius) = self.stands(&self.bounds[at]);
            camera::sees_in(view, tan.0, tan.1, centre, radius)
        })
    }

    /// The batches in a section of `in_sight` that the camera can see.
    pub fn draw(
        &mut self,
        screen: &mut gu::Gpu,
        view: &Mat4,
        tan: (f32, f32),
        in_sight: u64,
        weight: &mut Weight,
    ) {
        self.look(in_sight);
        let mut bound = None;
        let mut shaded = false;
        for (at, bounds) in self.bounds.iter().enumerate() {
            if bounds.over && !shaded {
                shaded = true;
                weight.dark += self.bands.draw(screen, view, tan, in_sight);
                bound = None;
            }
            if bounds.weapon_pad && !self.pads_shown {
                continue;
            }
            let (centre, radius) = self.stands(bounds);
            if !camera::sees_in(view, tan.0, tan.1, centre, radius) {
                continue;
            }
            let world = self.worlds.get(usize::from(bounds.node));
            let near = &self.near[at];
            let Some(list) = near.list else {
                let piece = &self.pieces[near.piece];
                let model = world.map_or(piece.model, |world| *world * piece.model);
                self.submit(screen, piece, model, &mut bound, weight);
                continue;
            };
            self.bind(screen, near.texture, &mut bound);
            weight.draws += 1;
            weight.vertices += near.count;
            weight.triangles += near.triangles;
            if near.scroll {
                self.scroll(&self.pieces[near.piece]);
            }
            if let Some(world) = world {
                let model = *world * self.pieces[near.piece].model;
                // SAFETY: a state call inside a frame.
                unsafe { sys::sceGuSetMatrix(sys::MatrixMode::Model, &gu::matrix(model)) };
            }
            // SAFETY: a list `record` wrote, which lives as long as `self`.
            unsafe { screen.call(self.lists.as_ptr().add(list as usize)) };
        }
        if !shaded {
            weight.dark += self.bands.draw(screen, view, tan, in_sight);
        }
    }

    /// Writes what stays the same of every piece as a list, once: drawing one is then a call.
    pub fn record(&mut self, screen: &mut gu::Gpu) {
        self.record_with(screen, false);
    }

    /// [`Circuit::record`] for a model that [`Circuit::draw_at`] puts somewhere else each time.
    pub fn record_placed(&mut self, screen: &mut gu::Gpu) {
        self.record_with(screen, true);
    }

    /// Copies the textures into `room` as far as it holds them, those most pieces use first.
    pub fn into_video(&mut self, room: &mut crate::video::Room, put: &mut crate::video::Put) {
        let mut uses = vec![0_u32; self.textures.len()];
        for piece in self.pieces.iter().chain(&self.sky) {
            if let Some(uses) = piece.texture.and_then(|texture| uses.get_mut(texture)) {
                *uses += 1;
            }
        }
        let mut order: Vec<usize> = (0..uses.len()).filter(|&i| uses[i] > 0).collect();
        order.sort_by_key(|&i| core::cmp::Reverse(uses[i]));
        let before: Vec<_> = self.textures.iter().map(|t| t.as_ref()?.video).collect();
        for texture in self.textures.iter_mut().flatten() {
            texture.video = None;
        }
        for i in order {
            if let Some(texture) = &mut self.textures[i] {
                let bytes = texture.texels.bytes();
                let placed = room.put(bytes);
                put.add(bytes.len(), placed.is_some());
                texture.video = placed;
            }
        }
        // The lists hold the addresses.
        if !(self.textures.iter().map(|t| t.as_ref()?.video)).eq(before) {
            self.list_at = Vec::new();
        }
    }

    fn record_with(&mut self, screen: &mut gu::Gpu, placed: bool) {
        /// The words a piece takes at most, in sixteen bytes each: the material's nine, the
        /// coordinates' four, a colour's two, a matrix' thirteen, a draw's four and the return.
        const ROOM: usize = 10;
        if !self.list_at.is_empty() {
            return;
        }
        let mut room = self.pieces.len() * ROOM;
        self.texture_at = (self.textures.iter())
            .map(|texture| {
                let at = room as u32;
                texture.as_ref().map(|texture| {
                    room += texture.room();
                    at
                })
            })
            .collect();
        let mut lists = vec![0_u128; room];
        // SAFETY: a cache writeback takes no arguments. The lists are written past the cache.
        unsafe { sys::sceKernelDcacheWritebackInvalidateAll() };
        for (i, piece) in self.pieces.iter().enumerate() {
            let moves = placed || piece.node.is_some_and(|node| node < self.worlds.len());
            // SAFETY: `ROOM` is the piece's, and the vector is not touched again.
            let words = unsafe {
                screen.record(lists.as_mut_ptr().add(i * ROOM), |screen| {
                    screen.material(&piece.material, piece.culled, piece.writes_depth);
                    if piece.scroll.is_none() {
                        self.scroll(piece);
                    }
                    if !moves {
                        sys::sceGuSetMatrix(sys::MatrixMode::Model, &gu::matrix(piece.model));
                    }
                    // A hull's lit pieces take their colour from `draw_at`, which knows
                    // whether the chip is lighting them.
                    if placed && piece.normals {
                        // SAFETY: the vertices are inside the file's copy.
                        self.array(piece, None, self.file.at(piece.at));
                    } else {
                        self.vertices(piece);
                    }
                })
            };
            assert!(words <= ROOM * 4, "a piece's list ran over");
        }
        for (texture, at) in self.textures.iter().zip(&self.texture_at) {
            let (Some(texture), Some(at)) = (texture, at) else {
                continue;
            };
            // SAFETY: the room is the texture's, and the vector is not touched again.
            let words = unsafe {
                screen.record(lists.as_mut_ptr().add(*at as usize), |screen| {
                    set(screen, texture);
                })
            };
            assert!(words <= texture.room() * 4, "a texture's list ran over");
        }
        self.list_at = (0..self.pieces.len()).map(|i| (i * ROOM) as u32).collect();
        self.lists = lists;
        // So no picture allocates, whichever sections come into sight.
        self.near.reserve(self.pieces.len());
        self.bounds.reserve(self.pieces.len());
        self.near_cards
            .reserve(self.pieces.iter().filter(|p| p.card).count());
        // The pieces near by were noted without their lists.
        self.near_to = None;
    }

    fn bind(
        &self,
        screen: &mut gu::Gpu,
        texture: Option<usize>,
        bound: &mut Option<Option<usize>>,
    ) {
        if *bound != Some(texture) {
            *bound = Some(texture);
            if let Some((card, at)) = &self.card
                && texture.is_some_and(|t| card.contains(&t))
            {
                screen.card_texture(*at);
                return;
            }
            let Some((at, texture)) = texture.and_then(|t| Some((t, self.textures[t].as_ref()?)))
            else {
                screen.texture(None);
                return;
            };
            screen.level_bias(texture.lod_code);
            match self.texture_at.get(at).copied().flatten() {
                // SAFETY: a list `record` wrote, which lives as long as `self`.
                Some(at) => unsafe { screen.call(self.lists.as_ptr().add(at as usize)) },
                None => set(screen, texture),
            }
        }
    }

    /// The scale and offset of a piece's texture coordinates.
    fn scroll(&self, piece: &Piece) {
        let ([su, sv], [u, v]) = piece
            .scroll
            .and_then(|scroll| self.uv.get(scroll).copied())
            .unwrap_or(([1.0; 2], [0.0; 2]));
        let (sv, v) = if piece.card { (-sv, -v) } else { (sv, v) };
        // SAFETY: state calls inside a list.
        unsafe {
            sys::sceGuTexScale(su, sv);
            sys::sceGuTexOffset(u, v);
        }
    }

    /// [`Self::draw_moving_at`] with every vertex's alpha times `alpha` ([`Self::draw_tinted`]).
    pub fn draw_faded(&self, screen: &mut gu::Gpu, place: Mat4, alpha: f32, weight: &mut Weight) {
        self.draw_tinted(screen, place, [1.0, 1.0, 1.0, alpha], weight);
    }

    /// [`Self::draw_moving_at`] with every vertex's colour and alpha times `colour`, from a
    /// copy in the list: the GE runs a picture behind, so the file's own vertices are not
    /// written.
    pub fn draw_tinted(
        &self,
        screen: &mut gu::Gpu,
        place: Mat4,
        colour: [f32; 4],
        weight: &mut Weight,
    ) {
        let scale = colour.map(|part| (part.clamp(0.0, 1.0) * 256.0) as u32);
        let mut bound = None;
        for piece in &self.pieces {
            let Ok(layout) = vex::VertexLayout::from_vertex_type(piece.kind as u16) else {
                continue;
            };
            let model = piece
                .node
                .and_then(|node| self.worlds.get(node))
                .map_or(piece.model, |world| *world * piece.model);
            screen.material(&piece.material, piece.culled, piece.writes_depth);
            self.bind(screen, piece.texture, &mut bound);
            weight.count(piece);
            self.scroll(piece);
            let len = piece.count * layout.stride;
            let [b0, b1, b2, a] = piece.bare.to_le_bytes();
            let bare = u32::from_le_bytes(core::array::from_fn(|at| {
                ((u32::from([b0, b1, b2, a][at]) * scale[at]) >> 8) as u8
            }));
            // SAFETY: inside a frame; the block is the open list's own, as long as the batch.
            unsafe {
                sys::sceGuSetMatrix(sys::MatrixMode::Model, &gu::matrix(place * model));
                let Some(block) = gu::memory(len) else {
                    continue;
                };
                let block = block.cast::<u8>();
                block.copy_from_nonoverlapping(self.file.at(piece.at), len);
                if let Some((colour, format)) = layout.colour {
                    for vertex in 0..piece.count {
                        tint(block.add(vertex * layout.stride + colour), format, scale);
                    }
                }
                self.array(piece, Some(bare), block);
            }
        }
    }

    /// Draws a piece's vertices with what is set.
    fn vertices(&self, piece: &Piece) {
        // SAFETY: the vertices are inside the file's copy, which was written back.
        unsafe { self.array(piece, Some(piece.bare), self.file.at(piece.at)) };
    }

    /// # Safety
    ///
    /// Inside a frame; `at` holds the piece's vertices and outlives the list.
    unsafe fn array(&self, piece: &Piece, bare: Option<u32>, at: *const u8) {
        // SAFETY: the caller's, and the flags are the ones the file declares for them.
        unsafe {
            // Batches without a colour of their own take this one.
            if let Some(bare) = bare {
                sys::sceGuColor(bare);
            }
            sys::sceGuDrawArray(
                if piece.strip {
                    GuPrimitive::TriangleStrip
                } else {
                    GuPrimitive::Triangles
                },
                VertexType::from_bits_truncate(piece.kind as i32) | VertexType::TRANSFORM_3D,
                piece.count as i32,
                core::ptr::null(),
                at.cast::<c_void>(),
            );
        }
    }

    fn submit(
        &self,
        screen: &mut gu::Gpu,
        piece: &Piece,
        model: Mat4,
        bound: &mut Option<Option<usize>>,
        weight: &mut Weight,
    ) {
        screen.material(&piece.material, piece.culled, piece.writes_depth);
        self.bind(screen, piece.texture, bound);
        weight.count(piece);
        self.scroll(piece);
        // SAFETY: a state call inside a frame.
        unsafe { sys::sceGuSetMatrix(sys::MatrixMode::Model, &gu::matrix(model)) };
        self.vertices(piece);
    }
}

/// Scales the colour at `at` by `scale` out of 256, red first and alpha last; where the format
/// has no alpha, the colour takes the alpha's share too, which adds as much less.
///
/// # Safety
///
/// `at` has the bytes of one colour of `format`, on a boundary of its size.
unsafe fn tint(at: *mut u8, format: vex::ColourFormat, scale: [u32; 4]) {
    let [r, g, b, a] = scale;
    let part = |v: u16, by: u32| ((u32::from(v) * by) >> 8) as u16;
    // SAFETY: the caller's.
    unsafe {
        match format {
            vex::ColourFormat::Abgr8888 => {
                for (byte, by) in [r, g, b, a].into_iter().enumerate() {
                    let at = at.add(byte);
                    at.write(((u32::from(at.read()) * by) >> 8) as u8);
                }
            }
            vex::ColourFormat::Abgr4444 => {
                let at = at.cast::<u16>();
                let w = at.read();
                at.write(
                    part(w & 15, r)
                        | part(w >> 4 & 15, g) << 4
                        | part(w >> 8 & 15, b) << 8
                        | part(w >> 12, a) << 12,
                );
            }
            vex::ColourFormat::Bgr5650 => {
                let at = at.cast::<u16>();
                let w = at.read();
                let [r, g, b] = [r, g, b].map(|by| (by * a) >> 8);
                at.write(part(w & 31, r) | part(w >> 5 & 63, g) << 5 | part(w >> 11, b) << 11);
            }
            vex::ColourFormat::Abgr5551 => {
                let at = at.cast::<u16>();
                let w = at.read();
                let [r, g, b] = [r, g, b].map(|by| (by * a) >> 8);
                at.write(
                    w & 0x8000
                        | part(w & 31, r)
                        | part(w >> 5 & 31, g) << 5
                        | part(w >> 10 & 31, b) << 10,
                );
            }
        }
    }
}

/// Writes `rgb` over the colour at `at`, its alpha kept.
///
/// # Safety
///
/// `at` has the bytes of one colour of `format`, on a boundary of its size.
unsafe fn repaint(at: *mut u8, format: vex::ColourFormat, rgb: [u8; 3]) {
    let [r, g, b] = rgb;
    let near = |v: u8, top: u16| (u16::from(v) * top + 127) / 255;
    // SAFETY: the caller's.
    unsafe {
        match format {
            vex::ColourFormat::Abgr8888 => at.copy_from_nonoverlapping(rgb.as_ptr(), 3),
            vex::ColourFormat::Bgr5650 => {
                at.cast::<u16>()
                    .write(near(r, 31) | near(g, 63) << 5 | near(b, 31) << 11);
            }
            vex::ColourFormat::Abgr5551 => {
                let at = at.cast::<u16>();
                at.write(at.read() & 0x8000 | near(r, 31) | near(g, 31) << 5 | near(b, 31) << 10);
            }
            vex::ColourFormat::Abgr4444 => {
                let at = at.cast::<u16>();
                at.write(at.read() & 0xf000 | near(r, 15) | near(g, 15) << 4 | near(b, 15) << 8);
            }
        }
    }
}

fn textures(data: &[u8], nodes: &[vex::Node]) -> Result<Vec<Option<Texture>>, vex::Error> {
    let lods = vex::texture_lods(data)?;
    Ok(vex::stored_textures(data, nodes)?
        .into_iter()
        .enumerate()
        .map(|(i, stored)| {
            let t = stored?;
            let mut levels = Vec::new();
            let mut at = 0;
            for level in 0..usize::from(t.mip_count).clamp(1, LEVEL_NAMES.len()) {
                let (w, h) = ((t.width >> level).max(1), (t.height >> level).max(1));
                let stride = vex::texture_row_stride(w, t.bits_per_pixel);
                // A level below 8 texels is narrower than the GE's row; stop before it.
                if at + stride * usize::from(h) > t.texels.len() || (level > 0 && w.min(h) < 8) {
                    break;
                }
                let row = stride * 8 / usize::from(t.bits_per_pixel);
                levels.push((at, row as u16));
                at += stride * usize::from(h);
            }
            let lod = lods.get(i).copied().flatten();
            let texture = Texture {
                width: t.width,
                height: t.height,
                bits: t.bits_per_pixel,
                swizzled: t.flags & 1 != 0,
                palette: Aligned::new(t.palette),
                entries: t.palette.len() / 4,
                levels,
                texels: Aligned::new(t.texels),
                video: None,
                lod_code: oag_mesh::mesh::texlod_code::texlod_vertex_code(lod, u32::from(t.width)),
            };
            Some(texture.in_blocks())
        })
        .collect())
}

/// All that a texture sets but its level bias.
fn set(screen: &mut gu::Gpu, texture: &Texture) {
    // SAFETY: state calls inside a frame; palette and texels live as long as the circuit
    // and were written back.
    unsafe {
        sys::sceGuEnable(sys::GuState::Texture2D);
        sys::sceGuClutMode(ClutPixelFormat::Psm8888, 0, 0xff, 0);
        sys::sceGuClutLoad((texture.entries / 8) as i32, texture.palette.at(0).cast());
        sys::sceGuTexMode(
            if texture.bits == 4 {
                TexturePixelFormat::PsmT4
            } else {
                TexturePixelFormat::PsmT8
            },
            texture.levels.len() as i32 - 1,
            0,
            i32::from(texture.swizzled),
        );
        for (level, (&(at, row), name)) in texture.levels.iter().zip(LEVEL_NAMES).enumerate() {
            sys::sceGuTexImage(
                name,
                i32::from((texture.width >> level).max(1)),
                i32::from((texture.height >> level).max(1)),
                i32::from(row),
                texture.at(at).cast(),
            );
        }
    }
    screen.filtering(texture.levels.len());
}
