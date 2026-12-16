//! Where a title keeps the exhaust ribbon's own texture.
//!
//! **An axis because the two answers are not the same kind of thing.** Both PSP
//! titles and the PS2 port name one texture outright - a literal string in the
//! executable, so an exact archive hit - and every other number the ribbon needs
//! is a preset table in the code beside it. Wipeout HD names none: it authors
//! the ribbon as an **asset**, a one-triangle template under
//! `/data/ribboneffects/` whose `.rcsmodel` material carries the texture paths
//! and the blend factors, so the right thing to hand a loader there is the
//! model, not a texture name.
//!
//! Reaching for `oag_pulse`'s constant on all three is what left HD's ribbon
//! drawing a procedural glow with a `- the trail falls back` line in every load
//! report. See [`trail-ribbon.md`](../../../docs/rendering/trail-ribbon.md) for
//! the survey that measured the difference, including why a `Trail` node's
//! payload cannot supply any of it.

/// How this title supplies the exhaust ribbon's texture.
///
/// **The three answers are exclusive, so this is an enum rather than a struct
/// of options.** A title names a texture, or it ships a template that names
/// one, or neither has been located - and no source measured so far does two of
/// those. If one ever does, the honest change is a fourth variant, which a
/// reviewer sees; a pair of `Option`s would have let the same source through
/// silently with whichever field the loader happened to check first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Exhaust {
    /// The ribbon's noise texture, by the name the executable itself carries.
    ///
    /// `Data\Tex\engineFlare\Engine_noise.mip` on Pulse and Pure. The PS2 build
    /// loads the same literal and finds it under `.pct`; nothing here needs to
    /// know which disc it is reading, because `oag_pulse::read_image` does the
    /// extension rewrite.
    Named(&'static str),

    /// The ribbon *template*, for a title that authors the ribbon rather than
    /// naming a texture: a `.rcsmodel` path.
    ///
    /// Its first material names the colour texture, the noise texture and the
    /// blend factor pair, so one lookup supplies all three and none of them is
    /// written down here. `law` is what the title's code does with it.
    Authored { model: &'static str, law: RibbonLaw },

    /// This title's exhaust ribbon has not been located at all.
    ///
    /// Not a placeholder to be filled in silently: a loader that gets this
    /// reports the absence, the same way a missing archive entry is reported
    /// rather than swapped for a stand-in.
    Unread,
}

impl Exhaust {
    /// Whether this title's ribbon is the PSP `Trail` preset: a named noise
    /// texture and every other number a preset table in the executable (Pulse
    /// on both platforms, Pure). That ribbon is the one the original queues at
    /// the constant key `0x4d000000`, ahead of the circuit's blended list, so
    /// it is the one whose draw order a player can choose (`trail_order`).
    #[must_use]
    pub fn is_psp_preset(&self) -> bool {
        matches!(self, Self::Named(_))
    }
}

/// How a title that authors its ribbon lays it: HD's code, with the numbers that differ between
/// the titles that carry it (`docs/ghidra/functions/vita-2048-eu-v104/exhaust.md`, "The ribbon of
/// an HD-era craft").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RibbonLaw {
    /// How many 60 Hz ticks the ribbon reaches back.
    pub ticks: usize,
    /// How far the texture scrolls per tick, as a share of the authored per-update step.
    pub scroll: f32,
    /// What multiplies km/h into the speed the scroll, the stretch and the brightness read.
    pub speed_gain: f32,
    /// What is left, per tick of age, of the pull that lays the ribbon's head along the nozzle's
    /// axis. `0.0` pulls nothing.
    pub straighten: f32,
}

impl RibbonLaw {
    /// Wipeout HD and Fury.
    pub const HD: Self = Self {
        ticks: 54,
        scroll: 1.0,
        speed_gain: 1.5,
        straighten: 0.0,
    };
    /// Wipeout 2048: two samples a 30 Hz update, twenty in all, scrolled once an update.
    pub const ERA_2048: Self = Self {
        ticks: 20,
        scroll: 0.5,
        speed_gain: 1.0,
        straighten: 0.9,
    };
    /// Omega: three samples a 60 Hz update, 54 in all, each `0.9` of the pull of the one before.
    /// The speed's gain is HD's by lineage: Omega has no memory readout.
    pub const OMEGA: Self = Self {
        ticks: 18,
        scroll: 1.0,
        speed_gain: 1.5,
        straighten: 0.9 * 0.9 * 0.9,
    };
}
