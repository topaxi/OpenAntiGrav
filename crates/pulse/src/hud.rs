//! The HUD's atlas and its five layouts.
//!
//! Entry names, in the [ADR-0022] sense: which files Pulse ships and what is in
//! each. Everything that *reads* them - the `<Image>`/`<Text>` widget model, the
//! `<Item>` offset handling, the draw list - is `oag_hud` and stays there,
//! because a second title with a different atlas would reuse all of it.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md

/// The archive entry holding the atlas every HUD sprite samples.
///
/// One texture serves **84 of the 110** `Src=` references across the five
/// layouts; the other 26 are `<Mode3D>` models (`missile_sight_outer` x8,
/// `leachbeam_sight` x8, `Pulse_Ready_Go` x4, `Cockpit_321GO` x4,
/// `missile_sight_inner` x2). It ships **twice** on the PSP disc, in `FE.wad`
/// and in `Data.wad`, byte-identical at 66,576 bytes.
///
/// The counts read `84 of the 100` and `16` until 2026-08-09; 84 + 16 = 100 is
/// arithmetic that agrees with itself and not with the disc.
pub const ATLAS: &str = r"Data\HUD\Textures\PulseHUD.mip";

/// The layout each mode this engine runs reads its HUD from, as
/// [`oag_title::Title::hud`] carries it.
///
/// The constants below are the same values, kept as named items because that is
/// where their evidence is written down; this is the table the engine reads.
///
/// **`speed_lap` is the time trial's, and that is measured rather than assumed**:
/// this disc ships no `SpeedLap_HUD.xml` - the name hashes to `1af0a646` and no
/// entry carries it - which is why `docs/ui/hud.md` counts five layouts for six
/// modes. HD ships a separate one, which is the divergence that made
/// `oag_title::HudLayouts` a type.
pub const LAYOUTS: &oag_title::HudLayouts = &oag_title::HudLayouts {
    arcade: layouts::ARCADE,
    time_trial: layouts::TIME_TRIAL,
    speed_lap: layouts::TIME_TRIAL,
    zone: layouts::ZONE,
    elimination: layouts::ELIMINATION,
    detonator: layouts::DETONATOR,
    zone_battle: layouts::TIME_TRIAL,
    split: None,
    split_layout: Some(r"Data\XML\SplitHud_Pulse.toml"),
    player_tags: Some(oag_title::player_tags::PlayerTags {
        layout: layouts::MP_TAG,
        law: oag_title::player_tags::TagLaw {
            near: None,
            full_to: 20.0,
            gone_at: 60.0,
            end_scale: 1.0,
            name_chars: None,
        },
    }),
    skins: &[],
};

/// The PS2 pressing's race HUD: the numbered layouts its one-person races load, and the text
/// builder that sets them on its frame buffer.
///
/// Every mode's constructor formats `Data\XML\<mode>_HUD%d.xml` with the view's number, `0`
/// for one person; the disc's unnumbered copies are the PSP's places, which only modes no
/// player reaches read (`docs/ghidra/functions/ps2-pulse-eu/hud-text.md`, "Which layout a race
/// loads").
pub const PS2: &oag_title::hud::PlatformHud = &oag_title::hud::PlatformHud {
    layouts: &oag_title::HudLayouts {
        arcade: layouts::ARCADE_PS2,
        time_trial: layouts::TIME_TRIAL_PS2,
        speed_lap: layouts::TIME_TRIAL_PS2,
        zone: layouts::ZONE_PS2,
        elimination: layouts::ELIMINATION_PS2,
        detonator: layouts::DETONATOR_PS2,
        zone_battle: layouts::TIME_TRIAL_PS2,
        ..*LAYOUTS
    },
    // The player answers 50 or 60 Hz at boot; ours is the 60 Hz console, whose movies it plays.
    art: &ps2_art([640, 448]),
    art_50hz: &ps2_art([512, 512]),
};

/// [`ART`] with its text set on a frame buffer of `raster` pixels.
const fn ps2_art(raster: [u16; 2]) -> oag_title::HudArt {
    oag_title::HudArt {
        raster_text: Some(oag_title::pre_race::Sourced::measured(
            oag_title::hud::RasterText {
                raster,
                grid: [640, 448],
            },
        )),
        ..*ART
    }
}

/// How Pulse's HUD sprites reach the screen, as [`oag_title::Title::hud_art`]
/// carries it.
///
/// All three rows are Pulse's own answers, which until 2026-08-25 were `const`s
/// inside `oag_hud` that every title was served. See
/// [`oag_title::HudArt`] for what each row is and for HD's disagreement on all
/// three.
pub const ART: &oag_title::HudArt = &oag_title::HudArt {
    // The layouts name `.mip` and this disc carries `.mip`. The PS2 pressing's
    // `.pct` rewrite is `crate::read_image`'s job and applies to every source.
    always_on: ALWAYS_ON,
    raster: true,
    ink_aligned_text: false,
    half_unit_glyph_quads: false,
    ceiled_pens: false,
    lit_alpha: None,
    text_shadow: None,
    text_outline_alpha: None,
    whole_pixel_text: None,
    raster_text: None,
    // Four instances of one corner-bracket model plus the closed box at the
    // middle, bound by `HudSight_Bind` (`0x0881b604`) in this order - which is
    // also the order `sight::BRACKET_ROTATIONS` is indexed by. See
    // `docs/ghidra/functions/psp-pulse-usa/lock-sight.md`.
    sights: &oag_title::hud::Sights::Brackets {
        brackets: [
            "missile_sight_1",
            "missile_sight_2",
            "missile_sight_3",
            "missile_sight_4",
        ],
        inner: "missile_sight_inner",
        // The LeachBeam's own four, all four instancing
        // `Data\HUD\leachbeam_sight.vex` - a hollow arrowhead - and bound by the
        // same slot run at `+0x108` … `+0x114`. No inner: only the Missile gets
        // a closed box.
        leach: Some([
            "leachbeam_sight_1",
            "leachbeam_sight_2",
            "leachbeam_sight_3",
            "leachbeam_sight_4",
        ]),
    },
    pickup_backdrop_colour: Some(PICKUP_BACKDROP_COLOUR),
    pickup_colours: Some(PICKUP_COLOURS),
    pickup_fade: Some(oag_title::hud::PickupFade {
        rate_percent: PICKUP_FADE_RATE_PERCENT,
        size_pulse: true,
    }),
    // Pulse's icons are `<Image>` sprites (`pickup_icon_name`'s `<Type>Icon`),
    // not `<Mode3D><Model>`s - this field is Pure's own dialect.
    pickup_icon_models: None,
    pickup_icon_backdrop_model: None,
    bar_models: None,
    time_ladder_captions: None,
    // Pulse names a widget per weapon (`pickup_icon_name`) - this field is
    // 2048's own dialect, one widget with a rewritten UV.
    pickup_icon_uv: None,
    pad_refused_uv: None,
    state_widgets_2048: false,
    total_counts_up: false,
    ship_logos: &[],
    shield_drain_widget: None,
    // Zone's speed-class line, read off `FUN_0881ad10` (`Hud_UpdateZoneSpeedClass`).
    zone_speed_classes: Some(ZONE_SPEED_CLASSES),
    zone_score: oag_title::ZoneScore::Authored,
    zone_medal_badge: None,
    // Pulse's own reference frame reads `100%`. See `oag_title::HudArt::shield_percent`.
    shield_percent: true,
    // Read off `FUN_0881a3e0`: the speed over `700.0`, then the bar's `0.04` floor.
    speed_full_kmh: 700,
    // Measured: every one of Pulse's own language plugins names
    // `<Font><Values name="HUD" ...Src="...\PulseHud.fnt">` and `HUDSmall`
    // -> `small.fnt` - see `oag_ui::language::roles`' own doc table (role
    // spelling is the format's, not one plugin's; `PI012` is English only on
    // the USA pressing per `oag_ui::language`'s module doc, so this cites the
    // role rather than one plugin id). See `oag_title::HudArt::hud_font_role`.
    hud_font_role: "HUD",
    hud_small_font_role: Some("HUDSmall"),
    // Measured: `PlayerStatus_Update` leaves the clock target at -1 outside Time Trial,
    // Speed Lap, Free Play and Multiplayer Time Trial, and `Hud_UpdateTimeCluster` hides
    // both widgets on it. Seen on a live Eliminator frame. See
    // `oag_title::HudArt::total_time_timed_modes_only`.
    total_time_timed_modes_only: true,
    total_time_hundredths: false,
    kill_column: true,
    message_slots: true,
    // Measured: `Hud_UpdateMessages` (`0x0881f148`), `Craft_UpdateLapProgress`
    // (`0x08842a18`) and `Hud_UpdateTimeDiff` (`0x0881f890`), read 2026-10-12 -
    // `docs/ghidra/functions/psp-pulse-usa/hud-message-triggers.md`.
    lap_hud: Some(oag_title::lap_hud::LapHud {
        perfect_lap: "IG_HUD_PLAP",
        new_lap_record: "IG_HUD_NEWLAP_REC",
        final_lap: "IG_HUD_FIN_LAP",
        record_line_in_time_trial: true,
        // `FUN_08829778` (`0x08829778`) plays `PERFECT_LAP` off `craft+0x860 & 0x200000`,
        // the bit `Craft_UpdateLapProgress` sets with the line. `NEW_LAP_REC` sits in
        // Pulse's speech banks and no code in the executable names it (a string census).
        voices: oag_title::lap_hud::LapVoices {
            perfect_lap: Some("PERFECT_LAP"),
            new_lap_record: None,
        },
        race_voices: None,
        speed_lap_medal: None,
        tint: oag_title::lap_hud::MessageTint::GoodBad,
        gap: oag_title::lap_hud::SplitGapRule {
            text: oag_title::lap_hud::GapText::Signed,
            green_hold_needs_first_place: true,
            count_up_alone_in_timed_modes: false,
            stamps_need_two_live: false,
            splits_per_lap: 1,
            table_crossings: 21,
        },
    }),
    incoming_warnings: true,
    wrong_way: oag_title::hud::WrongWayArt::LINEAGE,
    runtime: None,
    lap_one_shift: Some(oag_title::hud::LapOneShift {
        widgets: &["LapOf", "Lap Outof"],
        dx: -17,
    }),
    trailing_one_shift: None,
    // Measured: `FUN_0881a3e0` (speed) and `Hud_UpdateEnergyBar` (shield), see
    // `docs/ghidra/functions/psp-pulse-usa/hud-bar-tip.md`.
    bar_tip: Some(oag_title::hud::BarTip {
        floor_permille: 40,
        span_permille: 960,
        tip_dx: -6,
        idle_kmh: 5,
        bars: &[
            oag_title::hud::TipBar {
                fill: "SpeedBar",
                mark: "SpeedBarMark",
                text: "SpeedBarText",
                source: oag_title::hud::TipSource::Speed,
            },
            oag_title::hud::TipBar {
                fill: "ShieldBar",
                mark: "ShieldBarMark",
                text: "ShieldBarText",
                source: oag_title::hud::TipSource::Shield,
            },
        ],
    }),
    // Measured live on PPSSPP, `docs/ghidra/functions/psp-pulse-usa/hud-boost-smear.md`: the copy
    // count `0x0881c2cc`-`0x0881c3b0`, the 10 and the stamp `0x0881a4e4`-`0x0881a530`, the copies'
    // shifts `0x088a8688`-`0x088a86f8`.
    boost_smear: Some(oag_title::hud::BoostSmear {
        peak: 10,
        centre: [240, 136],
        stamp: "SpeedBar",
    }),
    // Measured at the draw call on PPSSPP, `docs/ghidra/functions/psp-pulse-usa/shield.md`, "The
    // absorb flash at the draw call": the fill's stencil replace with reference `0xff`.
    absorb_glow: Some(oag_title::hud::AbsorbGlow {
        fill: "ShieldBar",
        value: 0xff,
    }),
    // Nobody has read a sway in this title's `Hud_Update`: the HUD stays fixed.
    sway: None,
    // The disc authors no `Safe Area Setting` (`docs/formats/hd-hud.md`, "SCREEN SIZE on every
    // title"), so the shared slider stands in, drawn 1:1 until the player moves it.
    safe_area: Some(oag_title::pre_race::Sourced::chosen(
        oag_title::hud::SafeArea::SHARED,
    )),
    // `Additional_Definition.xml`'s `List name="Dynamic HUD" global="Dynamic HUD"
    // Default="FE_DEFAULT"` on the PSP discs (USA and EU), read off the disc; the PS2 executable
    // carries the string and the same menu is assumed (one definition for both pressings).
    // `FE_OFF` clears the HUD's shown byte, which removed every HUD element from a running frame
    // (`docs/ghidra/functions/psp-pulse-usa/now-playing.md`); `FE_CONCAVE` bends it, and
    // `FE_DEFAULT` bends it in the cockpit view only, both seen live on PPSSPP
    // (`docs/ghidra/functions/psp-pulse-usa/hud-game-options.md`).
    dynamic_hud: Some(oag_title::pre_race::Sourced::measured(
        oag_title::hud::DynamicHudList {
            entries: &["FE_DEFAULT", "FE_CONCAVE", "FE_FLAT", "FE_OFF"],
            off: "FE_OFF",
            default_bends_in_cockpit: true,
        },
    )),
    // **Chosen, not measured.** Neither disc authors an indicator (census in
    // `docs/architecture/asset-layers.md`); the names follow HD's and the layout
    // and art are this project's own fallback, `assets/fallback/`.
    resume_countdown: oag_title::hud::ResumeCountdown::Authored,
    // Read off `Hud_UpdateCountdownFade` and one GE list dump.
    start_countdown: Some(oag_title::hud::StartCountdown::Digits(
        oag_title::hud::DigitCountdown {
            pass: oag_title::hud::CountdownPass {
                fov_y: 1.0,
                near: 20.0,
                far: 100.0,
            },
            art_zero_tick: 91,
            ring_first_tick: 92,
            ring_fade_tick: 271,
            hidden_tick: 331,
            ring_rgb: [23, 5, 5],
        },
    )),
    assist: Some(oag_title::hud::AssistIndicator {
        background: "AssistIndicatorBG",
        main: "AssistIndicatorMain",
        left: &["AssistIndicatorLeft", "AssistIndicatorLeftBig"],
        right: &["AssistIndicatorRight", "AssistIndicatorRightBig"],
        fragment: Some("Data\\XML\\HUD_assist_indicator.xml"),
    }),
    span: oag_title::hud::span::SpanLimits::PLAIN,
};

/// The layout constant substituted for the pickup backdrop's authored colour.
///
/// # Why a substitution is needed at all
///
/// **Drawing the backdrop and its icon exactly as this disc authors them
/// produces an opaque white hexagon with the icon invisible inside it**, and
/// that is not a bug in the reader - it is what the shipped data says,
/// measured:
///
/// - `PickupBackground` samples a **filled hexagon whose alpha is 255** across
///   2,424 of its 2,492 opaque pixels, and `TurboIcon` samples a glyph in the
///   same white with antialiased edges. Both are pure white masks; all the
///   colour is meant to come from the tint.
/// - Both are authored `Color="FEConst->HudColour1"`, and `HudColour1` is
///   `0xFFFFFFFF` - **opaque white**.
///
/// So an opaque white hexagon is drawn and then an opaque white glyph is drawn
/// on top of it, and the second is invisible against the first. The original
/// plainly does not look like that, so **it must set at least one of the two
/// colours at runtime** - which is unrecovered. `0x0883b3b8` is the known place
/// the runtime reaches into these widgets (it forces the icon id) and is where
/// to look.
///
/// # What is substituted, and why this one
///
/// `HudBGColour`, the only background colour the layout defines - `0x40000000`,
/// a quarter-alpha black - applied to the backdrop while the icon keeps its
/// authored white. **Every value still comes off the player's own disc**; what
/// is ours is the choice of which constant, and it is flagged here rather than
/// hidden. The precedent is the front end's title colour, substituted the same
/// way and for the same reason while the widget behind it is unbuilt - see
/// `docs/ui/menus-original.md`.
///
/// # And it is Pulse's answer, not the dialect's
///
/// A `const` in `oag_hud` until 2026-08-25, applied to every title. HD
/// authors `PickupBackground` as a hexagon **outline** rather than a filled
/// one, so its icon is legible in the colour its own layout gives it, and
/// Pulse's substitution turned HD's backdrop into a quarter-alpha smudge. See
/// [`oag_title::HudArt::pickup_backdrop_colour`].
///
/// Recorded in `docs/gameplay/pickups.md`. The recovered per-weapon words in
/// [`PICKUP_COLOURS`] cover all thirteen Pulse weapons, so this constant is
/// now only the fallback for a weapon with no row.
pub const PICKUP_BACKDROP_COLOUR: &str = "HudBGColour";

/// `Hud_UpdatePickupWidgets`' timer rate: `T` advances by `dt * 1.2` per update. Measured live
/// (`T` grew `0.0200..0.0202` per update at `dt` `0.0160..0.0175` s), confidence 90; see
/// `docs/ghidra/functions/psp-pulse-usa/pickup-colour.md`. The PS2 pressing shares [`ART`],
/// so it **inherits** this from PSP.
pub const PICKUP_FADE_RATE_PERCENT: u16 = 120;

/// The pickup backdrop's own colour word, per weapon, as `Hud_UpdatePickupWidgets`
/// (`0x0881cdc4`) reads it from the 14-row widget table at `0x08ab0844`.
///
/// Recovered from `BOOT.BIN`, not sampled off frames: each word is
/// `0xAARRGGBB` and **translucent** (alpha `0x80`), so `oag_hud` draws the
/// backdrop source-over and the scene shows through the hexagon. Three
/// groups: pink `0x80BE1E69` for the eight attack weapons, green `0x801CBC1C`
/// for Turbo, Shield and Autopilot, blue `0x802B1CBC` for Bomb and Mine. The
/// icon stays white. Verified live on all 13 held ids, confidence 92; see
/// `docs/ghidra/functions/psp-pulse-usa/pickup-colour.md`.
///
/// The PS2 pressing reads this same table: its HUD art is this crate's
/// [`ART`], and PS2 has no value of its own, so it is **inherited from PSP**.
///
/// The word is the held strength: `oag_hud::pickup_fade` scales it by the eased overshoot on a
/// grant, holds it after use, and fades it back out (law and live evidence in the same page,
/// confidence 90).
///
/// Positional rather than keyed by `oag_tables::weapons::Weapon`: this crate
/// is deliberately tables only, with no non-test edge to `oag-formats` (see
/// this file's `Cargo.toml`), so the index is a data contract with
/// `oag_hud` - which does own that dependency - the same way
/// [`oag_title::HudArt::pickup_colours`] documents it.
pub const PICKUP_COLOURS: [Option<u32>; 14] = {
    const PINK: Option<u32> = Some(0x80BE_1E69);
    const GREEN: Option<u32> = Some(0x801C_BC1C);
    const BLUE: Option<u32> = Some(0x802B_1CBC);
    [
        PINK,  // Rocket
        PINK,  // Missile
        PINK,  // Quake
        PINK,  // Cannon
        GREEN, // Turbo
        GREEN, // Shield
        GREEN, // Autopilot
        PINK,  // Plasma
        BLUE,  // Bomb
        BLUE,  // Mine
        PINK,  // LeachBeam
        PINK,  // Repulser
        PINK,  // Shuriken
        // Pure's weapon; no Pulse table authors it, so no Pulse pad hands one out.
        None, // Disruptor
    ]
};

/// The sprite widgets Pulse draws whenever its HUD is up.
///
/// The two bars, their backgrounds, their end marks and the time icon. What is
/// left in the layouts is a warning, an opponent tag or a mode-specific piece,
/// none of which has anything driving it - see `docs/ui/hud.md`. The pickup
/// widgets are the exception and are **not** here, because they are conditional
/// on what the craft is holding rather than always on.
pub const ALWAYS_ON: &[&str] = &[
    "SpeedBarBg",
    "ShieldBarBg",
    "SpeedBar",
    "ShieldBar",
    "SpeedBarMark",
    "ShieldBarMark",
    "TimeIcon",
    // Our Detonator layout's empty gauge segments.
    "EmpBack_0",
    "EmpBack_1",
    "EmpBack_2",
    "EmpBack_3",
    "EmpBack_4",
    "EmpBack_5",
    "EmpBack_6",
    "EmpBack_7",
    // The same layout's clip frame.
    "ClipBack",
];

/// Zone's speed-class line, `SpeedClass` and the `SpeedClassTxt` caption over it.
///
/// **Keyed on the zone, not on a stage:** `FUN_0881ad10` (`Hud_UpdateZoneSpeedClass`,
/// `Hud_Update` flag `0x20`) walks the zone counter (`PLAYER_HUD+0x1c`) down ten
/// thresholds and writes the matching string into `SpeedClass` every frame. The
/// ids are the string table's, which is why `Venom`, `Flash`, `Rapier` and
/// `Phantom` are literals: the disc's code passes those four names straight, so
/// they print as written whatever the language. The same ten names HD's ladder
/// carries (`oag_hd::hud::ZONE_SPEED_CLASSES`), here on different zones.
///
/// From zone 35 the line reads `MSC_ZEN` and the code overwrites `SpeedClassTxt`
/// with an empty string. Confidence 90: the thresholds are the disassembly's,
/// zone 8 reads `sub-rapier` and zone 50 shows no caption on the Zone pairs.
/// See `docs/ghidra/functions/psp-pulse-usa/zone-speed-class.md`.
pub const ZONE_SPEED_CLASSES: &oag_title::ZoneSpeedClasses = &oag_title::ZoneSpeedClasses {
    ids: &[
        Some("MSC_SVENOM"),
        Some("Venom"),
        Some("MSC_SFLASH"),
        Some("Flash"),
        Some("MSC_SRAPIER"),
        Some("Rapier"),
        Some("MSC_SPHANTOM"),
        Some("Phantom"),
        Some("MSC_SPPHANTOM"),
        Some("MSC_ZEN"),
    ],
    rung_zones: Some(&[0, 2, 3, 5, 7, 12, 14, 20, 22, 35]),
    caption_hidden_from_zone: Some(35),
    names_zone_zero: false,
};

/// The five shipped layouts, by race mode.
///
/// Widget counts are `<Image>` plus `<Text>`, measured off the USA PSP disc and
/// pinned in `crates/raceplay/tests/hud_layout_ground_truth.rs`. Most widgets are
/// inactive in any given frame, so these are sizes of the layout rather than of
/// what is on screen.
pub mod layouts {
    /// Single race and tournament: 35 images, 35 texts, 11 models.
    pub const ARCADE: &str = r"Data\XML\Arcade_HUD.xml";
    /// Eliminator: 33 images, 35 texts, 11 models.
    pub const ELIMINATION: &str = r"Data\XML\Elimination_HUD.xml";
    /// The field strip a FURY Eliminator adds down the left of [`ELIMINATION`]: this project's
    /// own fragment, answered by the fallback layer (`assets/fallback/Data/XML/`).
    pub const FIELD_STRIP: &str = r"Data\XML\HUD_field_strip.xml";
    /// Time trial and speed lap: 10 images, 25 texts, 2 models.
    pub const TIME_TRIAL: &str = r"Data\XML\TimeTrial_HUD.xml";
    /// Ours, not the disc's: Pulse ships no Detonator. A whole layout of this project's with an
    /// EMP gauge and the clip, a mod's fallback entry (`docs/gameplay/detonator-pulse.md`, "The
    /// HUD").
    pub const DETONATOR: &str = r"Data\XML\DetonatorLayouts_Pulse\Detonator_HUD.xml";
    /// [`DETONATOR`] in the PS2 disc's 640x448 grid.
    pub const DETONATOR_PS2: &str = r"Data\XML\DetonatorLayouts_Pulse\Detonator_HUD_PS2.xml";
    /// Zone mode: 7 images, 24 texts, 2 models.
    pub const ZONE: &str = r"Data\XML\Zone_HUD.xml";
    /// [`ARCADE`] as the PS2's one-person race loads it: its columns 16 units further in and
    /// its small text at `0.8`.
    pub const ARCADE_PS2: &str = r"Data\XML\Arcade_HUD0.xml";
    /// [`ELIMINATION`] as the PS2's one-person race loads it.
    pub const ELIMINATION_PS2: &str = r"Data\XML\Elimination_HUD0.xml";
    /// [`TIME_TRIAL`] as the PS2's one-person race loads it.
    pub const TIME_TRIAL_PS2: &str = r"Data\XML\TimeTrial_HUD0.xml";
    /// [`ZONE`] as the PS2's one-person race loads it.
    pub const ZONE_PS2: &str = r"Data\XML\Zone_HUD0.xml";
    /// Multiplayer tag: no images, 8 texts, no models - the floating name tags
    /// and nothing else.
    pub const MP_TAG: &str = r"Data\XML\MPTag_HUD.xml";
}
