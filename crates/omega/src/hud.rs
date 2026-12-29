//! Omega's in-race HUD: HD's eighteen-layout dialect, read off Omega's own
//! `Data\XML\*_HUD.xml` and `.gnf` atlases.
//!
//! # What this module replaces
//!
//! Until 2026-10-06 this module said Omega ships no per-mode composition and
//! carried one unread placeholder entry. **That was wrong, and the cause was a
//! truncated census**: `scripts/psarc.py` split a PS4 manifest on `\n`, but a
//! PS4 `.psarc` separates paths with NUL, so its listing came back as one
//! giant entry and a search for `arcade_hud.xml` found nothing. `data00.psarc`
//! ships the whole HD root set (`Data\XML\Arcade_HUD.xml`, `Elimination_HUD.xml`,
//! `TimeTrial_HUD.xml`, `SpeedLap_HUD.xml`, `Zone_HUD.xml`), and each composes
//! from the same file counts HD's does (17, 15, 14, 15, 5) with nothing missing
//! and nothing skipped (`crates/raceplay/tests/omega_hud_ground_truth.rs`).
//!
//! # Which set a race reads: measured for the single-player managers
//!
//! `eboot.bin` (Ghidra `/omega/eboot-ps4-omega-eu.bin`) names these literals,
//! and the data xrefs from the single-player race managers are:
//!
//! | Layout | Referenced by |
//! | --- | --- |
//! | `Data\XML\Arcade_HUD.xml` | `RaceManager_ConstructArcadeHud` (`0x0129c58f`), the default branch of its "HUD Style" check; also `DemoRaceManager_Construct`, `MPTimeTrialRaceManager_Construct` |
//! | `Data\XML\TimeTrial_HUD.xml` | `SPTimeTrialRaceManager_Construct`, `SPFreePlayRaceManager_Construct`, `AIBatchRaceManager_Construct` |
//! | `Data\XML\SpeedLap_HUD.xml` | `SPTimeTrialRaceManager_Construct` (both files, picked by a runtime flag, as on 2048) |
//! | `Data\XML\Zone_HUD.xml` | `SPZoneRaceManager_Construct` |
//! | `Data\XML\Elimination_HUD.xml` | `SPEliminationRaceManager_Construct`, `MPEliminationRaceManager_Construct` |
//!
//! The "HUD Style" setting chooses `wo3_HUD\` (value `WIP3OUT`), `2097_HUD\`
//! or the bare root; the bare root is the default and is what this table
//! reads, as HD's does. **The `2048_hud\` set is reached through virtual
//! methods only** (`FUN_015ae4d0`, `FUN_015ac880`, no direct caller), which is
//! this title's 2048-lineage managers; which race selects them is not read, so
//! the circuit's directory chooses ([`LAYOUTS_2048`], `crate::race::LINEAGES`,
//! as `DEFAULTS`' particle directory is chosen). See
//! `docs/ghidra/functions/ps4-omega-eu/race-hud-selection.md`.
//!
//! # Art
//!
//! Every atlas a root layout names (`.gtf`/`.mip` in the XML) ships as `.gnf`
//! under `Data\HUD\Textures\`, BC7, and the layouts are authored in Omega's own
//! pixel sizes (`fury_hud` is 2048 square here against HD's 1024, and the XML's
//! UVs reach 2010 against HD's 1005). **The rows are top-down: decoded straight
//! out of `gnf::Texture::decode` they equal HD's `.gtf` as `oag_hud::sprite`
//! draws it (reversed), mean absolute difference 0.02-0.7 of 255.** So unlike
//! the eight front-end `.gnf` of `FrontEnd::bottom_up_gnf`, no HUD atlas needs a
//! row reversal; see `docs/formats/omega-status.md`.

/// The layout each mode reads, [`oag_title::Title::hud`].
pub const LAYOUTS: &oag_title::HudLayouts = &oag_title::HudLayouts {
    skins: SKINS,
    ..BASE
};

/// The disc's `HUD Style` list (`HD`, `2097`, `WIP3OUT`; default `HD`) with the roots
/// Omega's race managers load for each.
///
/// **Read off `eboot.bin`'s `*_HUD.xml` literals** (`strings`, 2026-10-16): unlike HD's,
/// Omega names all five modes in both retro skins, `Elimination` included, and the
/// skinned split pairs of both cuts, Eliminator pairs too. Mode-for-mode this is the
/// shape `RaceManager_ConstructArcadeHud` reads for Arcade
/// (`docs/ghidra/functions/ps4-omega-eu/race-hud-selection.md`); the other managers'
/// branches are read off the literals alone, **confidence 70**. The loyalty figures are
/// the `PI_HUD` rows' (`definition.xml`, base and patch), the same as HD's.
pub const SKINS: &[oag_title::HudSkin] = &[
    oag_title::HudSkin {
        name: "HD",
        label_id: None,
        layouts: &BASE,
        font_role: None,
        art: None,
        loyalty: 0,
        grid: None,
        font_file: None,
        default_where_shared: false,
    },
    oag_title::HudSkin {
        name: "2097",
        label_id: None,
        layouts: &oag_title::HudLayouts {
            arcade: r"Data\XML\2097_HUD\Arcade_HUD.xml",
            time_trial: r"Data\XML\2097_HUD\TimeTrial_HUD.xml",
            speed_lap: r"Data\XML\2097_HUD\SpeedLap_HUD.xml",
            zone: r"Data\XML\2097_HUD\Zone_HUD.xml",
            elimination: r"Data\XML\2097_HUD\Elimination_HUD.xml",
            split: Some(SPLIT_2097),
            ..BASE
        },
        font_role: Some("2097HUD"),
        art: Some(&RETRO_ART),
        loyalty: 6000,
        grid: None,
        font_file: None,
        default_where_shared: false,
    },
    oag_title::HudSkin {
        name: "WIP3OUT",
        label_id: None,
        layouts: &oag_title::HudLayouts {
            arcade: r"Data\XML\wo3_HUD\Arcade_HUD.xml",
            time_trial: r"Data\XML\wo3_HUD\TimeTrial_HUD.xml",
            speed_lap: r"Data\XML\wo3_HUD\SpeedLap_HUD.xml",
            zone: r"Data\XML\wo3_HUD\Zone_HUD.xml",
            elimination: r"Data\XML\wo3_HUD\Elimination_HUD.xml",
            split: Some(SPLIT_WO3),
            ..BASE
        },
        font_role: Some("wo3HUD"),
        art: Some(&RETRO_ART),
        loyalty: 10000,
        grid: None,
        font_file: None,
        default_where_shared: false,
    },
];

/// [`ART`] for the retro skins: the same sprite, font and sight rules, without the default
/// skin's runtime shield and lap-arc readings, which the retro layouts do not author
/// (`oag_title::HudSkin::art`).
const RETRO_ART: oag_title::HudArt = oag_title::HudArt {
    incoming_warnings: false,
    wrong_way: oag_title::hud::WrongWayArt::VITA,
    runtime: None,
    lap_one_shift: None,
    trailing_one_shift: None,
    lit_alpha: None,
    // Unmeasured on the retro skins (`hd-hud-leftovers` item 3 asks it): no shadow, authored quads.
    text_shadow: None,
    text_outline_alpha: None,
    whole_pixel_text: None,
    raster_text: None,
    half_unit_glyph_quads: false,
    ceiled_pens: false,
    bar_tip: None,
    boost_smear: None,
    absorb_glow: None,
    // `Score` is authored right-aligned here and the original leaves it where it is.
    zone_score: oag_title::ZoneScore::Authored,
    zone_medal_badge: None,
    span: oag_title::hud::span::SpanLimits::PLAIN,
    ..*ART
};

/// The `2048_hud\` set Omega ships beside HD's roots, read by a race on a 2048-era circuit
/// ([`crate::race::LINEAGES`]).
///
/// The executable names `Data\XML\2048_hud\Arcade_HUD.xml` and `Zone_HUD.xml` in managers it
/// reaches only through virtual dispatch (`docs/ghidra/functions/ps4-omega-eu/race-hud-selection.md`);
/// the other three files are 2048's own roots at the same names (the Vita's race managers, same
/// page). Which circuits select it is the Race Box's `GAME MODE`, which our one circuit list
/// stands in for by the circuit's directory.
pub const LAYOUTS_2048: &oag_title::HudLayouts = &oag_title::HudLayouts {
    arcade: r"Data\XML\2048_hud\Arcade_HUD.xml",
    time_trial: r"Data\XML\2048_hud\SpeedLap_TimeTrial_HUD.xml",
    speed_lap: r"Data\XML\2048_hud\SpeedLap_HUD.xml",
    zone: r"Data\XML\2048_hud\Zone_HUD.xml",
    elimination: r"Data\XML\2048_hud\Elimination_HUD.xml",
    detonator: r"Data\XML\Detonator_HUD.xml",
    zone_battle: r"Data\XML\Duel_HUD\Duel_HUD.xml",
    split: None,
    split_layout: Some(r"Data\XML\SplitHud_2048.toml"),
    player_tags: None,
    skins: &[],
};

/// [`ART`] for the `2048_hud\` set: 2048's dialect (always-on sprites, `%` on the shield,
/// hundredths on TOTAL, its own font role and no shield or lap arcs, which that set does not
/// author) over Omega's own executable readings (the message drain, `lap_hud`, the sway).
///
/// **2048's values are inherited, checked against Omega's files** for every widget name they
/// carry (`omega_2048_mode_hud_names_are_authored_by_its_layouts`); the dialect is selected by
/// widget names, so Omega's copy of the set runs the same code. The held icon is Omega's own read
/// ([`PICKUP_ICON_UV_2048`]). **Not carried**: 2048's state-gated widgets
/// (`state_widgets_2048`, unread on Omega) and its `assist` icon, so Pilot Assist draws nothing
/// yet. **Chosen, not measured**: `speed_full_kmh` stays at Omega's value.
pub const ART_2048: &oag_title::HudArt = &oag_title::HudArt {
    always_on: ALWAYS_ON_2048,
    ink_aligned_text: false,
    half_unit_glyph_quads: false,
    ceiled_pens: false,
    lit_alpha: None,
    text_shadow: None,
    pickup_colours: None,
    pickup_fade: None,
    pickup_icon_uv: Some(PICKUP_ICON_UV_2048),
    pad_refused_uv: None,
    shield_percent: true,
    // Inherited from 2048, Omega's HUD update unread: its `2048_hud\` damage indicator
    // authors the same widget (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "The HUD").
    shield_drain_widget: Some("ManualShield"),
    hud_font_role: "2048HUD",
    hud_small_font_role: None,
    total_time_hundredths: true,
    runtime: None,
    assist: None,
    // Unread for the 2048-lineage layout: drawn as authored.
    zone_score: oag_title::ZoneScore::Authored,
    zone_medal_badge: None,
    total_counts_up: true,
    span: oag_title::hud::span::SpanLimits::PLAIN,
    ..*ART
};

/// `PickupIcon`'s per-weapon source rectangle in `2048_hud\texture\HUD_2048.gnf` pixels,
/// [`oag_title::HudArt::pickup_icon_uv`] for [`ART_2048`].
///
/// **Omega's executable carries 2048's own table** (patch `0x018a2e00`, base `0x0183d0b0`, ids
/// 1..11, byte for byte [`oag_2048::hud::PICKUP_ICON_UV`]) **and doubles each value** before it
/// writes the widget's rect, onto an atlas twice the Vita's. Confidence 90, read statically;
/// `docs/ghidra/functions/ps4-omega-eu/omega-pickup-table.md`, "The 2048-mode icon rects".
pub const PICKUP_ICON_UV_2048: [Option<[u16; 4]>; 14] = doubled(oag_2048::hud::PICKUP_ICON_UV);

const fn doubled(mut table: [Option<[u16; 4]>; 14]) -> [Option<[u16; 4]>; 14] {
    let mut i = 0;
    while i < table.len() {
        if let Some([u, v, w, h]) = table[i] {
            table[i] = Some([u * 2, v * 2, w * 2, h * 2]);
        }
        i += 1;
    }
    table
}

/// The sprite widgets the Vita's 2048 HUD keeps up on every frame of every state captured
/// (`oag_2048::hud::ALWAYS_ON`, `docs/formats/2048-hud.md`), duplicated here because Omega's
/// copy of the set is checked against its own files.
const ALWAYS_ON_2048: &[&str] = &[
    "ThrustBarBG",
    "EnergyBgFrame",
    "EnergyBg",
    "EnergyBar",
    "EnergyBarDelay",
    "ZoneCounterBG",
    // `docs/ghidra/functions/ps4-omega-eu/hud-radar.md`.
    "Radar",
    "PlayerDot",
    // Detonator's static frames under the bare Omega root a 2048-lineage circuit raced
    // as Detonator draws (`oag_hd::hud::ALWAYS_ON`).
    "DetonatorStageParent",
    "BulletBack",
    "EMPBack",
];

/// The default skin's roots with no skin list, what every other skin overrides.
const BASE: oag_title::HudLayouts = oag_title::HudLayouts {
    arcade: r"Data\XML\Arcade_HUD.xml",
    time_trial: r"Data\XML\TimeTrial_HUD.xml",
    speed_lap: r"Data\XML\SpeedLap_HUD.xml",
    zone: r"Data\XML\Zone_HUD.xml",
    elimination: r"Data\XML\Elimination_HUD.xml",
    detonator: r"Data\XML\Detonator_HUD.xml",
    zone_battle: r"Data\XML\Duel_HUD\Duel_HUD.xml",
    split: Some(SPLIT),
    split_layout: None,
    player_tags: None,
    skins: &[],
};

/// The 2097 skin's split pairs, both cuts.
const SPLIT_2097: oag_title::hud::SplitLayouts = oag_title::hud::SplitLayouts {
    arcade: [
        "Data/xml/2097_hud/splitscreen_hud/splitscreen_hud_0.xml",
        "Data/xml/2097_hud/splitscreen_hud/splitscreen_hud_1.xml",
    ],
    elimination: [
        "Data/xml/2097_hud/splitscreen_hud/splitscreen_elimination_hud_0.xml",
        "Data/xml/2097_hud/splitscreen_hud/splitscreen_elimination_hud_1.xml",
    ],
    view_height: 540,
    vertical: Some(oag_title::hud::VerticalLayouts {
        arcade: [
            "Data/xml/2097_hud/splitscreen_hud/vert_splitscreen_hud_0.xml",
            "Data/xml/2097_hud/splitscreen_hud/vert_splitscreen_hud_1.xml",
        ],
        elimination: [
            "Data/xml/2097_hud/splitscreen_hud/vert_splitscreen_elimination_hud_0.xml",
            "Data/xml/2097_hud/splitscreen_hud/vert_splitscreen_elimination_hud_1.xml",
        ],
        view_width: 960,
    }),
};

/// The Wipeout 3 skin's split pairs, both cuts.
const SPLIT_WO3: oag_title::hud::SplitLayouts = oag_title::hud::SplitLayouts {
    arcade: [
        "Data/xml/wo3_hud/splitscreen_hud/splitscreen_hud_0.xml",
        "Data/xml/wo3_hud/splitscreen_hud/splitscreen_hud_1.xml",
    ],
    elimination: [
        "Data/xml/wo3_hud/splitscreen_hud/splitscreen_elimination_hud_0.xml",
        "Data/xml/wo3_hud/splitscreen_hud/splitscreen_elimination_hud_1.xml",
    ],
    view_height: 540,
    vertical: Some(oag_title::hud::VerticalLayouts {
        arcade: [
            "Data/xml/wo3_hud/splitscreen_hud/vert_splitscreen_hud_0.xml",
            "Data/xml/wo3_hud/splitscreen_hud/vert_splitscreen_hud_1.xml",
        ],
        elimination: [
            "Data/xml/wo3_hud/splitscreen_hud/vert_splitscreen_elimination_hud_0.xml",
            "Data/xml/wo3_hud/splitscreen_hud/vert_splitscreen_elimination_hud_1.xml",
        ],
        view_width: 960,
    }),
};

/// The two-player split-screen layouts Omega ships, the same four files HD and 2048
/// ship (`splitscreen_hud_{0,1}.xml` and `splitscreen_elimination_hud_{0,1}.xml`): one
/// 1920x1080 layout per player, the second the first shifted 540 down. **Wired the
/// way HD's are** (`oag_hd::hud::SPLIT`), whose HUD grid Omega shares; the row is
/// **ported**, and looked at on 2026-10-13: a two-view Single Race on
/// `data/extracted/ps4` draws each player's own layout in its half. The four roots
/// are also checked to compose to the sprites HD's do, in
/// `crates/game/tests/split_hud_ground_truth.rs`.
pub const SPLIT: oag_title::hud::SplitLayouts = oag_title::hud::SplitLayouts {
    arcade: [
        "Data/xml/splitscreen_hud/splitscreen_hud_0.xml",
        "Data/xml/splitscreen_hud/splitscreen_hud_1.xml",
    ],
    elimination: [
        "Data/xml/splitscreen_hud/splitscreen_elimination_hud_0.xml",
        "Data/xml/splitscreen_hud/splitscreen_elimination_hud_1.xml",
    ],
    view_height: 540,
    // Omega ships HD's `vert_` files in `data00`, and its race box authors the cut that
    // chooses them (`SplitScreen`, `RB_VERT`): the same four names, the same 960 column.
    vertical: Some(oag_title::hud::VerticalLayouts {
        arcade: [
            "Data/xml/splitscreen_hud/vert_splitscreen_hud_0.xml",
            "Data/xml/splitscreen_hud/vert_splitscreen_hud_1.xml",
        ],
        elimination: [
            "Data/xml/splitscreen_hud/vert_splitscreen_elimination_hud_0.xml",
            "Data/xml/splitscreen_hud/vert_splitscreen_elimination_hud_1.xml",
        ],
        view_width: 960,
    }),
};

/// The pickup backdrop's held word per weapon, off ``0x0193f750`` (rows of `0x20` bytes): 14 rows of
/// `g_hud_pickup_widget_table`, the backdrop word at each row's `+0xc`. Byte for byte
/// Pulse's thirteen (`0x80BE1E69` pink, `0x801CBC1C` green, `0x802B1CBC` blue; alpha `0x80`),
/// read from this title's own executable, static, confidence 90. Positional in
/// `Weapon::ALL` order like [`oag_title::HudArt::pickup_colours`]; Disruptor (Pure's) has no row.
/// See `docs/ghidra/functions/ps4-omega-eu/omega-pickup-table.md`.
pub const PICKUP_COLOURS: [Option<u32>; 14] = {
    const PINK: Option<u32> = Some(0x80BE_1E69);
    const GREEN: Option<u32> = Some(0x801C_BC1C);
    const BLUE: Option<u32> = Some(0x802B_1CBC);
    [
        PINK, PINK, PINK, PINK, GREEN, GREEN, GREEN, PINK, BLUE, BLUE, PINK, PINK, PINK, None,
    ]
};

/// The pickup fade's timer rate: `FUN_0125e9b0` steps the timer by `param_1 * 1.5`, as HD does
/// (`docs/ghidra/functions/ps4-omega-eu/omega-pickup-table.md`, "The fade").
pub const PICKUP_FADE_RATE_PERCENT: u16 = 150;

/// The class name over `ZONE`: fourteen `{ zoneThreshold, stringId }` records at `0x0197b890`
/// (1.07 patch program; base file offset `0x915080`), 16 bytes each, descending from 75 to 0.
/// `FUN_012992b0` compares the zone counter (a float read from the race's per-slot array) against
/// the same thresholds, unrolled as compares, takes the first one it has reached and writes that
/// record's string into the `SpeedClass` widget.
///
/// Thresholds and ids are HD's own table byte for byte
/// (`docs/ghidra/functions/ps3-hdfury-eu/zone-speed-class-table.md`), read here off Omega's
/// executable in both packages, so this is **measured on Omega**, not inherited
/// (`docs/ghidra/functions/ps4-omega-eu/zone-speed-class-ladder.md`). Rung `n` begins at
/// `rung_zones[n]`; the walker is keyed on the zone, so the HUD reads the zone and not the
/// grade's stage. The 2048-lineage circuits read 2048's own [`ART_2048`] set instead.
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
        Some("IG_HUD_SUPZEN"),
        Some("IG_HUD_SUBSON"),
        Some("IG_HUD_MACH1"),
        Some("IG_HUD_SUPSON"),
    ],
    rung_zones: Some(&[0, 2, 3, 5, 7, 12, 16, 20, 27, 35, 42, 50, 60, 75]),
    caption_hidden_from_zone: None,
    names_zone_zero: false,
};

/// How Omega's HUD sprites reach the screen, [`oag_title::Title::hud_art`].
///
/// **Measured**: the layouts themselves, and that every atlas of the five roots
/// resolves as `.gnf`, none under its authored spelling (`oag_assets::Archives::read_texture`).
/// **Chosen, not measured, inherited from HD's frame readings**: `always_on`,
/// `sights` (the widget names are checked to exist in Omega's layouts),
/// `runtime` and `shield_percent` - nobody has run Omega. `message_slots` and
/// `lap_hud` are read off its own executable (see their comments).
/// `zone_speed_classes` is [`ZONE_SPEED_CLASSES`], Omega's own table off its executable.
pub const ART: &oag_title::HudArt = &oag_title::HudArt {
    always_on: oag_hd::hud::ALWAYS_ON,
    raster: false,
    ink_aligned_text: true,
    half_unit_glyph_quads: true,
    ceiled_pens: false,
    // Inherited from HD: Omega draws HD's own HUD files through HD's engine, and the draw code is
    // not checkable (PS4 build, no capture path).
    lit_alpha: Some(oag_title::pre_race::Sourced::inherited(
        oag_title::hud::LitAlpha { byte: 0xCC },
        "hd",
    )),
    // Inherited from HD, with the lit alpha above.
    text_shadow: Some(oag_title::pre_race::Sourced::inherited(
        oag_title::hud::TextShadow { dx: -1, dy: -1 },
        "hd",
    )),
    text_outline_alpha: None,
    whole_pixel_text: None,
    raster_text: None,
    sights: &oag_title::hud::Sights::Concentric {
        seeking: &[
            "MissileSightBG",
            "MissileSightOuter",
            "MissileSightInner",
            "MissileSightMiddle",
        ],
        locked: &["MissileSightLockedOnLines", "MissileSightLockedOnMiddle"],
        leach: Some([
            "LeachBeamSightBG",
            "LeachBeamSightOuter",
            "LeachBeamSightMiddle",
            "LeachBeamSightInner",
        ]),
        // Inherited from HD by lineage: the same reticle widgets, and its own sight update
        // not read yet (`oag_hd::hud::LIVE_SIGHT`).
        live: Some(oag_hd::hud::LIVE_SIGHT),
    },
    pickup_backdrop_colour: None,
    pickup_colours: Some(PICKUP_COLOURS),
    pickup_fade: Some(oag_title::hud::PickupFade {
        rate_percent: PICKUP_FADE_RATE_PERCENT,
        size_pulse: false,
    }),
    pickup_icon_models: None,
    pickup_icon_backdrop_model: None,
    bar_models: None,
    time_ladder_captions: None,
    pickup_icon_uv: None,
    pad_refused_uv: None,
    state_widgets_2048: false,
    total_counts_up: false,
    ship_logos: &[],
    shield_drain_widget: None,
    zone_speed_classes: Some(ZONE_SPEED_CLASSES),
    zone_score: oag_title::ZoneScore::CentredOnThrees,
    zone_medal_badge: None,
    shield_percent: false,
    speed_full_kmh: 700,
    hud_font_role: "HUD",
    hud_small_font_role: Some("HUDSmall"),
    total_time_timed_modes_only: false,
    total_time_hundredths: false,
    kill_column: false,
    message_slots: true,
    // **Measured** in the PS4 executable (`/omega/eboot-ps4-omega-eu.bin`, inside the
    // `0x0125e9b0` HUD update, read 2026-10-12): the message drain at
    // `0x01269f64`-`0x0126a1af` is HD's `0x91d20` shape (flag word at status `+0x138`,
    // slots of `0x18` bytes, the `100.0` waiting sentinel, `IG_HUD_PLAP`/
    // `NEWLAP_REC`/`FIN_LAP` and the new-lap-record line skipped in mode 5), and the
    // gap display at `0x0126812a`-`0x01268398` is HD's `0x907b0` (count-up with no
    // live-craft test in mode 5 and 10, the same four colours, a 3.5 s hold, no place
    // stop). **Chosen, not measured, from HD**: the split table (unread), so
    // `stamps_need_two_live`, one split a lap and a 100-crossing table. See
    // `docs/ghidra/functions/ps4-omega-eu/hud-message-triggers.md`.
    lap_hud: Some(oag_title::lap_hud::LapHud {
        perfect_lap: "IG_HUD_PLAP",
        new_lap_record: "IG_HUD_NEWLAP_REC",
        final_lap: "IG_HUD_FIN_LAP",
        record_line_in_time_trial: false,
        // Omega names `RACE_Perfect_lap`, a Wwise event; its banks are not `SBlk`.
        voices: oag_title::lap_hud::LapVoices::NONE,
        race_voices: None,
        speed_lap_medal: None,
        tint: oag_title::lap_hud::MessageTint::GoodBad,
        gap: oag_title::lap_hud::SplitGapRule {
            text: oag_title::lap_hud::GapText::Signed,
            green_hold_needs_first_place: false,
            count_up_alone_in_timed_modes: true,
            stamps_need_two_live: true,
            splits_per_lap: 1,
            table_crossings: 100,
        },
    }),
    incoming_warnings: false,
    wrong_way: oag_title::hud::WrongWayArt::VITA,
    runtime: Some(RUNTIME),
    lap_one_shift: None,
    trailing_one_shift: None,
    bar_tip: None,
    boost_smear: None,
    absorb_glow: None,
    // Inherited from HD: Omega's race HUD is HD's own files, whose roots are `<Screen name="HUD">`
    // (read off `data00.psarc`, both the default and the `2048_hud` sets). The consumer in the
    // PS4 executable is not located, and no shadPS4 capture of the sway has been made.
    sway: Some(oag_title::pre_race::Sourced::inherited(
        oag_title::hud::HudSway { x_per_lean: -15 },
        "hd",
    )),
    // The disc authors no `Safe Area Setting` (`docs/formats/hd-hud.md`, "SCREEN SIZE on every
    // title"), so the shared slider stands in, drawn 1:1 until the player moves it.
    safe_area: Some(oag_title::pre_race::Sourced::chosen(
        oag_title::hud::SafeArea::SHARED,
    )),
    dynamic_hud: None,
    // The four widgets are Omega's own: `Data\XML\HUD_assist_indicator.xml`
    // (`HUD_Elim_assist_indicator.xml` in Elimination) is included by Arcade,
    // TimeTrial, SpeedLap and Elimination, with HD's names and nesting, so no
    // fragment is spliced. Zone's root carries none, as HD's does not. The
    // readout rule (3 s, 1.5 s, 4 Hz) is HD's and 2048's shared function. See
    // `docs/physics/pilot-assist.md`.
    resume_countdown: oag_title::hud::ResumeCountdown::Text,
    start_countdown: None,
    assist: Some(oag_title::hud::AssistIndicator {
        background: "AssistIndicatorBG",
        main: "AssistIndicatorMain",
        left: &["AssistIndicatorLeft", "AssistIndicatorLeftBig"],
        right: &["AssistIndicatorRight", "AssistIndicatorRightBig"],
        fragment: None,
    }),
    span: oag_title::hud::span::SpanLimits {
        // Past it the box covers the held weapon.
        gap_box_stops: Some(94),
        ..oag_title::hud::span::SpanLimits::PLAIN
    },
};

const RUNTIME: &oag_title::hud::RuntimeHud = &oag_title::hud::RuntimeHud {
    shield: oag_title::hud::ShieldReadout {
        fill: "DamageBar",
        background: "DamageBarBg",
        text: "ShieldBarText",
        rgb: 0x0016_64FF,
        warning_rgb: 0x00FF_0000,
        critical_percent: 20,
        phases_per_second: 8,
        // Inherited from HD, not read off Omega's executable: Omega ships the widget and binds
        // its name (hud-readouts.md, "The Shield countdown").
        countdown: Some(oag_title::hud::ShieldCountdown {
            widget: "DamageBarShieldBg",
            rgb: 0x0030_FF30,
            layout_file: "HUD_damage_indicator.xml",
        }),
    },
    lap_arc: oag_title::hud::SegmentArc {
        prefix: "LapBar",
        segments: 7,
    },
    place_arc: oag_title::hud::SegmentArc {
        prefix: "PosBar",
        segments: 8,
    },
    // `Hud_UpdatePickup` (`0x0008df30`) resets `PickupBackground`, `PickupDamageBG` and
    // `PickupAbsorbBG` to white each tick and writes `0x5affffff` over them with nothing to
    // show (hud-readouts.md, "The pickup bar's idle dim"). Omega inherits HD's.
    // `held_figures` stays off: an Omega Time Trial with a Turbo held showed bare pills, and
    // nothing says whether Time Trial or Omega is why (hd-hud.md, "The DAMAGE and Absorb pills").
    pickup_idle: Some(oag_title::hud::PickupIdle {
        backdrop: "PickupBackground",
        hit_pills: &["PickupDamageBG", "PickupAbsorbBG"],
        argb: 0x5aff_ffff,
        held_figures: false,
    }),
    // `Hud_Update`'s proximity block, nothing near behind: `Prox0`..`Prox4` hidden,
    // `ProxBackground` 20 above its authored `y` (hud-readouts.md, "The proximity
    // indicator"). Omega inherits HD's.
    proximity: Some(oag_title::hud::ProximityIdle {
        bar: "ProximityBar",
        background: "ProxBackground",
        lift: 20,
        rule: oag_title::hud::ProximityRule {
            segment_prefix: "Prox",
            segments: 5,
            gain_thousandths: 4,
            search_start_tenths: 9999,
            max_turn_hundredths: 43,
        },
    }),
};
