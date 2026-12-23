//! Which movie a name resolves to on each of Pulse's two releases.
//!
//! The PSP release keeps its movies inside `Data.wad` as `.PMF`; the PS2 one
//! keeps them **loose on the ISO filesystem** in two different containers, and
//! ships two cuts of each sized for PAL and NTSC. That is a fact about what this
//! title pressed, not about either format, so the mapping is a table here and the
//! loader that consumes it is `oag_game::boot`.
//!
//! Both `.PMF` names are the PSP entry names from [`crate::names`], so a caller
//! asks for one name on both platforms and this table answers it.
//!
//! See `docs/ps2/pulse-disc-layout.md` and `docs/formats/ipf.md`.

/// The PS2 menu backdrop's two cuts.
pub const BACKDROP_CUTS: [&str; 2] = ["DATA/MOVIES/BG640.IPF", "DATA/MOVIES/BG512.IPF"];

/// Names that are answered by a loose file, and the two cuts that answer them.
///
/// **640 is listed first on each row, so a PS2 source plays the 60 Hz cut.**
/// The original picks between them on `g_refresh_mode` (`0x0027a85c`), and that
/// global is not a region byte: its sole writer is called from exactly two
/// authored front-end tasks, `Switch50` and `Switch60`, on a first-boot screen
/// that asks the player whether their television does 60 Hz. Both cuts are
/// therefore reachable on the PAL-only pressing that exists, which is why it
/// carries the `640` pair at all. This engine has no 50 Hz raster to be
/// compatible with and prefers the higher rate. See
/// `docs/ghidra/functions/ps2-pulse-eu/refresh-mode.md`.
///
/// Four rows for two movies: the front-end XML and the ISO 9660 directory
/// disagree on both spelling and extension, so the intro is asked for as both
/// `Intro.PMF` and `Intro.pss` and the backdrop as both `Backdrop.PMF` and
/// `Backdrop.ipf`. Matching is case-insensitive at the use site for the same
/// reason.
pub const LOOSE_MOVIES: [(&str, [&str; 2]); 4] = [
    (
        crate::names::INTRO_MOVIE,
        ["DATA/MOVIES/INTRO640.PSS", "DATA/MOVIES/INTRO512.PSS"],
    ),
    (
        r"Data\Movies\Intro.pss",
        ["DATA/MOVIES/INTRO640.PSS", "DATA/MOVIES/INTRO512.PSS"],
    ),
    (r"Data\Movies\Backdrop.ipf", BACKDROP_CUTS),
    (crate::names::BACKDROP_MOVIE, BACKDROP_CUTS),
];

/// The menus' backdrop, a little behind the screen: one row per cut, chosen, not measured
/// (`docs/rendering/stereo.md`, "The menu movie"). Recognised by its bytes, so another file
/// under the same name stays flat.
pub const DEPTHS: [oag_title::MovieDepth; 2] = [
    // PSP, both pressings: `Data\Movies\Backdrop.PMF`.
    oag_title::MovieDepth {
        fingerprint: PSP_BACKDROP,
        shape: PSP_SHAPE,
    },
    // PS2: `DATA/MOVIES/BG640.IPF`.
    oag_title::MovieDepth {
        fingerprint: PS2_BACKDROP,
        shape: PS2_SHAPE,
    },
];

/// Each cut's streaks run out of one fixed point, measured off its frames
/// (`docs/rendering/stereo.md`, "The menu movie").
const PSP_SHAPE: oag_title::MovieShape = tunnel([0.54, 0.42]);
const PS2_SHAPE: oag_title::MovieShape = tunnel([0.51, 0.45]);

const fn tunnel(centre: [f32; 2]) -> oag_title::MovieShape {
    oag_title::MovieShape::Tunnel {
        centre,
        radius: RADIUS,
        far: FAR,
    }
}

/// Short of both side edges, which so stay on the screen.
const RADIUS: f32 = 0.45;
const FAR: f32 = 0.024;
const PSP_BACKDROP: u64 = 0x774e_7249_1f95_f22e;
const PS2_BACKDROP: u64 = 0x0810_aac4_5587_8bfd;

#[cfg(test)]
mod depth_tests {
    #[test]
    fn only_the_discs_own_backdrop_takes_a_depth() {
        let law = crate::effects::LOOKS.stereo.expect("Pulse has an eye law");
        for row in super::DEPTHS {
            assert_eq!(law.movie_depth(row.fingerprint), Some(row.shape));
        }
        assert_eq!(law.movie_depth(super::PSP_BACKDROP ^ 1), None);
        // The page that arrives starts at scale 0.7 (`oag_ui::menu::Transition`).
        let arrives = law.page_change.expect("Pulse's pages change in depth") * (1.0 - 0.7);
        assert!(arrives < super::FAR, "{arrives} starts behind the movie");
    }
}
