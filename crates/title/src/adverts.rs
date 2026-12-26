//! How a title draws the adverts its circuits' billboard slots show.
//!
//! A circuit's `trackstartup.xml` names up to eight slots; on Pulse and HD the
//! engine draws each slot's model through the model's own `Camera` node into a
//! small offscreen target, and the track's `billboardN` quad samples it. The
//! target, clip planes and whether the colour-slot pool is read differ per title
//! and are each a measurement, so they live here. `None` on
//! [`crate::Title::adverts`] is a title whose adverts are not drawn (not measured,
//! or not shipped); its placeholder quads draw nothing. Every measurement below is
//! on `docs/rendering/start-gantry.md`.

/// What one title's advert pass measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adverts {
    /// The offscreen target every advert is drawn into, in pixels. Pulse: 128 x 128
    /// (`FUN_0891fe14(object + 0x98, 0x80, 0x80)` and a live GE dump's `FBPTR`
    /// width). HD: 512 x 256 (the viewport literal in `Billboard_UpdateAndRender`
    /// and the target object read live on RPCS3).
    pub target: (u32, u32),
    /// The near plane of the advert's projection.
    pub near: f32,
    /// The far plane of the advert's projection.
    pub far: f32,
    /// How a slot that names a colour draws an advert from the engine's pool
    /// (`oag_tables::billboard_pool`).
    pub colour_pool: ColourPool,
    /// Whether the track draws that show a target sample it with V negated.
    ///
    /// Pulse does: a live PPSSPP dump of Talon's Junction puts `TEXSCALE (1, -1)`
    /// and `TEXOFFSET (0, 0)` on the prims that read the 128 x 128 target and `(1,
    /// 1)` or an authored animation scale on every other textured prim (547 prims).
    /// The target holds the picture top row first and the track's UVs run V up. HD
    /// authors its billboard quads with V running down, so it needs none.
    pub flip_v: bool,
    /// Whether the track draws that show a target sample it with its texture
    /// coordinates wrapping, not clamped to the edge.
    ///
    /// HD, measured on RPCS3 (`03_track`): both draws that read the 512 x 256
    /// `R5G6B5` target carry texture address `0x60010101` (wrap on U, V, W) and
    /// filter `0x02062000` (linear, `LINEAR_MIPMAP_LINEAR` over one level, LOD bias
    /// 0), no anisotropy. A quad whose coordinates pass 0..1 shows the picture
    /// repeated, where a clamp smears the edge texel. Pulse is `true`, measured on
    /// PPSSPP: every draw sampling the 128 x 128 target has `TEXWRAP` 0 (repeat) and
    /// filter `0x107` (linear, one level).
    pub wrap: bool,
    /// Whether a Zone race swaps the per-slot adverts for one shared texture. HD's
    /// `Billboard_LoadModelAndBind` takes a second branch while the zone effects are
    /// on, binding a single `"billboard"` texture to every slot but 8 instead of a
    /// target per slot: the Environment stage's 512 x 512 target, an equaliser grid
    /// (`oag_raceplay::zone_equaliser`). Read on HD; 2048 and Omega are not read.
    pub zone_shares_one_texture: bool,
    /// Whether a Detonator race does the same. The original's branch tests the zone-effects
    /// byte, which mode 14 sets with Zone's, so HD binds the shared target there too
    /// (`docs/ghidra/functions/ps3-hdfury-eu/detonator-look.md`). `false` on 2048 and Omega,
    /// where only the circuits the title-wide fallback grades share it
    /// ([`crate::race::ZoneFallback::detonator_shares_billboards`]).
    pub detonator_shares_one_texture: bool,
    /// Whether that shared target draws the stage pass's equaliser bars from the music's
    /// held bands (`oag_raceplay::zone_equaliser`), rather than the bare grid. Read on HD
    /// (`docs/ghidra/functions/ps3-hdfury-eu/zone-equaliser.md`). Omega's frame reads the
    /// same `-508.0`/`526.0` pair but its loop is unread; 2048 carries neither: both draw
    /// the grid.
    pub zone_equaliser_bars: bool,
    /// Whether slot 8, the start gantry, is drawn as a card like the other slots
    /// instead of as a model stood on the track's mount.
    ///
    /// Pulse (both pressings), measured on PPSSPP: a GE dump draws the gantry as pass
    /// B into the 128 x 128 target, and the software renderer shows the board opaque.
    ///
    /// HD, measured on RPCS3 (Talon's Junction, `docs/rendering/start-gantry.md`,
    /// "Wipeout HD: the gantry is a card"): the frame's second 512 x 256 colour
    /// target is drawn with `321_go_64.gtf` (64 x 128 DXT5, 8 mips, trilinear)
    /// through a `texture * constant` program and the track's `billboard8` quad
    /// samples it through the lit track program. A lit `GO` read 132 of 255 against a
    /// full white from the model route, whose white sits above the bloom gate's knee
    /// and smears into a halo.
    pub gantry_card: bool,
    /// Whether the pass that draws slot 8's model into its card takes no light.
    ///
    /// HD, measured on RPCS3: the card passes are `TEX; MUL H0.xyz, H0, {1,1,1,1}`
    /// with no lighting term; the track's `billboard8` quad lights the card once,
    /// afterwards. Pulse, measured on PPSSPP (`pulse-card-verify`): `LIGHTINGENABLE`
    /// is 0 on every prim drawn into the 128 x 128 target in four dumps (three
    /// circuits and a second boot), `TEXFUNC` modulate, while the same frames' main
    /// pass has it set on part of its prims.
    pub card_unlit: bool,
    /// Whether every advert card (slots other than 8, which is `card_unlit`) is
    /// drawn with no lighting of its own, because the original's card passes are
    /// `TEX; MUL H0.xyz, H0, {1,1,1,1}` and nothing else: the track quad that shows
    /// the card lights it once. `false` draws a card through the stand-in key and
    /// fill rig.
    ///
    /// HD, measured on RPCS3 (Talon's Junction, four hooked frames over two boots):
    /// the frame next to the grid draws two 512 x 256 card targets (slots 7 and 8, 23
    /// and 19 passes); two frames with the craft among the hoardings draw four (10,
    /// 22, 42 and 46 passes). Every one of those 120 passes and the grid frame's 42
    /// has one of two fragment programs: `TEX H0.xyz; MUL H0.xyz, H0, {1,1,1,1}; MOV
    /// H0.w, 0` (opaque) or `TEX H0; MUL H0.xyz, H0, {1,1,1,1}; MOV H0.w, H0`
    /// (blended), the constant patched to one per draw. Pulse, measured on PPSSPP
    /// (`pulse-mount-11`): the advert passes run into the same 128 x 128 target as
    /// slot 8 and every prim of every run (slot 7 on `16_Track`'s home straight, four
    /// adverts near `01_Track`'s grid) has `LIGHTINGENABLE` 0.
    pub adverts_unlit: bool,
    /// What the target the cards are drawn into stores of a card's colour: HD's linear-light
    /// 5-6-5, Pulse's truncated gamma 5-6-5, or the full 8 bits. See [`CardStore`].
    pub card_store: CardStore,
    /// Ticks before the release at which the circuit's own start board (`3 2 1 GO`)
    /// plays frame 0, or `None` where the title's countdown entry is unread: the
    /// board's start then comes from its asset's own `GO` edge. The boards in
    /// [`Self::gantry_boards`] and [`Self::mode_gantries`] carry their own.
    ///
    /// HD: 180, read from the countdown's entry, which zeroes the slot 8 node
    /// 3.0 s before the release
    /// (`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`, "The circuit's own
    /// board").
    pub countdown_assembly_ticks: Option<u64>,
    /// The slot 8 boards whose countdown is their nodes' own motion, or `None` where
    /// the title has none. Any board not listed plays HD's clock, from
    /// [`Self::countdown_assembly_ticks`] or off its own `GO` edge.
    pub gantry_boards: Option<&'static [GantryBoard]>,
    /// The board slot 8 shows instead of the circuit's own, by race mode; empty
    /// where the title keeps one gantry for every mode. A mode this engine does not
    /// run yet is still listed, so the table is the title's whole mode vocabulary.
    pub mode_gantries: &'static [ModeGantry],
    /// What the gantry card holds under `graphics.advert_cards = off`, by board file.
    /// A board not listed is redrawn every frame.
    pub gantry_states: &'static [BoardStates],
    /// Where the numbers came from.
    pub origin: crate::Origin,
}

/// The order a title's advert pool is in when a colour slot draws from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourPool {
    /// The order is not measured: those slots stay undrawn and the load report
    /// names them.
    None,
    /// Shuffled by a fixed counter, the same at every load. Pulse.
    Counter,
    /// Shuffled from a seed the original takes off its application clock at each
    /// circuit load. Pure (`docs/ghidra/functions/psp-pure-usa/billboards.md`).
    Seeded,
}

/// What a card target stores of the colour drawn into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardStore {
    /// The full 8 bits per channel: where the card format is not measured.
    Rgba8,
    /// A 5-6-5 target holding linear light, so a card's colour reaches the track quad
    /// rounded to 31, 63 and 31 levels of linear light.
    ///
    /// HD, measured on RPCS3 (Chenghou Project; `start-gantry.md`, "The card is 5-6-5
    /// in linear light"): the quad draws read the 512 x 256 targets as `R5G6B5`
    /// (`fmt 0x1a429`), and a GDB read of the slot 8 card (`0x02ae0000`, pitch
    /// `0x400`, big-endian words) is the panel texture decoded to linear light and
    /// rounded to the nearest level: 85 to 90 % of its pixels equal that rounding
    /// (green 0.98 and blue 0.97 correlated), where ours kept the gamma texel at 8
    /// bits. The panel's red, 25 of 255, is 0.0098 linear, under a third of the first
    /// level, so most of it rounds to 0 and the quad's red reads about 13 lower.
    R5G6B5Linear,
    /// A 5-6-5 target holding gamma-encoded values, truncated to 5, 6 and 5 bits the way
    /// the PSP's GE writes a 16-bit target.
    ///
    /// Pulse, measured on PPSSPP (`start-gantry.md`, "Pulse's card is 5-6-5, truncated"):
    /// a GE dump of the grid shows every prim into the 128 x 128 target at `0x154000`
    /// with `FRAMEBUFPIXFORMAT` 0, and the dither matrix registers all zero.
    R5G6B5Gamma,
}

/// The states one gantry board shows, for a card drawn once per state
/// (`docs/rendering/advert-cards.md`, "The gantry under `off`"). **Chosen, not
/// measured**: a state is this project's reading of the board's own timeline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoardStates {
    /// The board's file name, matched without its directory and without case.
    pub board: &'static str,
    /// The states in ascending [`BoardState::from`] order, the first at 0.
    pub states: &'static [BoardState],
}

/// One state of a board: from where on its timeline it shows, and the frame that stands for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoardState {
    /// The gantry clock, in seconds, from which this state shows: a digit's own lit frame,
    /// the release for `GO`, a race-manager window's start.
    pub from: f32,
    /// The gantry clock the one frame is drawn at: a lit and complete frame of the state.
    pub hold: f32,
}

/// A mode board (Zone, Zone Battle, Detonator) has no digits: its parts fly in and stand.
/// The one state is the assembled board.
pub const MODE_BOARD_STATES: &[BoardState] = &[BoardState {
    from: 0.0,
    hold: 5.0,
}];

/// A start board whose countdown is its nodes' own motion, and where that timeline
/// stands against the release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GantryBoard {
    /// The model's archive path, spelled as a `trackstartup.xml` names one.
    pub entry: &'static str,
    /// Ticks before the release at which the board's frame 0 plays; from the release on its
    /// time is kept in HD's race-manager windows (`docs/rendering/start-gantry.md`, "2048's
    /// original countdown").
    pub assembly_ticks: u64,
}

/// A race mode that shows a start board of its own.
///
/// The ids are the executables' mode numbers (Omega `TrackStartup_Load`: `6` Zone,
/// `0xd` and `0x15` Zone Battle, `0xe` Detonator; 2048 `TrackStartup_Read`), and 2048
/// adds Combat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GantryMode {
    /// Zone.
    Zone,
    /// Zone Battle.
    ZoneBattle,
    /// Detonator.
    Detonator,
    /// 2048's Combat.
    Combat,
}

/// A mode's own start board.
///
/// **HD, measured on RPCS3 (Vineta K, one boot per mode):** `GetMode()` 6 shows a
/// board of its own before the release (a dark panel on which a loop icon
/// assembles from light pieces) where modes 3 and 8 show `3 2 1 GO`. Confidence 85
/// for "the mode picks another file"; the file is inferred (80) from the picture,
/// the names on the disc and the PS4 binary's mode table
/// (`docs/ghidra/functions/ps4-omega-eu/billboards.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeGantry {
    /// The mode that shows this board.
    pub mode: GantryMode,
    /// The model's archive path, spelled as a `trackstartup.xml` names one.
    pub entry: &'static str,
    /// Ticks before the release at which the board's frame 0 plays. HD: 180, read from
    /// the countdown's entry
    /// (`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`).
    pub assembly_ticks: u64,
    /// Whether the title's race manager keeps this board's time in HD's lap windows from the
    /// release on (same page, "The mode boards after the release"). `false` where the title's
    /// own code is unread: the board's timeline then runs on.
    pub race_windows: bool,
}

impl Adverts {
    /// The board `mode` shows on slot 8, or `None` where it keeps the circuit's own.
    #[must_use]
    pub fn mode_gantry(&self, mode: GantryMode) -> Option<ModeGantry> {
        self.mode_gantries.iter().copied().find(|g| g.mode == mode)
    }
}
