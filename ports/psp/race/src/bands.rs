//! A Pure circuit's own shadows: the dark parts of its road and walls, cut once at load by the
//! cut the desktop darkens its vertex colours with (`oag_mesh::mesh::track_shadow`), and drawn
//! over the road as black blended triangles (`docs/rendering/shadows.md`).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use glam::{Mat4, Vec3};
use oag_mesh::mesh::track_shadow;
use oag_vex::track_shadow::TrackShadow;
use psp::sys;

use crate::{camera, gu};

/// What one batch of the circuit's file is in shadow.
struct Group {
    sections: u64,
    culled: bool,
    centre: [f32; 3],
    radius: f32,
    place: Mat4,
    /// Its place in [`Bands::points`].
    at: u32,
    count: u32,
}

#[derive(Default)]
pub struct Bands {
    _waits: gu::Waits,
    groups: Vec<Group>,
    /// Three a triangle, a fraction of 32768 about their group's middle.
    points: Vec<[i16; 3]>,
    alpha: u8,
}

impl Bands {
    /// The bands of the circuit in `data`, whose node at a place stands in the sections
    /// `sections_of` names, and what to say about them.
    #[inline(never)]
    pub fn load(data: &[u8], sections_of: impl Fn(usize) -> u64) -> (Self, String) {
        let started = crate::now();
        let Some(shadow) = TrackShadow::of_model(data) else {
            return (Self::default(), "circuit shadows: none authored".into());
        };
        // The pixel keeps `kept`, so black takes the rest away.
        let alpha = ((1.0 - shadow.kept()) * 255.0 + 0.5) as u8;
        let mut bands = Self {
            alpha,
            ..Self::default()
        };
        let (mut triangles, mut worst) = (0_usize, 0.0_f32);
        let walked = track_shadow::pieces(data, &shadow, |piece| {
            // A black triangle has no texture to leave a fence's holes open, so a cutout
            // batch stays unshaded.
            if piece.cutout || piece.triangles.is_empty() {
                return;
            }
            let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for point in piece.triangles.iter().flatten() {
                low = low.min(Vec3::from_array(*point));
                high = high.max(Vec3::from_array(*point));
            }
            let centre = (low + high) * 0.5;
            let half = ((high - low) * 0.5).max(Vec3::splat(1e-3));
            // Half a step on each axis.
            worst = worst.max(half.length() / 32767.0 * 0.5);
            // A group starts on four bytes, which the GE reads its vertices from.
            if !bands.points.len().is_multiple_of(2) {
                bands.points.push([0; 3]);
            }
            let at = bands.points.len() as u32;
            for point in piece.triangles.iter().flatten() {
                let fraction = (Vec3::from_array(*point) - centre) / half * 32767.0;
                bands.points.push(
                    fraction
                        .to_array()
                        .map(|v| libm::roundf(v.clamp(-32767.0, 32767.0)) as i16),
                );
            }
            triangles += piece.triangles.len();
            bands.groups.push(Group {
                sections: sections_of(piece.node),
                culled: piece.culled,
                centre: centre.to_array(),
                radius: half.length(),
                place: Mat4::from_translation(centre)
                    * Mat4::from_scale(half * (32768.0 / 32767.0)),
                at,
                count: (piece.triangles.len() * 3) as u32,
            });
        });
        if let Err(error) = walked {
            return (Self::default(), format!("circuit shadows: {error}"));
        }
        bands.points.shrink_to_fit();
        bands.groups.shrink_to_fit();
        let bytes = size_of_val(bands.points.as_slice()) + size_of_val(bands.groups.as_slice());
        // SAFETY: the points, which the GE reads past the processor's cache.
        unsafe {
            sys::sceKernelDcacheWritebackRange(
                bands.points.as_ptr().cast(),
                size_of_val(bands.points.as_slice()) as u32,
            );
        }
        let said = format!(
            "circuit shadows: {triangles} dark triangles in {} batches, {bytes} B, {} ms, \
             positions within {worst:.4} units",
            bands.groups.len(),
            crate::now().wrapping_sub(started) / 1000,
        );
        (bands, said)
    }

    /// The bands of `in_sight` the camera can see, and the triangles drawn. The view is set
    /// back to `view`.
    #[inline(never)]
    pub fn draw(&self, screen: &mut gu::Gpu, view: &Mat4, tan: (f32, f32), in_sight: u64) -> u32 {
        let mut drawn = 0;
        for group in &self.groups {
            if group.sections & in_sight == 0
                || !camera::sees_in(view, tan.0, tan.1, group.centre, group.radius)
            {
                continue;
            }
            if drawn == 0 {
                screen.view(oag_mesh::craft_shadow::pulled_view(*view));
                screen.begin_shade(self.alpha);
            }
            drawn += group.count / 3;
            // SAFETY: `count` points from `at`, written back at load and held by `self`.
            unsafe {
                let points = self.points.as_ptr().add(group.at as usize);
                screen.shade(group.place, points, group.count, group.culled);
            }
        }
        if drawn > 0 {
            screen.end_shade();
            screen.view(*view);
        }
        drawn
    }
}
