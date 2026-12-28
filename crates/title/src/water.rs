//! What a title's water setting has to offer: whether its own law differs from `off`, and the
//! surfaces this project's `enhanced` law is drawn on.
//!
//! Per title (ADR-0058). The WATER row is hidden where nothing it offers changes the picture,
//! and the sea is found by name on a title that ships no water program
//! (`docs/rendering/water.md`, "Enhanced"); this crate cannot name the setting type, so the
//! game maps these onto the row.

/// The surfaces `enhanced` draws water on in one circuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Circuit {
    /// The circuit's directory name in its `track.vex` entry (`03_Track`), compared
    /// case-insensitively against a path component.
    pub directory: &'static str,
    /// Embedded texture names, with or without the extension, of the batches that are the
    /// sea. Each is confirmed on a frame (`docs/rendering/water.md`, "Enhanced"); a name that
    /// is only a census match is not listed.
    pub textures: &'static [&'static str],
    /// Embedded texture names of the batches that are waterfalls, drawn as falling water
    /// under `enhanced`.
    pub falls: &'static [&'static str],
}

/// The fog an underwater circuit's flagged batches take in place of the circuit's own, a linear
/// ramp over distance to the eye (`docs/rendering/water.md`, "Pure: the underwater fog").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnderwaterFog {
    /// The fog colour, in the target's own domain.
    pub colour: [f32; 3],
    /// Distance at which fog starts.
    pub near: f32,
    /// Distance at which fog is total.
    pub far: f32,
}

/// A title's water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Water {
    /// Whether the title's own law (`original`) draws something `off` does not.
    pub original_differs: bool,
    /// The circuits `enhanced` is drawn on; empty where it is not offered.
    pub enhanced: &'static [Circuit],
    /// What the batches flagged for a second fog are fogged with; `None` where no batch of the
    /// title's carries the flag.
    pub underwater_fog: Option<UnderwaterFog>,
    /// The circuits, by directory name, whose open sea the original draws with back-face
    /// culling on, so it is not seen from below. The sea's passes inherit that state from the
    /// draw before them (`docs/rendering/water.md`, "Pure: from below").
    pub culled_seas: &'static [&'static str],
}

impl Water {
    /// A title whose original draws the same as `off` and which offers no `enhanced`.
    pub const NONE: Self = Self {
        original_differs: false,
        enhanced: &[],
        underwater_fog: None,
        culled_seas: &[],
    };

    /// Whether the open sea is drawn back-face culled on the circuit of `track` (a
    /// `track.vex` entry name, either path separator).
    #[must_use]
    pub fn culls_sea(self, track: &str) -> bool {
        self.culled_seas
            .iter()
            .any(|directory| in_directory(track, directory))
    }

    /// Whether `enhanced` is offered on this title.
    #[must_use]
    pub const fn offers_enhanced(self) -> bool {
        !self.enhanced.is_empty()
    }

    /// The waterfall textures of the circuit `track` belongs to.
    #[must_use]
    pub fn falls_of(self, track: &str) -> Option<&'static [&'static str]> {
        self.enhanced
            .iter()
            .find(|circuit| in_directory(track, circuit.directory))
            .map(|circuit| circuit.falls)
            .filter(|falls| !falls.is_empty())
    }

    /// The water textures of the circuit `track` (a `track.vex` entry name, either path
    /// separator) belongs to, or `None` where the title lists none for it.
    #[must_use]
    pub fn textures_of(self, track: &str) -> Option<&'static [&'static str]> {
        self.enhanced
            .iter()
            .find(|circuit| in_directory(track, circuit.directory))
            .map(|circuit| circuit.textures)
            .filter(|textures| !textures.is_empty())
    }
}

/// Whether `directory` is a path component of `track`, in either separator and any case.
fn in_directory(track: &str, directory: &str) -> bool {
    track
        .split(['\\', '/'])
        .any(|part| part.eq_ignore_ascii_case(directory))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WATER: Water = Water {
        original_differs: false,
        enhanced: &[Circuit {
            directory: "03_Track",
            textures: &["NewSeaTest"],
            falls: &[],
        }],
        underwater_fog: None,
        culled_seas: &["01_Vineta_K"],
    };

    #[test]
    fn a_circuit_is_found_by_its_directory_in_either_separator() {
        assert_eq!(
            WATER.textures_of(r"Data\Environments\03_Track\track.vex"),
            Some(&["NewSeaTest"][..])
        );
        assert!(
            WATER
                .textures_of("Data/Environments/03_track/track.vex")
                .is_some()
        );
        assert_eq!(
            WATER.textures_of(r"Data\Environments\04_Track\track.vex"),
            None
        );
        assert_eq!(Water::NONE.textures_of("03_Track"), None);
    }

    #[test]
    fn only_a_listed_circuits_sea_is_culled() {
        assert!(WATER.culls_sea(r"Data\Environments\01_Vineta_K\track_reversed.vex"));
        assert!(!WATER.culls_sea(r"Data\Environments\07_Blue_Ridge\track.vex"));
        assert!(!Water::NONE.culls_sea("01_Vineta_K"));
    }

    #[test]
    fn enhanced_is_offered_only_where_a_circuit_is_listed() {
        assert!(WATER.offers_enhanced());
        assert!(!Water::NONE.offers_enhanced());
    }
}
