//! Whether a title's own shadow mechanism is built, and so what its default is,
//! and how a title's hull takes the sun's shade ([`HullShade`]).
//!
//! The `original` shadow tier draws what the title itself authors
//! (`oag_display::display::Shadows::Original`). Which titles have anything to
//! draw is a property of the title and of how far this project has got with
//! it, so it is `Title` data rather than a `title.name` comparison
//! (ADR-0058). This crate cannot name the setting type (`oag-display` is not a
//! dependency), so the game maps [`OriginalShadows::draws`] onto it.

/// Where a title's `original` shadow tier stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginalShadows {
    /// Built, and it draws in a race: Pulse's authored occluder hulls, HD's
    /// coverage map, 2048's road sun-occlusion atlas on the hull. The shadow
    /// setting defaults to `original`.
    Built,
    /// The title authors no shadow of any kind, so `original` would draw
    /// nothing (Wipeout Pure). The setting defaults to `off`, which says the
    /// same thing without running a pass.
    Absent,
    /// The title has a mechanism this project has not built (Omega's road
    /// `S`). `original` does not draw it yet, so the default is `off`.
    Unbuilt,
}

impl OriginalShadows {
    /// Whether `original` draws anything on this title, which is the only
    /// question the shadow default asks.
    #[must_use]
    pub const fn draws(self) -> bool {
        matches!(self, Self::Built)
    }
}

/// How a title's hull takes the shade of what is between it and the sun.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum HullShade {
    /// The craft's own depth map times the road's baked mask under it (Wipeout HD).
    #[default]
    RoadMaskTimesSelf,
    /// The road's baked sun-occlusion map alone, stored and read linear, with no self-shadow
    /// term, multiplied into the sun's diffuse and specular only (2048,
    /// `docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "Does 2048 shade its hull from a
    /// per-craft map?").
    RoadMask,
    /// One depth map per craft that holds the circuit draws in the craft's light column
    /// and the craft, `reach` units toward the sun (Omega).
    CircuitAndSelf { reach: f32 },
}

/// How a craft's sun-occlusion box is fitted around it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OcclusionBox {
    /// A square fixed to the sun's line, half-extent 12 across it, 70 units either side
    /// along it: the cube of HD's fallback with a margin of this project's.
    #[default]
    Square,
    /// The light-space extent of a cube of half-side 6 in the craft's own frame, the box's
    /// axes turning with the craft about the sun's line, 1 to 140 units from an eye 70 up
    /// the sun (2048's `ShipSunOcclusion_BuildMatrices`,
    /// `docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "The box the atlas is fitted to").
    CraftCube,
}

/// What a title clears a craft's sun-occlusion map to before the road is drawn into it, so
/// what a hull reads where no road chunk covers its box: `1.0` (full sun) on the circuits
/// [`Self::white_tracks`] names and in Zone when [`Self::white_in_zone`], `0.0` elsewhere
/// (`docs/ghidra/functions/ps3-hdfury-eu/ship-sun-occlusion.md`, "The six names are three
/// circuits"; 2048's `Environment_Load`, `docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`,
/// "The clear value").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OcclusionClear {
    /// The `NN_Track` keys the executable compares the circuit's key with. A circuit is
    /// resolved to its key through the disc's own plugin definition (and a title's card alias
    /// table), never by a name written here.
    pub white_tracks: &'static [&'static str],
    /// Whether a Zone race clears white whatever its circuit.
    pub white_in_zone: bool,
}

impl OcclusionClear {
    /// Every circuit clears black: a title whose hull does not read this map, or whose clear
    /// is unread.
    pub const BLACK: Self = Self {
        white_tracks: &[],
        white_in_zone: false,
    };

    /// The clear value for a race on the circuit keyed `key` (`None` when the disc's
    /// definition names no such circuit), in Zone or not.
    #[must_use]
    pub fn value(&self, key: Option<&str>, zone: bool) -> f32 {
        let white =
            (zone && self.white_in_zone) || key.is_some_and(|key| self.white_tracks.contains(&key));
        if white { 1.0 } else { 0.0 }
    }
}
