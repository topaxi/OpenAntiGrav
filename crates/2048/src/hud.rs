//! Wipeout 2048's in-race HUD layout entries.
//!
//! Entry names in the [ADR-0022] sense - *which* files this package ships -
//! the same division [`oag_hd::hud`] draws. Everything that reads them is
//! `oag_hud`.
//!
//! # Four skin sets, and `2048_hud` is the one a race actually plays
//!
//! The archive holds 26 `*_HUD.xml` documents in four groups: eight directly
//! under `Data\XML\` (the same eight [`oag_hd::hud::ROOTS`] names, Detonator
//! and Duel included, which this build's [`oag_race::Mode`] has no rules for
//! and never reads), plus one skin set each under `2048_hud\`, `2097_hud\` and
//! `wo3_hud\`. All 26 compose with nothing missing and nothing skipped -
//! `crates/hud/tests/vita_2048_hud_ground_truth.rs`.
//!
//! **Which skin a race reads is no longer a guess.** Two of this title's own
//! race-manager constructors hard-code a `2048_hud\` path in their HUD
//! construction - `SpArcadeRaceManager_Construct` and three further managers
//! for Elimination, SpeedLap/TimeTrial and Zone - and searching the executable
//! for `wo3_hud`/`2097_hud` finds **zero** references anywhere. Full evidence
//! in
//! [race-hud-selection.md](https://github.com/topaxi/OpenAntiGrav/blob/main/docs/ghidra/functions/vita-2048-eu-v104/race-hud-selection.md).
//! The bare root set is real but is what `DemoRaceManager_Construct` reads -
//! the attract-mode demo, not a race a player starts - so [`LAYOUTS`] points
//! at [`skins::PLAYED`] rather than the bare root [`layouts`] this module
//! still carries for [`skins::DEMO`] and for completeness against
//! [`oag_hd::hud`]'s own shape.
//!
//! **`2097_hud` and `wo3_hud` are present and unreachable from any code path
//! found so far**, not proven dead: `search_strings` only walks Ghidra's
//! auto-detected string table, which is demonstrably incomplete for this
//! binary (see the caveat in race-hud-selection.md). `HUD STYLE` offers them
//! here ([`SKINS`]); the original never draws them.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md
//! [`oag_hd::hud`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/hd/src/hud.rs

/// The layout each mode this engine runs reads its HUD from, as
/// [`oag_title::Title::hud`] carries it.
///
/// [`skins::PLAYED`], not the bare root - see the module docs. **Speed lap and
/// time trial are two distinct files here**, unlike either PSP disc, which is
/// itself evidence rather than a default: `FUN_812c1722` (documented in
/// race-hud-selection.md) branches on a runtime flag between exactly these
/// two paths.
pub const LAYOUTS: &oag_title::HudLayouts = &oag_title::HudLayouts {
    skins: SKINS,
    ..BASE
};

/// `HUD STYLE` on 2048: its own HUD and the two retro sets its package ships and its
/// executable never loads (`docs/ui/hud-skins.md`, "F. HUD STYLE and OFF"). The retro
/// files are HD's, so they are authored 1920x1080 and drawn with HD's retro art rules.
/// They cover arcade, elimination, time trial, speed lap and zone; a Detonator draws the
/// 2048 skin. The loyalty figures are HD's `PI_HUD` rows, inherited: 2048 authors none.
pub const SKINS: &[oag_title::HudSkin] = &[
    oag_title::HudSkin {
        name: "2048",
        label_id: Some("OAG_DISPLAY_HUD_STYLE_2048"),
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
            arcade: r"Data\XML\2097_hud\Arcade_HUD.xml",
            time_trial: r"Data\XML\2097_hud\TimeTrial_HUD.xml",
            speed_lap: r"Data\XML\2097_hud\SpeedLap_HUD.xml",
            zone: r"Data\XML\2097_hud\Zone_HUD.xml",
            elimination: r"Data\XML\2097_hud\Elimination_HUD.xml",
            split: Some(SPLIT_2097),
            split_layout: None,
            ..BASE
        },
        font_role: Some("2097HUD"),
        art: Some(&RETRO_ART),
        loyalty: 6000,
        grid: Some(oag_disc::Platform::Ps3),
        font_file: Some(oag_title::hud::SkinFontFile {
            latin: r"Data\XML\2097_hud\font\2097.fnt",
            japanese: r"Data\XML\2097_hud\font\2097_jap.fnt",
            russian: r"Data\XML\2097_hud\font\2097_russian.fnt",
        }),
        default_where_shared: true,
    },
    oag_title::HudSkin {
        name: "WIP3OUT",
        label_id: None,
        layouts: &oag_title::HudLayouts {
            arcade: r"Data\XML\wo3_hud\Arcade_HUD.xml",
            time_trial: r"Data\XML\wo3_hud\TimeTrial_HUD.xml",
            speed_lap: r"Data\XML\wo3_hud\SpeedLap_HUD.xml",
            zone: r"Data\XML\wo3_hud\Zone_HUD.xml",
            elimination: r"Data\XML\wo3_hud\Elimination_HUD.xml",
            split: Some(SPLIT_WO3),
            split_layout: None,
            ..BASE
        },
        font_role: Some("wo3HUD"),
        art: Some(&RETRO_ART),
        loyalty: 10000,
        grid: Some(oag_disc::Platform::Ps3),
        font_file: Some(oag_title::hud::SkinFontFile {
            latin: r"Data\XML\wo3_hud\font\wo3.fnt",
            japanese: r"Data\XML\wo3_hud\font\wo3_jap.fnt",
            russian: r"Data\XML\wo3_hud\font\wo3_russian.fnt",
        }),
        default_where_shared: true,
    },
];

/// The retro sets' art: HD's rules for its own retro layouts, with 2048's font role for the
/// labels that name `HUD`/`HUDSmall` (its plugins declare neither) and its safe area.
const RETRO_ART: oag_title::HudArt = oag_title::HudArt {
    total_counts_up: true,
    hud_font_role: "2048HUD",
    hud_small_font_role: None,
    safe_area: ART.safe_area,
    ..oag_hd::hud::RETRO_ART
};

/// The retro sets' authored split-screen pairs, HD's shape.
const fn retro_split(
    arcade: [&'static str; 2],
    elimination: [&'static str; 2],
    vertical_arcade: [&'static str; 2],
    vertical_elimination: [&'static str; 2],
) -> oag_title::hud::SplitLayouts {
    oag_title::hud::SplitLayouts {
        arcade,
        elimination,
        view_height: 540,
        vertical: Some(oag_title::hud::VerticalLayouts {
            arcade: vertical_arcade,
            elimination: vertical_elimination,
            view_width: 960,
        }),
    }
}

const SPLIT_2097: oag_title::hud::SplitLayouts = retro_split(
    [
        r"Data\XML\2097_hud\SplitScreen_hud\SplitScreen_HUD_0.xml",
        r"Data\XML\2097_hud\SplitScreen_hud\SplitScreen_HUD_1.xml",
    ],
    [
        r"Data\XML\2097_hud\SplitScreen_hud\SplitScreen_Elimination_HUD_0.xml",
        r"Data\XML\2097_hud\SplitScreen_hud\SplitScreen_Elimination_HUD_1.xml",
    ],
    [
        r"Data\XML\2097_hud\SplitScreen_hud\Vert_SplitScreen_HUD_0.xml",
        r"Data\XML\2097_hud\SplitScreen_hud\Vert_SplitScreen_HUD_1.xml",
    ],
    [
        r"Data\XML\2097_hud\SplitScreen_hud\Vert_SplitScreen_Elimination_HUD_0.xml",
        r"Data\XML\2097_hud\SplitScreen_hud\Vert_SplitScreen_Elimination_HUD_1.xml",
    ],
);

const SPLIT_WO3: oag_title::hud::SplitLayouts = retro_split(
    [
        r"Data\XML\wo3_hud\SplitScreen_hud\SplitScreen_HUD_0.xml",
        r"Data\XML\wo3_hud\SplitScreen_hud\SplitScreen_HUD_1.xml",
    ],
    [
        r"Data\XML\wo3_hud\SplitScreen_hud\SplitScreen_Elimination_HUD_0.xml",
        r"Data\XML\wo3_hud\SplitScreen_hud\SplitScreen_Elimination_HUD_1.xml",
    ],
    [
        r"Data\XML\wo3_hud\SplitScreen_hud\Vert_SplitScreen_HUD_0.xml",
        r"Data\XML\wo3_hud\SplitScreen_hud\Vert_SplitScreen_HUD_1.xml",
    ],
    [
        r"Data\XML\wo3_hud\SplitScreen_hud\Vert_SplitScreen_Elimination_HUD_0.xml",
        r"Data\XML\wo3_hud\SplitScreen_hud\Vert_SplitScreen_Elimination_HUD_1.xml",
    ],
);

/// The played roots with no skin list, what [`SKINS`] overrides.
const BASE: oag_title::HudLayouts = oag_title::HudLayouts {
    arcade: skins::played::ARCADE,
    time_trial: skins::played::TIME_TRIAL,
    speed_lap: skins::played::SPEED_LAP,
    zone: skins::played::ZONE,
    elimination: skins::played::ELIMINATION,
    detonator: skins::played::DETONATOR,
    zone_battle: skins::played::ZONE_BATTLE,
    split: None,
    split_layout: Some(r"Data\XML\SplitHud_2048.toml"),
    player_tags: None,
    skins: &[],
};

/// The HD and Fury campaigns' Zone medal badge: `HUD_medals_HD.xml`'s `RaceMedalImage`, whose
/// picture the executable picks from `data/fe/newimages/callout/HD_{medal}_{difficulty}`
/// (`docs/rendering/2048-zone-frame.md`, "The Zone medal badge is the cell's zone targets").
pub const ZONE_MEDAL_BADGE: &oag_title::ZoneMedalBadge = &oag_title::ZoneMedalBadge {
    widget: "RaceMedalImage",
    textures: [
        [
            r"data\fe\newimages\callout\HD_gold_easy.gtf",
            r"data\fe\newimages\callout\HD_gold_medium.gtf",
            r"data\fe\newimages\callout\HD_gold_hard.gtf",
        ],
        [
            r"data\fe\newimages\callout\HD_silver_easy.gtf",
            r"data\fe\newimages\callout\HD_silver_medium.gtf",
            r"data\fe\newimages\callout\HD_silver_hard.gtf",
        ],
        [
            r"data\fe\newimages\callout\HD_bronze_easy.gtf",
            r"data\fe\newimages\callout\HD_bronze_medium.gtf",
            r"data\fe\newimages\callout\HD_bronze_hard.gtf",
        ],
    ],
};

/// The class name the HD-layout Zone HUD writes into `SpeedClass`, keyed on the zone counter.
///
/// `FUN_811538c2` (`0x811538c2`, v1.04) walks fourteen `{ zoneThreshold, stringId }` records at
/// `0x8151f434`, descending from 75 to 0, takes the first whose threshold
/// the zone counter (`*(*(hud + 0x3c) + 0x20)`, the number `ZoneNumber` prints) has reached, and
/// writes its string into the `SpeedClass` widget. Thresholds and ids are HD's own table byte for
/// byte (`docs/ghidra/functions/ps3-hdfury-eu/zone-speed-class-table.md`); the names are the
/// `MSC_*`/`IG_HUD_*` ids of that table, and the frame `68-zone-5.png` reads `FLASH` at zone 5.
/// Omega's eboot carries the same table (`oag_omega::hud::ART` does not use it yet).
/// This is not [`crate::race::ZONE_STAGES`], the seventeen-record `*_CLASS` ladder that grades
/// the circuit. See `docs/ghidra/functions/vita-2048-eu-v104/zone-speed-class-text.md`.
///
/// Rung `n` begins at `rung_zones[n]`. No caption blanks: `FUN_811538c2` writes none. It has no
/// zone gate either, and the original's start line reads `SUB-VENOM` and `0`
/// (`docs/rendering/2048-zone-frame.md`).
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
    names_zone_zero: true,
};

/// The layouts the HD and Fury Campaigns' events read ([`oag_title::AddOn::hud`]): the
/// single-player race managers' `_HD` files for the modes the campaigns race.
///
/// **Measured** off the constructors (`race-hud-selection.md`, "The race managers, and which
/// layout each loads", confidence 90 per literal): `SPTimeTrialRaceManager_Construct` loads
/// `TimeTrial_HUD_HD.xml` for modes 5 and 10 with no branch, so a campaign **Speed Lap reads it
/// too** (no constructor names `SpeedLap_HUD_HD.xml`; confidence 80). `SPZone` loads
/// `Zone_HUD_HD.xml` and `SPElimination` `Elimination_HUD_HD.xml`. **A Race keeps the native
/// `Arcade_HUD.xml`**: only `SPTournament` loads `Arcade_HUD_HD.xml` (one extra include, the
/// multiplayer weapon icons), which [`oag_title::HudLayouts`] cannot say apart from a Race, so a
/// campaign Tournament draws the Race file here.
pub const HD_CAMPAIGN: &oag_title::HudLayouts = &oag_title::HudLayouts {
    arcade: skins::played::ARCADE,
    time_trial: skins::campaign::TIME_TRIAL,
    speed_lap: skins::campaign::TIME_TRIAL,
    zone: skins::campaign::ZONE,
    elimination: skins::campaign::ELIMINATION,
    detonator: skins::played::DETONATOR,
    zone_battle: skins::played::ZONE_BATTLE,
    split: None,
    split_layout: Some(r"Data\XML\SplitHud_2048.toml"),
    player_tags: None,
    skins: &[],
};

/// How 2048's HUD sprites reach the screen, as [`oag_title::Title::hud_art`]
/// carries it.
pub const ART: &oag_title::HudArt = &oag_title::HudArt {
    always_on: ALWAYS_ON,
    raster: false,
    ink_aligned_text: false,
    half_unit_glyph_quads: true,
    ceiled_pens: false,
    lit_alpha: None,
    text_shadow: None,
    text_outline_alpha: None,
    // Read off the executable's glyph-quad builder and fitted on the 17 `2048-vita` race pairs
    // (`docs/formats/2048-hud.md`, "The text builder").
    raster_text: None,
    whole_pixel_text: Some(oag_title::pre_race::Sourced::measured(
        oag_title::hud::WholePixelText { top_texels: 1 },
    )),
    // **Concentric sprites, read off this title's own composed layouts, not
    // copied from HD.** Every one of the 26 layouts that authors a reticle at
    // all authors it as `<Image>` widgets named `MissileSightBG/Outer/Inner/
    // Middle` (seeking) and `MissileSightLockedOnLines/Middle` (locked) -
    // zero `<Mode3D><Model>` widgets appear anywhere in the composed set. The
    // names are identical to [`oag_hd::hud::ART`]'s because this is the same
    // HD-lineage HUD dialect authoring the same widget vocabulary, not an
    // assumption carried over from HD.
    //
    // The placeholder-centre idiom corroborates it independently: the root/
    // `wo3_hud`/`2097_hud` skins centre the reticle at `(-960, 540)` - HD's
    // own 1920x1080 half - while `2048_hud` centres it at `(-480, 272)`,
    // exactly the negated half of the Vita's native 960x544 screen. That
    // second number is itself part of why [`skins::PLAYED`] is read as the
    // played skin: the other three are still authored for HD's screen and
    // were never rescaled for this console.
    //
    // A `LeachBeamSight*` family sits alongside every `MissileSight*` one,
    // same shape, and **is now modelled here too, as data off the disc
    // alone** - as of 2026-09-15, `LeachBeamSightBG`/`Outer`/`Middle`/`Inner`
    // off `Data\XML\2048_hud\Texture\leach_reticule.gxt`, 88/88/64/40 pixels
    // square, centred on the same `(-480, 272)` placeholder every other sight
    // widget on this skin uses, and no `LeachBeamSight*LockedOn*` widget
    // anywhere in the composed set - the identical four-name, no-`LockedOn`
    // shape [`oag_hd::hud::ART`] carries. Confidence 90 on the widget names
    // and sizes, the same literal-XML-read terms as the row above.
    //
    // **The sight itself is not runtime-checked.** The 2026-09-16 Vita3K
    // captures (`docs/reverse-engineering/vita3k-capture.md`) held a Missile
    // and a Rocket and never had an opponent in the sight's range at a
    // sampled instant, so no frame shows any of these widgets; the row is
    // still read off `data/extracted/vita/PCSF00007` alone. Which of the
    // four draws when runs the same measured, ported reveal
    // `oag_hd::hud::ART`'s own `leach` field does - 2048 was never
    // independently disassembled for it, so the law is corroborated by the
    // shared HD/2048 lineage rather than by a second reading of this binary.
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
    // `None` is "draw what the layout authors", which is the conservative
    // answer for a title whose pickup backdrop colour nothing has measured -
    // Pulse's colour substitution is the one that would need evidence.
    pickup_backdrop_colour: None,
    // The coloured backdrop is never drawn: `HUD_pickups.xml`'s `PickupBackground`
    // authors no `<Values>` (no texture, no size) and a held Rocket on Vita3K shows
    // only the icon disc inside `PickupBgFrame`'s fixed grey arc. The icon is one
    // widget (`PickupIcon`) whose UV rect the runtime rewrites per weapon (see
    // `pickup_icon_uv` below), so there is no per-weapon name for a colour table to
    // key on either (`docs/ghidra/functions/vita-2048-eu-v104/pickup-backdrop.md`,
    // "What draws it").
    pickup_colours: None,
    pickup_fade: None,
    // 2048's `PickupIcon` is a single `<Image>` widget whose UV rect the
    // runtime rewrites, the same widget kind `pickup_colours`' comment above
    // names - not `<Mode3D><Model>`s, so this field is moot here too.
    pickup_icon_models: None,
    pickup_icon_backdrop_model: None,
    bar_models: None,
    time_ladder_captions: None,
    pickup_icon_uv: Some(PICKUP_ICON_UV),
    pad_refused_uv: Some(PAD_REFUSED_UV),
    state_widgets_2048: true,
    total_counts_up: true,
    // `Hud_BindWidgets`'s team compares (`0x81192cd0`): no row for Feisar, whose prototype
    // wears the pad meter instead.
    ship_logos: &[
        (r"AG_Systems2048\4", 176),
        (r"Auricom2048\4", 221),
        (r"Piranha2048\4", 265),
        (r"Qirex2048\4", 310),
    ],
    // See `oag_title::HudArt::shield_drain_widget`.
    shield_drain_widget: Some("ManualShield"),
    // The class name above `ZONE`, off the zone: see [`ZONE_SPEED_CLASSES`].
    zone_speed_classes: Some(ZONE_SPEED_CLASSES),
    zone_score: oag_title::ZoneScore::CentredOnValue,
    zone_medal_badge: Some(ZONE_MEDAL_BADGE),
    // **Measured `true`, 2026-09-16.** Every Vita3K race frame reads the
    // shield with a `%` - `100%` on the grid, `99%`/`95%`/`93%` after wall
    // hits, `27%` in Zone - under the silhouette at `EnergyText`'s authored
    // `(51, 509)`. See `oag_title::HudArt::shield_percent` and
    // `docs/formats/2048-hud.md`.
    shield_percent: true,
    speed_full_kmh: 600,
    // **Measured, and the correction this axis exists for.** 2048's language
    // plugins name no `HUD` role at all - `english/Definition.xml` carries
    // `<Font><Values name="2048HUD" ...Src="Data\XML\2048_hud\font\2048_hud.fnt">`
    // instead, confirmed across the seventeen loaded plugins. Confidence 90.
    // See `oag_title::HudArt::hud_font_role` and
    // `docs/formats/2048-frontend.md`'s "The language plugins carry a HUD
    // font role too" section.
    hud_font_role: "2048HUD",
    // **Real gap, not a default omitted.** None of the seventeen plugins
    // names a second `<Font>` slot for the caption face; `2048HUD` is the
    // whole of this title's own HUD font vocabulary. `hud_font` falls back
    // to `hud_font_role` above rather than the 5x7 glyphs - chosen, not
    // measured. See `oag_title::HudArt::hud_small_font_role`.
    hud_small_font_role: None,
    total_time_timed_modes_only: false,
    total_time_hundredths: true,
    kill_column: false,
    // **Measured**: `FUN_81150730` (`0x81150730`) is this title's message drain, and
    // it reads exactly as HD's `0x91d20` does - the same flag word at status
    // `+0xf4` with the same bits, the same 0.8 s gate, four seconds of life, the
    // same alpha curve and `FrameMiddle%d`/`FrameLeft%d`/`FrameRight%d` backing - and
    // its `Arcade_HUD.xml`, `TimeTrial_HUD.xml` and `Zone_HUD.xml` all author
    // `Info1`-`Info4` and `TimeDiffText`. (`docs/formats/2048-hud.md` said it had no
    // `Info1`-`Info4`; the composed layouts have them, censused 2026-10-12.)
    message_slots: true,
    // `docs/ghidra/functions/vita-2048-eu-v104/hud-message-triggers.md`. Read: the
    // three ids, and `IG_HUD_NEWLAP_REC` skipped in mode 5. **Chosen, not measured,
    // from HD**: the gap's hold and count-up rules (its update routine is unread; it
    // binds `TimeDiffText` at `hud+0x204` and keeps `"- %.1f"`/`"+ %.1f"` at
    // `+0xc4`/`+0xc8`, HD's shape), `stamps_need_two_live` (HD's `Craft_RecordSplit`
    // early-out), one split a lap and a 100-crossing table.
    lap_hud: Some(oag_title::lap_hud::LapHud {
        perfect_lap: "IG_HUD_PLAP",
        new_lap_record: "IG_HUD_NEWLAP_REC",
        final_lap: "IG_HUD_FIN_LAP",
        record_line_in_time_trial: false,
        // The lap lines are `race_voices`' streamed ones: `GameMode_IsHdLineage` is false on
        // an event race, so it posts `RACE_Perfect_lap` and not `speech.bnk`'s `PERFECT_LAP`.
        voices: oag_title::lap_hud::LapVoices::NONE,
        race_voices: Some(RACE_VOICES),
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
    runtime: None,
    lap_one_shift: None,
    trailing_one_shift: None,
    bar_tip: None,
    boost_smear: None,
    absorb_glow: None,
    // Inherited from HD through Omega, which ships this title's own HUD set under the same
    // `<Screen name="HUD">` root. The Vita executable's `Hud_Update` was not read. The **literal**
    // is inherited, and it acts in this title's own 960x544 grid (`Space::VITA`), so on screen it
    // slides the HUD 15/960 of the width, twice HD's 15/1920: if the Vita code scales it for the
    // smaller grid the answer is `-7`/`-8`, which nobody has read.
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
    resume_countdown: oag_title::hud::ResumeCountdown::Text,
    start_countdown: None,
    assist: None,
    span: oag_title::hud::span::SpanLimits::PLAIN,
};

/// The sprite widgets 2048 draws whenever its HUD is up.
///
/// # Read off frames of the running original
///
/// **Captured 2026-09-16 on Vita3K** (`PCSF00007` v1.04 - the same EU build
/// the layouts and [`ART`] were read from, and the same one the Ghidra
/// program `/vita-2048-eu-v104` is), through the harness
/// `docs/reverse-engineering/vita3k-capture.md` records. Frames are game
/// content and stay out of the tree, under `~/.cache/oag/2048-hud/frames/`;
/// `docs/formats/2048-hud.md` names each one and what it shows. The states
/// captured: the arcade grid before the craft moves (no pickup), mid-race
/// with no pickup, mid-race holding a Missile and later a Rocket, the
/// pickup's announcement frame, a damaged shield (99% down to 92%, and 27% in
/// Zone), the time-trial grid and mid-lap, and a Zone run at zones 2-5.
///
/// The list is the **intersection** across those states, not the contents
/// of one good frame - the same rule `oag_hd::hud::ALWAYS_ON`'s "what is
/// deliberately left out" section applies. A widget is identified by
/// matching its authored source rectangle (cut out of the decoded `.gxt` by
/// `crates/game/examples/vita_2048_hud_atlas.rs`) against the frame at the
/// authored `x`/`y`:
///
/// | Widget | In the frames |
/// | --- | --- |
/// | `ThrustBarBG` | the dim two-bar speed readout, bottom right, in every arcade and time-trial frame from the grid onward. Its lit copies (`ThrustBar`, `SpeedBar0`-`4`) fill in as speed rises. |
/// | `EnergyBgFrame` | the ship-silhouette outline, bottom left, in every arcade and Zone frame. Time trial does not author it and the time-trial frames show none. |
/// | `EnergyBg` | the silhouette *inside* that outline, tinted light grey normally and red at or under a critical shield - see "`EnergyBg` tints" below. |
/// | `ZoneCounterBG` | the dim arc of ten dashes round the zone number, bottom left - authored at alpha 0.31 and read at that in the Zone frames; `ZoneLight0`-`9` are the bright copies lit one per zone. |
///
/// Confidence **90** on the first two (dozens of frames, both modes, both
/// clearly the authored art at the authored rectangle), **85** on `EnergyBg`
/// (the same rect and source as `EnergyBar`/`EnergyBarDelay`; the name is
/// assigned by elimination - the white fill is the one that shrinks with the
/// shield and the red one flashes on a hit, which leaves this one for the
/// translucent constant), **85** on `ZoneCounterBG` (one Zone run, four
/// frames, authored alpha matches what is seen).
///
/// # `EnergyBar`: wired, in its authored colour - 2026-09-20
///
/// `EnergyBar` shares `EnergyBg`'s rect and source rectangle exactly
/// (`(27, 372)` 50x110 off `(270, 16)`), differing only in colour, so it is
/// now in this list too and cropped **vertically from the bottom** by
/// `oag_hud::draw::crop_vertically`, keyed to
/// `Readout::shield_fraction()` - the vertical counterpart to
/// `crop_horizontally`, Pulse's `ShieldBar` model. `36-w-5.png` (95%) and
/// `68-zone-5.png` (27%) both show the fill's top edge tracking the
/// percentage with the bottom edge fixed, which is the crop direction this
/// implements; see `crop_vertically`'s own doc comment for the confidence
/// (80, same terms as `crop_horizontally`'s).
///
/// **Chosen, not measured: `EnergyBar`'s own runtime colour.** The layout
/// authors it green at half alpha (`[0.19, 1.0, 0.19, 0.50]`, read straight
/// off the composed layout), but the captured frames show the *live* fill as
/// white (`36-w-5.png`). Nothing decompiled writes a colour onto `EnergyBar`
/// itself (see "`EnergyBg` tints" below for the widget that *is* decompiled),
/// so a tint recalled from the frames rather than sourced from the disc or
/// the executable would be an invented colour - the fill draws at its
/// authored green-at-half-alpha, cropped correctly and coloured wrong. See
/// `docs/formats/2048-hud.md`'s dated section.
///
/// # `EnergyBg` tints, and `EnergyBarDelay` is wired - 2026-09-25
///
/// **Decompiled `Hud_UpdateEnergyBar` in full**
/// (`docs/ghidra/functions/vita-2048-eu-v104/pickup-icon-uv-table.md`,
/// confidence 85) rather than reading only its "confirms the crop" summary,
/// and it settled two things the frame-based pass above could not:
///
/// - **`EnergyBg`, not `EnergyBar`, is what turns red.** The function calls
///   a fixed-colour draw on `EnergyBg` every tick: opaque light grey
///   (`0xffa7a5a7`) normally, opaque red (`0xffff0000`) at or under 20%
///   shield or during the shared post-hit flash window
///   (`Readout::shield_flashing`) - wired in
///   `oag_hud::dialect_2048::energy_bg_tint`, resolving the earlier
///   "our silhouette is opaque white" gap against the running original.
/// - **`EnergyBarDelay` is a lagging trail, not a flash.** It receives the
///   same vertical crop as `EnergyBar`, fed an exponentially-smoothed
///   fraction (`lagging += (target - lagging) * 0.1` every tick, `target`
///   the current shield fraction on every path) rather than the raw one -
///   wired in `oag_hud::dialect_2048::vertical_bar_fraction` and
///   `Race::advance_energy_bar_delay`. Now in this list too.
///
/// `EnergyBarDelay`'s own runtime colour is the one open gap this pass did
/// not close: nothing in the decompiled function writes a colour onto it
/// either, so it draws at its authored opaque white - the "red cap... for a
/// moment after a hit" `docs/formats/2048-hud.md` recorded off `36-w-15.png`
/// is not reproduced.
///
/// # What is still deliberately left out
///
/// - `PickupBgFrame`: the arc round the held pickup, right of the shield.
///   Absent on the grid and in every no-pickup frame; up the whole time a
///   Missile or Rocket is held. State-gated, with the pickup.
/// - `DenyPickup`: drawn only while a weapon pad's refusal flashes ([`PAD_REFUSED_UV`]).
/// - `PickupIcon`: the icon. Seen once at the authored
///   top-centre rect with the `PickupText` caption `MISSILE` (the grant
///   announcement) and then inside `PickupBgFrame` at the bottom left for as
///   long as it is held - so the runtime moves the one widget, which the
///   layout's placeholder-rect idiom already implied.
/// - `ThrustBar`, `SpeedBar0`-`4`, `PilotAssist`, `ZoneLight0`-`9`: drawn off
///   race state by `oag_hud::dialect_2048::state_sprites` since 2026-10-05.
/// - `PilotAssist` is the icon left of the speed bar, up only once Pilot
///   Assist was switched to Extreme in the options; absent at Normal.
/// - `ZoneLight0`-`9` and `ZoneSpeedLogo`: drawn off the zone clock by the same function (the
///   class was drawn as text, `VENOM`/`FLASH`, not as the badge).
/// - `RadarDot0`-`7`: the opponents behind the craft on the radar, placed and faded per tick by
///   `oag_hud::radar` (`docs/ghidra/functions/ps4-omega-eu/hud-radar.md`).
/// - `ManualShield`: the running Shield's drain, off [`ART`]'s `shield_drain_widget`.
/// - `ProtoTypeShipLogo` and `SpeedPad*`: the prototypes' two families, drawn by
///   `oag_hud::dialect_2048::state_sprites` for the craft that have them
///   (`docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md`).
/// - `GiftCannon*`, `TargetShip*`, `TargetReticule*`,
///   `ReverseShipPos*`, `VoiceCom*`, `ObjectivePoint*`, `GloryMoment*`,
///   `RaceMedal`, `MissileSight*`,
///   `LeachBeamSight*`: never seen in any state reached.
///
/// The countdown, the `SCORE` readout in Zone and the `ZONE`/number/class
/// text are not sprites and are recorded on `docs/formats/2048-hud.md`.
pub const ALWAYS_ON: &[&str] = &[
    "ThrustBarBG",
    "EnergyBgFrame",
    "EnergyBg",
    "EnergyBar",
    "EnergyBarDelay",
    "ZoneCounterBG",
    // The radar under the craft (`HUD_half_radar.xml`, `HUD_full_radar.xml`): bound to a local
    // and never hidden by the HUD's bind, and `PlayerDot` is never named by code, so both stay
    // as authored (`docs/ghidra/functions/ps4-omega-eu/hud-radar.md`).
    "Radar",
    "PlayerDot",
    // Detonator's weapon display, a frame of the clip's arc (`2048_hud\DetonatorWeapons.xml`,
    // authored by the Detonator layout alone).
    "DetonatorWeaponDisplay",
];

/// `DenyPickup`'s sheet rects for a refused red and a refused green pad (`DAT_81489160` and
/// `DAT_81489150`, `0x811963c6`).
pub const PAD_REFUSED_UV: [[u16; 4]; 2] = [[399, 301, 85, 86], [886, 201, 85, 86]];

/// `PickupIcon`'s per-weapon source rectangle, as [`oag_title::HudArt::pickup_icon_uv`]
/// carries it - `[U, V, W, H]` in `hud_2048.gxt` atlas pixels, indexed in
/// `oag_tables::weapons::Weapon::ALL`'s order.
///
/// **Read off `eboot.elf`, not inferred from a frame.** `Hud_UpdatePickupIcon`
/// (`0x81194f9c`) indexes a 12-slot table at `g_pickup_icon_uv_table`
/// (`0x81489070`, confidence 90) by the held weapon's internal id and writes
/// the four values straight into `PickupIcon`'s own fields; the internal ids
/// (1 Rockets .. 11 LeachBeam) are reordered here onto `Weapon::ALL`'s own
/// axis. Full evidence, including the two entries checked pixel-for-pixel
/// against a live frame (Missile and Rocket) and the disc-level sanity check
/// (all eleven crop to a distinct, semantically correct icon), is
/// [`pickup-icon-uv-table.md`].
///
/// `Repulser` and `Shuriken` are `None`: the table has no entry past index 11,
/// matching `docs/gameplay/pickups.md` recording neither as implemented on
/// this title, not an unmeasured gap. `Disruptor` is Pure's own weapon and no
/// title but Pure authors it at all.
///
/// Weapon id 1 (Rockets) is special-cased in the executable onto a *second*
/// table selected by an unresolved "tier" read, one entry of which duplicates
/// this row's own value exactly - see the doc page's own caveat. Not modelled
/// here: this row is the table's fallback/default entry, which is what the
/// cross-checked frame actually showed.
///
/// [`pickup-icon-uv-table.md`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/ghidra/functions/vita-2048-eu-v104/pickup-icon-uv-table.md
pub const PICKUP_ICON_UV: [Option<[u16; 4]>; 14] = [
    Some([203, 201, 85, 86]), // Rocket
    Some([301, 201, 85, 86]), // Missile
    Some([692, 201, 85, 86]), // Quake
    Some([7, 201, 85, 86]),   // Cannon
    Some([7, 301, 85, 86]),   // Turbo
    Some([105, 301, 85, 86]), // Shield
    Some([790, 201, 85, 86]), // Autopilot
    Some([399, 201, 85, 86]), // Plasma
    Some([105, 201, 85, 86]), // Bomb
    Some([594, 201, 85, 86]), // Mine
    Some([496, 201, 85, 86]), // LeachBeam
    None,                     // Repulser - unimplemented on 2048
    None,                     // Shuriken - unimplemented on 2048
    None,                     // Disruptor - Pure-only weapon
];

/// The three HUD skins, as directory prefixes under `Data\XML\`.
///
/// On the same terms as [`oag_hd::hud::skins`], with one addition: this title
/// authors a *fourth* set, the bare root, that is not itself a selectable
/// skin - see [`DEMO`] and the module docs above.
pub mod skins {
    /// No prefix: the root set. **Not the played skin** - see [`DEMO`].
    pub const ROOT: &str = "";
    /// Wipeout 3's skin. Present, composes cleanly, unreferenced by any code
    /// path found so far.
    pub const WO3: &str = "wo3_hud/";
    /// Wipeout 2097's skin, on the same terms as [`WO3`].
    pub const RETRO_2097: &str = "2097_hud/";
    /// This title's own skin - the one `SpArcadeRaceManager_Construct` and
    /// its Elimination/SpeedLap/TimeTrial/Zone siblings actually construct a
    /// race's HUD from. See the module docs for the evidence.
    pub const PLAYED: &str = "2048_hud/";

    /// The bare root set's paths, read by [`DemoRaceManager_Construct`] -
    /// the attract-mode demo, not a mode a player reaches by starting a race.
    ///
    /// Kept distinct from [`played`] because the two skins are not shaped the
    /// same: the root carries Detonator and Duel, which 2048 never runs, and
    /// gives time trial and speed lap the same file where `2048_hud` gives
    /// them different ones.
    ///
    /// [`DemoRaceManager_Construct`]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/ghidra/functions/vita-2048-eu-v104/race-hud-selection.md
    pub mod demo {
        /// Single race.
        pub const ARCADE: &str = r"Data\XML\Arcade_HUD.xml";
        /// Time trial and speed lap both - unlike [`super::played`], this
        /// skin gives the two modes one shared file, the same shape both PSP
        /// discs use.
        pub const TIME_TRIAL: &str = r"Data\XML\TimeTrial_HUD.xml";
        /// See [`TIME_TRIAL`].
        pub const SPEED_LAP: &str = TIME_TRIAL;
        /// Zone.
        pub const ZONE: &str = r"Data\XML\Zone_HUD.xml";
    }

    /// The HD and Fury Campaigns' modes (`SP*RaceManager_Construct`), under [`PLAYED`].
    pub mod campaign {
        /// Time trial, and Speed Lap with it.
        pub const TIME_TRIAL: &str = r"Data\XML\2048_hud\TimeTrial_HUD_HD.xml";
        /// Zone.
        pub const ZONE: &str = r"Data\XML\2048_hud\Zone_HUD_HD.xml";
        /// Eliminator.
        pub const ELIMINATION: &str = r"Data\XML\2048_hud\Elimination_HUD_HD.xml";
    }

    /// [`PLAYED`]'s paths - what [`LAYOUTS`](super::LAYOUTS) reads.
    pub mod played {
        /// Single race, constructed directly by `SpArcadeRaceManager_Construct`.
        pub const ARCADE: &str = r"Data\XML\2048_hud\Arcade_HUD.xml";
        /// Eliminator.
        pub const ELIMINATION: &str = r"Data\XML\2048_hud\Elimination_HUD.xml";
        /// Time trial - its own file, distinct from [`SPEED_LAP`].
        pub const TIME_TRIAL: &str = r"Data\XML\2048_hud\SpeedLap_TimeTrial_HUD.xml";
        /// Speed lap - its own file, distinct from [`TIME_TRIAL`].
        pub const SPEED_LAP: &str = r"Data\XML\2048_hud\SpeedLap_HUD.xml";
        /// Zone.
        pub const ZONE: &str = r"Data\XML\2048_hud\Zone_HUD.xml";
        /// This title's own bonus mode. `oag_race::Mode` has no rules for it
        /// yet, so nothing reads this today; kept so the skin's own file set
        /// is complete against the archive.
        pub const ZOMBIE: &str = r"Data\XML\2048_hud\Zombie_HUD.xml";
        /// Multiplayer tag, on the same terms as [`ZOMBIE`].
        pub const MP_TAG: &str = r"Data\XML\2048_hud\MPTag_HUD.xml";
        /// Detonator: the only Detonator layout the executable names, a text-only score and
        /// stage skin on `2048_hud\DetonatorWeapons.xml`
        /// (`docs/ghidra/functions/ps3-hdfury-eu/detonator-hud.md`, "2048 and Omega").
        pub const DETONATOR: &str = r"Data\XML\2048_hud\Detonator_HUD_HD.xml";
        /// Zone Battle: `SPNitroRaceManager_Construct` and its multiplayer twin load it
        /// (`docs/ghidra/functions/vita-2048-eu-v104/race-hud-selection.md`).
        pub const ZONE_BATTLE: &str = r"Data\XML\2048_hud\ZoneBattle_HUD_HD.xml";
    }
}

/// The layout entries themselves - the bare root set. Kept for
/// [`skins::demo`] and to mirror [`oag_hd::hud::layouts`]'s shape; **not**
/// what [`LAYOUTS`] reads. See the module docs.
pub mod layouts {
    /// Single race.
    pub const ARCADE: &str = super::skins::demo::ARCADE;
    /// Time trial.
    pub const TIME_TRIAL: &str = super::skins::demo::TIME_TRIAL;
    /// Speed lap - the time trial's, on this skin. See
    /// [`skins::demo::SPEED_LAP`](super::skins::demo::SPEED_LAP).
    pub const SPEED_LAP: &str = super::skins::demo::SPEED_LAP;
    /// Zone.
    pub const ZONE: &str = super::skins::demo::ZONE;
}

/// Every root layout the archive ships, played skin first.
///
/// 25: the eight bare-root files (shared with [`oag_hd::hud::ROOTS`]'s own
/// eight, Detonator and Duel included even though this build never reads
/// them), the seven under [`skins::PLAYED`], and five each under
/// [`skins::WO3`] and [`skins::RETRO_2097`]. The archive ships a 26th
/// `*_HUD.xml` - `Data\XML\SplitScreenZone_hud\Zone_HUD.xml` - excluded on the
/// same terms [`oag_hd::hud::ROOTS`] excludes its own split-screen family:
/// nothing in this project draws two viewports.
/// `crates/hud/tests/vita_2048_hud_ground_truth.rs` re-derives this from the
/// archive's own manifest rather than trusting it.
pub const ROOTS: &[&str] = &[
    skins::played::ARCADE,
    skins::played::ELIMINATION,
    skins::played::MP_TAG,
    skins::played::SPEED_LAP,
    skins::played::TIME_TRIAL,
    skins::played::ZOMBIE,
    skins::played::ZONE,
    r"Data\XML\Arcade_HUD.xml",
    r"Data\XML\Detonator_HUD.xml",
    r"Data\XML\Duel_HUD\Duel_HUD.xml",
    r"Data\XML\Elimination_HUD.xml",
    r"Data\XML\MPTag_HUD.xml",
    r"Data\XML\SpeedLap_HUD.xml",
    r"Data\XML\TimeTrial_HUD.xml",
    r"Data\XML\Zone_HUD.xml",
    r"Data\XML\2097_hud\Arcade_HUD.xml",
    r"Data\XML\2097_hud\Elimination_HUD.xml",
    r"Data\XML\2097_hud\SpeedLap_HUD.xml",
    r"Data\XML\2097_hud\TimeTrial_HUD.xml",
    r"Data\XML\2097_hud\Zone_HUD.xml",
    r"Data\XML\wo3_hud\Arcade_HUD.xml",
    r"Data\XML\wo3_hud\Elimination_HUD.xml",
    r"Data\XML\wo3_hud\SpeedLap_HUD.xml",
    r"Data\XML\wo3_hud\TimeTrial_HUD.xml",
    r"Data\XML\wo3_hud\Zone_HUD.xml",
];

/// Which events post each announcer line
/// (`docs/ghidra/functions/vita-2048-eu-v104/race-voices.md`). The arcade race's end posts no
/// "race complete", and the Zone bank holds neither that nor a place line.
const RACE_VOICES: oag_title::lap_hud::RaceVoices = {
    use oag_title::lap_hud::RaceClass::{Elimination, Race, Trial, Zone};
    oag_title::lap_hud::RaceVoices {
        perfect_lap: &[Race, Trial, Elimination, Zone],
        new_lap_record: &[Race, Trial, Elimination],
        final_lap: &[Race, Trial, Elimination],
        complete: &[Trial, Elimination],
        place: &[Race, Trial, Elimination],
    }
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_root_is_named_once() {
        let mut seen: Vec<&str> = ROOTS.to_vec();
        seen.sort_unstable();
        let before = seen.len();
        seen.dedup();
        assert_eq!(seen.len(), before);
        assert_eq!(before, 25);
    }
}
