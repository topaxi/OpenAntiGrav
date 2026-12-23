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
        // SAFETY: reads the size of video memory.
        let size = unsafe { sys::sceGeEdramGetSize() } as usize;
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
        let step = compact::step(&source.psp.geometry);
        Self {
            draws: source.draws.clone(),
            materials: source.materials.clone(),
            memory: textures.iter().map(gu::Texture::in_memory).collect(),
            video,
            set: compact::convert_all(&source.psp.geometry, step, None, progress),
            moving: None,
            packed: source.draws.iter().map(|d| (d.centre, d.radius)).collect(),
        }
    }

    pub fn set_moving(&mut self, moving: Moving) {
        self.moving = Some(moving);
    }

    /// Draws as a sky: none of it writes depth.
    pub fn behind_everything(&mut self) {
        for draw in &mut self.draws {
            draw.writes_depth = false;
        }
    }

    /// Places what moves at `seconds`, and the bounds of the draws that hang on it.
    pub fn animate(&mut self, seconds: f32) {
        let Some(moving) = &mut self.moving else {
            return;
        };
        moving.at(seconds);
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
            if !which(draw) {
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
