//! A title's stereo 3D eye law: the (A, B) pair a camera kind is offset by per eye
//! (`docs/rendering/stereo.md`, "The law lane 5b implements"). The law that scales a pair by
//! `3D Power` and the screen width is `oag_raceplay::stereo`'s; this is the data it reads.

use crate::Origin;

/// One camera kind's base pair, before `3D Power` and the screen width scale it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EyeBase {
    /// The view's x offset per eye, in world units at a scale of 1.
    pub a: f32,
    /// The projection shift before the `65 / 900` factor.
    pub b: f32,
}

/// What a title's stereo 3D draws a race with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoLaw {
    /// The race camera's pair (HD 02.51's mode 2).
    pub race: EyeBase,
    /// The front end's animated menu backdrop's pair (HD 02.51's mode 1), or `None` for a flat
    /// backdrop.
    pub backdrop: Option<EyeBase>,
    /// The ship-select screen's 3D craft's pair, or `None` for a title whose picker draws no
    /// craft mesh.
    pub craft: Option<EyeBase>,
    /// The front-end movies this title stands in depth, one row per cut. A movie with no row
    /// is one flat picture at screen depth.
    pub movies: &'static [MovieDepth],
    /// How deep a menu page change goes, `None` for a flat one: a page at scale `s` is drawn
    /// `page_change * (1 - s)` of the screen's width apart at `3D DEPTH` 100, behind the screen
    /// below scale one and in front of it above.
    pub page_change: Option<f32>,
    /// Where the pair came from.
    pub origin: Origin,
}

/// One official movie drawn at a depth behind the front end's text. It is recognised by the
/// bytes that were opened, so a replacement under the same name takes no depth
/// (`docs/rendering/stereo.md`, "The menu movie").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovieDepth {
    /// FNV-1a 64 of the cut's length and first 64 KiB.
    pub fingerprint: u64,
    /// How it lies at `3D DEPTH` 100.
    pub shape: MovieShape,
}

/// The depth of a movie, which is a flat quad: chosen, not measured. Distances apart are
/// shares of the picture's width, behind the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MovieShape {
    /// The whole picture at one depth.
    Flat(f32),
    /// Farthest at the picture's vanishing point and at screen depth from `radius` away.
    Tunnel {
        /// The vanishing point, in the picture's own coordinates.
        centre: [f32; 2],
        /// Where the depth reaches the screen, in widths of the picture.
        radius: f32,
        /// How far apart the eyes draw the vanishing point.
        far: f32,
    },
}

/// The pairs are authored constants, never NaN, so equality is total.
impl Eq for EyeBase {}
impl Eq for StereoLaw {}

impl StereoLaw {
    /// How the movie with `fingerprint` lies behind the screen, `None` for a movie the title
    /// has no row for.
    #[must_use]
    pub fn movie_depth(&self, fingerprint: u64) -> Option<MovieShape> {
        self.movies
            .iter()
            .find(|row| row.fingerprint == fingerprint)
            .map(|row| row.shape)
    }
}
