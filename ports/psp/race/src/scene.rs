//! One pack, ready for the GE: textures placed, geometry in the compact form.

use alloc::vec::Vec;

use glam::Mat4;
use oag_console_pack as pack;
use psp::sys;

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
            screen.draw_compact_at(place, &self.set, compact);
        }
    }
}
