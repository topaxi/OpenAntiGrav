//! The movie a title's track screens play (`docs/formats/2048-status.md`, "Video screens").
//!
//! A screen's texture is a stub named `videobillboardN` or `billboardN` (`N` not 8, the start
//! gantry), and the movie is one atlas of `columns` by `rows` cells with N counting from 1 down
//! each column.

/// Which movie the track screens play, and how it is cut into cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoScreens {
    /// The movie's archive entry name outside Zone.
    pub movie: &'static str,
    /// The movie's archive entry name in Zone.
    pub zone_movie: &'static str,
    /// Cells across the picture.
    pub columns: u32,
    /// Cells down the picture.
    pub rows: u32,
    /// The folders, lower case with `\\`, of the circuits that play the movie in Zone; a Zone
    /// race on any other shows the Zone texture instead.
    pub zone_circuit_dirs: &'static [&'static str],
}

impl VideoScreens {
    /// Whether a Zone race on the circuit at `track` plays the movie.
    #[must_use]
    pub fn plays_in_zone(&self, track: &str) -> bool {
        let track = track.replace('/', "\\").to_ascii_lowercase();
        self.zone_circuit_dirs
            .iter()
            .any(|dir| track.contains(dir))
    }

    /// The `(column, row)` of screen `number`, or `None` outside the atlas.
    #[must_use]
    pub fn cell(&self, number: u32) -> Option<(u32, u32)> {
        let index = number.checked_sub(1)?;
        (index < self.columns * self.rows).then(|| (index / self.rows, index % self.rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_number_counts_down_each_column_from_one() {
        let atlas = VideoScreens {
            movie: "a.mp4",
            zone_movie: "z.mp4",
            columns: 3,
            rows: 4,
            zone_circuit_dirs: &[r"art\published\environments"],
        };
        assert_eq!(atlas.cell(0), None);
        assert_eq!(atlas.cell(1), Some((0, 0)));
        assert_eq!(atlas.cell(4), Some((0, 3)));
        assert_eq!(atlas.cell(5), Some((1, 0)));
        assert_eq!(atlas.cell(12), Some((2, 3)));
        assert_eq!(atlas.cell(13), None);
        assert!(atlas.plays_in_zone(r"Data\art\published\environments\tower\track.vex"));
        assert!(!atlas.plays_in_zone("data/art/published/dlc1/environments/vineta_k/track.vex"));
    }
}
