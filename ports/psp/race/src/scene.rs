//! One pack, ready for the GE: textures placed, geometry in the compact form.

use alloc::vec::Vec;

use glam::Mat4;
use oag_console_pack as pack;
use psp::sys;

use crate::moving::Moving;
use crate::{compact, gu};

/// What was drawn, summed over the calls of one picture.
#[derive(Default, Clone, Copy)]
pub struct Weight {
    pub draws: u32,
    pub vertices: u32,
    pub triangles: u32,
    /// The particles: the quads built and submitted in microseconds, how many were submitted,
    /// how many particles live.
    pub fx_build: u32,
    pub fx_submit: u32,
    pub fx_quads: u32,
    pub fx_live: u32,
    /// The triangles of the circuit's shadows drawn.
    pub dark: u32,
}

pub struct Scene {
    pub draws: Vec<pack::Draw>,
    materials: Vec<pack::Material>,
    memory: Vec<gu::Texture>,
    video: Vec<Option<gu::Texture>>,
    set: compact::Set,
    moving: Option<Moving>,
    /// Each draw's bounds as packed: a hung one's are in its node's space.
    packed: Vec<([f32; 3], f32)>,
    /// The draws that never move, each as a list of its own, and where each begins.
    lists: Vec<u128>,
    list_at: Vec<Option<u32>>,
    /// Each draw's weapon pad, for the draws that are part of one.
    pads: Vec<Option<u16>>,
    /// Those draws, each with its pad.
    pad_draws: Vec<(usize, u16)>,
    /// Whether the race hands weapons out, which is when its weapon pads are drawn.
    pads_shown: bool,
}

impl Scene {
    /// The textures most draws use go to video memory from `at` on, as far as it holds
    /// them; `at` moves past them.
    pub fn load(
        source: &pack::Pack<'_>,
        at: &mut usize,
        progress: impl FnMut(usize, usize),
    ) -> Self {
        let textures = &source.psp.textures;
        let mut uses: Vec<u32> = textures.iter().map(|_| 0).collect();
        for draw in &source.draws {
            if let Some(count) = uses.get_mut(usize::from(draw.texture)) {
                *count += 1;
            }
        }
        let mut order: Vec<usize> = (0..textures.len()).collect();
        order.sort_by_key(|&i| core::cmp::Reverse(uses[i]));
        // The top of video memory is the billboard cards' targets (`gantry.rs`, `cards.rs`): the
        // gantry's and at most seven adverts'.
        let size = gu::video_bytes() - 8 * gu::CARD_BYTES;
        let mut video: Vec<Option<gu::Texture>> = textures.iter().map(|_| None).collect();
        for i in order {
            let bytes = gu::Texture::bytes(&textures[i]);
            if *at + bytes <= size {
                // SAFETY: on 16 bytes, inside video memory, after the buffers and the
                // textures placed before.
                video[i] = Some(unsafe { gu::Texture::in_video(&textures[i], *at) });
                *at += bytes;
            }
        }
        let grid = compact::Grid::new(&source.psp.geometry);
        Self {
            draws: source.draws.clone(),
            materials: source.materials.clone(),
            memory: textures.iter().map(gu::Texture::in_memory).collect(),
            video,
            set: compact::convert_all(&source.psp.geometry, grid, None, progress),
            moving: None,
            lists: Vec::new(),
            list_at: Vec::new(),
            pads: Vec::new(),
            pad_draws: Vec::new(),
            pads_shown: false,
            packed: source.draws.iter().map(|d| (d.centre, d.radius)).collect(),
        }
    }

    pub fn set_moving(&mut self, mut moving: Moving) {
        moving.hung_in(self.draws.iter().map(|d| d.sections));
        self.pads = (0..self.draws.len())
            .map(|i| moving.pad_of(i).and_then(|pad| u16::try_from(pad).ok()))
            .collect();
        self.pad_draws = (self.pads.iter().enumerate())
            .filter_map(|(draw, &pad)| Some((draw, pad?)))
            .collect();
        self.moving = Some(moving);
    }

    /// Each weapon pad's colour now, by its place in the race's list; with none, the
    /// weapon pads are not drawn. The colour goes into the vertices themselves, so the
    /// lists `record` wrote still draw them.
    pub fn colour_pads(&mut self, colours: &[[u8; 3]]) {
        self.pads_shown = !colours.is_empty();
        for &(draw, pad) in &self.pad_draws {
            let Some(&rgb) = colours.get(usize::from(pad)) else {
                continue;
            };
            if let Some((at, len)) = self.set.recolour(draw, rgb) {
                // SAFETY: the bytes just written, alive as long as `self`.
                unsafe { sys::sceKernelDcacheWritebackRange(at.cast(), len as u32) };
            }
        }
    }

    /// Draws as a sky: none of it writes depth.
    pub fn behind_everything(&mut self) {
        for draw in &mut self.draws {
            draw.writes_depth = false;
        }
    }

    /// Writes each draw that neither moves nor scrolls as a list, once: drawing one is then
    /// a call, with nothing left to work out.
    pub fn record(&mut self, screen: &mut gu::Gpu) {
        if !self.list_at.is_empty() {
            return;
        }
        let still = |i: usize| {
            self.moving
                .as_ref()
                .is_none_or(|m| m.hung.get(i).copied().unwrap_or((0, 0)) == (0, 0))
        };
        // Words of a draw: its matrix, its coordinates' scale and offset, and six for each
        // primitive of up to 65,534 indices.
        let room = |i: usize| (20 + 6 * (self.set.draws[i].index_count / 65_000 + 1)).div_ceil(4);
        let total: usize = (0..self.draws.len()).filter(|&i| still(i)).map(room).sum();
        let mut lists = vec![0_u128; total];
        let mut list_at = Vec::with_capacity(self.draws.len());
        // SAFETY: a cache writeback takes no arguments. The lists are written past the cache.
        unsafe { sys::sceKernelDcacheWritebackInvalidateAll() };
        let mut at = 0;
        for i in 0..self.draws.len() {
            if !still(i) {
                list_at.push(None);
                continue;
            }
            let compact = &self.set.draws[i];
            // SAFETY: `room` words are the draw's, and the vector is not touched again.
            let words = unsafe {
                screen.record(lists.as_mut_ptr().add(at), |screen| {
                    screen.draw_compact_at(Mat4::IDENTITY, &self.set, compact);
                })
            };
            assert!(words <= room(i) * 4, "a draw's list ran over");
            list_at.push(Some(at as u32));
            at += room(i);
        }
        self.lists = lists;
        self.list_at = list_at;
    }

    /// Places what moves at `seconds`, and the bounds of the draws that hang on it.
    pub fn animate(&mut self, seconds: f32, in_sight: u64) {
        let Some(moving) = &mut self.moving else {
            return;
        };
        moving.at_in(seconds, in_sight);
        let hung = moving.hung.iter().zip(&self.packed);
        for (draw, (&(node, _), &(centre, radius))) in self.draws.iter_mut().zip(hung) {
            let Some(world) = usize::from(node)
                .checked_sub(1)
                .and_then(|node| moving.worlds.get(node))
            else {
                continue;
            };
            draw.centre = world.transform_point3(centre.into()).to_array();
            let stretch = [world.x_axis, world.y_axis, world.z_axis]
                .map(|axis| axis.truncate().length())
                .into_iter()
                .fold(0.0, f32::max);
            draw.radius = radius * stretch;
        }
    }

    /// The draws `which` says yes to, of a model that `place` puts in the world.
    pub fn draw(
        &self,
        screen: &mut gu::Gpu,
        place: Mat4,
        which: impl Fn(&pack::Draw) -> bool,
        weight: &mut Weight,
    ) {
        let mut state = None;
        let mut bound = None;
        for (i, draw) in self.draws.iter().enumerate() {
            if !which(draw) || (!self.pads_shown && self.pads.get(i).is_some_and(Option::is_some)) {
                continue;
            }
            let wanted = (draw.material, draw.culled, draw.writes_depth);
            if state != Some(wanted) {
                state = Some(wanted);
                let material = &self.materials[usize::from(draw.material)];
                screen.material(material, draw.culled, draw.writes_depth);
            }
            if bound != Some(draw.texture) {
                bound = Some(draw.texture);
                let at = usize::from(draw.texture);
                let video = self.video.get(at).and_then(Option::as_ref);
                screen.texture(video.or_else(|| self.memory.get(at)));
            }
            let compact = &self.set.draws[i];
            weight.draws += 1;
            weight.vertices += compact.unique;
            weight.triangles += compact.triangles;
            if place == Mat4::IDENTITY
                && let Some(&Some(at)) = self.list_at.get(i)
            {
                // SAFETY: a list `record` wrote, which lives as long as `self`.
                unsafe { screen.call(self.lists.as_ptr().add(at as usize)) };
                continue;
            }
            let mut model = compact.model;
            let mut uv = (compact.uv_scale, compact.uv_offset);
            if let Some(moving) = &self.moving {
                let (node, track) = moving.hung.get(i).copied().unwrap_or((0, 0));
                let index = |at: u16| usize::from(at).checked_sub(1);
                if let Some(world) = index(node).and_then(|at| moving.worlds.get(at)) {
                    model = *world * model;
                }
                if let Some(&[su, sv, u, flipped]) = index(track).and_then(|at| moving.uv.get(at)) {
                    // `flipped` is for coordinates stored upside down; these are not.
                    let v = 1.0 - sv - flipped;
                    let ([a, b], [c, d]) = uv;
                    uv = ([a * su, b * sv], [c * su + u, d * sv + v]);
                }
            }
            screen.draw_compact_as(place * model, uv, &self.set, compact);
        }
    }
}
