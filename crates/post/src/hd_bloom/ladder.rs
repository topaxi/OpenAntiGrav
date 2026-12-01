//! The luminance ladder the eye adaptation reads: the original's own reduction of the
//! scene, **one bilinear tap per texel** into 8 bits a level, never an exact mean
//! (`docs/ghidra/functions/ps3-hdfury-eu/renderer.md`, "The adaptation ladder's sizes
//! and taps").
//!
//! It is separate from the half and quarter copies the gate and the blur read: those
//! average light, this averages the bytes the scene stores.
//!
//! **Where a split view or a short render extent draws part of the scene**, every level is
//! that fraction of its own size, as the rest of the chain's are. **Chosen, not
//! measured**: the original has no split screen. **The 8-bit rounding is to nearest**,
//! what the target format does; no one rounding rule reproduces every readback of the
//! emulated original (the same page).

/// What a ladder level stores: the original's `A8R8G8B8`.
pub(super) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The size of every level for a scene of `scene` pixels, in draw order: the half,
/// quarter and eighth buffers, then halves of the eighth until a side is 1. The first of
/// those truncates (135 gives 67); the later ones round up to even.
pub(super) fn sizes(scene: (u32, u32)) -> Vec<(u32, u32)> {
    let shifted = |by: u32| ((scene.0 >> by).max(1), (scene.1 >> by).max(1));
    let mut levels = vec![shifted(1), shifted(2), shifted(3)];
    let eighth = shifted(3);
    let mut current = ((eighth.0 / 2).max(1), (eighth.1 / 2).max(1));
    loop {
        levels.push(current);
        if current.0 == 1 || current.1 == 1 {
            return levels;
        }
        let next = |side: u32| match side / 2 {
            0 | 1 => 1,
            half => (half + 1) & !1,
        };
        current = (next(current.0), next(current.1));
    }
}

#[cfg(test)]
mod tests {
    use super::sizes;

    /// The sizes the original's vertex constants carry at 1920x1080.
    #[test]
    fn a_1080p_scene_runs_the_originals_levels() {
        assert_eq!(
            sizes((1920, 1080)),
            [
                (960, 540),
                (480, 270),
                (240, 135),
                (120, 67),
                (60, 34),
                (30, 18),
                (16, 10),
                (8, 6),
                (4, 4),
                (2, 2),
                (1, 1),
            ]
        );
    }

    /// The same rule at 1280x720 ends on a strip of two texels.
    #[test]
    fn a_720p_scene_ends_on_a_strip() {
        assert_eq!(
            sizes((1280, 720)),
            [
                (640, 360),
                (320, 180),
                (160, 90),
                (80, 45),
                (40, 22),
                (20, 12),
                (10, 6),
                (6, 4),
                (4, 2),
                (2, 1),
            ]
        );
    }

    #[test]
    fn a_tiny_scene_still_has_levels_of_at_least_one_texel() {
        for scene in [(1, 1), (3, 2), (8, 8), (64, 32)] {
            let levels = sizes(scene);
            assert!(levels.iter().all(|&(w, h)| w >= 1 && h >= 1), "{levels:?}");
            let last = levels.last().copied().unwrap_or((0, 0));
            assert!(last.0 == 1 || last.1 == 1, "{scene:?}: {levels:?}");
        }
    }
}
