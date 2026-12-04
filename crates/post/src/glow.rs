//! [`Glow`]: how a post chain that draws a title's glow is asked to draw it.

/// Whether and at what size a chain's glow is drawn: the player's `graphics.bloom`.
///
/// **No value touches an exposure.** A chain that also meters the scene (HD's ladder, 2048's
/// gate, Omega's luminance ladder) does so in all three; only the passes that make the glow
/// change. `docs/rendering/bloom-setting.md` says what each chain does with each value and
/// what it costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Glow {
    /// The original's passes.
    #[default]
    Drawn,
    /// The glow at half the size on each axis with the same radius on screen, on a chain that
    /// has such a form (HD, Omega). **Chosen, not measured**: the originals have one size. A
    /// chain without one draws [`Self::Drawn`].
    Reduced,
    /// No glow: the passes that only make it are not encoded.
    Suppressed,
}
