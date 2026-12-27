//! Wipeout 2048's front end: its boot chain, its language plugins and its
//! touch-icon layout.
//!
//! Full reading in `docs/formats/2048-frontend.md`; the type this fills is
//! [`oag_title::FrontEnd`], widened for this title by [ADR-0054]. Read
//! directly off `PSP2/data.psarc` in
//! `data/extracted/vita/PCSF00007/base` and corroborated by one cold
//! Vita3K boot, 2026-09-20 - see [`BOOT_PROFILE`] for what that boot did and
//! did not confirm.
//!
//! # No `MenuSkin` here, and that is the point
//!
//! This module has no `MENU_SKIN` constant the way [`oag_pulse::frontend`],
//! [`oag_pure::frontend`] and [`oag_hd::frontend`] each do. 2048 authors no
//! `<FEGlobals>` block and no `<Menu>`/`<HorizMenu>` widget anywhere across
//! all 25 `NEWGUI` documents - `oag_title::FrontEnd::menu` stays `None` on
//! [`super::FRONT_END`], and [`TOUCH`] is what fills the axis instead. See
//! [ADR-0054] and `oag_title::touch`'s own module docs.
//!
//! [ADR-0054]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0054-a-touch-front-end-is-a-second-axis-not-a-menuskin-variant.md
//! [`oag_pulse::frontend`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/pulse/src/frontend.rs
//! [`oag_pure::frontend`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/pure/src/frontend.rs
//! [`oag_hd::frontend`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/hd/src/frontend.rs

use oag_title::{TouchButton, TouchFrontEnd};

/// Screen names, spelled exactly as `NEWGUI/Definition.xml` and
/// `NEWGUI/Bootup_Definition_EU.xml` spell them.
pub mod states {
    /// Leaves via `<UnityConBasic>`'s `MoveTo`, success and failure both to
    /// [`BOOT_STUDIO_LOGO`] - a network check the boot passes through
    /// unconditionally, not a fork.
    pub const BOOT_CONNECT: &str = "Boot Connect";
    /// The Studio Liverpool card. `<Redirect delay="4.0">` - matched to the
    /// second by five identical 0.75s Vita3K samples (~3.75s held).
    pub const BOOT_STUDIO_LOGO: &str = "Boot Studio Logo";
    /// Plays [`super::names::INTRO_MOVIE`]. Confirmed on Vita3K as a real,
    /// changing picture across ~90s of samples - a ship-history reel, not a
    /// logo card.
    pub const BOOT_INTRO_MOVIE: &str = "Boot Intro Movie";
    /// `type="HDDBoot"` - the save-data check. Not caught as a distinct
    /// Vita3K frame (plausibly sub-0.75s with a save already present), which
    /// does not contradict the declared order.
    pub const LOAD_SAVE_BOOTUP: &str = "Load Save Bootup";
    /// `WIPEOUT 2048` and `PRESS ANY BUTTON TO START` - confirmed byte for
    /// byte against `Legal_Line_Definition_EU.xml`'s own footer string on
    /// Vita3K.
    pub const TITLE_SCREEN: &str = "TitleScreen";
    /// Where [`TITLE_SCREEN`] goes on a press - the touch-icon grid
    /// [`super::TOUCH`] describes. **Not the next [`oag_title::BootStep`]
    /// in [`super::BOOT_PROFILE`]'s own chain**: a percentage-driven
    /// `LOADING...` screen and an attract-mode demo race sit in between on
    /// Vita3K, both undeclared in any `NEWGUI` file and neither walked by
    /// this build's own boot mechanism yet. See
    /// `docs/formats/2048-frontend.md`'s "Corroborated on Vita3K" section.
    pub const GAME_MODE_CHOICE: &str = "GameModeChoice";
    /// The five-icon row `newFEshell`'s `<TouchHomeButton>` redirects to -
    /// team, community, profile, options, extras. See [`super::TOUCH`]'s
    /// `home`.
    pub const HOME: &str = "Home";
    /// The touch shell itself: `<Screen name="newFEshell">`, whose
    /// `<TouchScroll>` holds the persistent `<FE3DCanvas>` map and the
    /// `<TouchCampaign>` widget - the screen the campaign is picked on, and
    /// the one `GameModeChoice`'s confirm tick redirects to.
    pub const NEW_FE_SHELL: &str = "newFEshell";
    /// Where a tap on a campaign event goes: `<TouchCampaign>`'s and
    /// `<FE3DCanvas>`'s shared `redirect="Launch 2048"`, and one of the five
    /// boot-mode strings the executable knows by name (`game-boot.md`).
    /// **Not a screen in any `NEWGUI` file** - it is the disc's own name for
    /// leaving the front end for a race, the way Pulse's `Launch Game` is.
    pub const LAUNCH_2048: &str = "Launch 2048";

    /// `Unlocks_Definition.xml`'s post-race cards.
    pub const UNLOCKS: &str = "Unlocks2048";
    /// `Unlocks_Definition.xml`'s replay of a craft's unlock movie, which Select Team's
    /// `replay_unlock` tiles redirect to.
    pub const TEAM_UNLOCK_VIDEO: &str = "team_unlock_video";

    /// `Team_Definition.xml`'s `teamshell->team`, the screen
    /// [`HOME`]'s `ER_TEAM` tile redirects to (`redirect="team"`). Fired and
    /// looked up by this bare name, not the nested path its own standalone
    /// parse computes - see [`super::includes`]'s module doc for why that is
    /// safe: `Screens::by_name` matches on the flattened `name` field
    /// regardless, and [`super::super::frontend`]'s `STATES` list is what
    /// registers the bare string the redirect actually names.
    pub const TEAM: &str = "team";
    /// `Profile_Definition.xml`'s `profileshell->profile`, `HOME`'s
    /// `FE_PROFILE` tile's `redirect`.
    pub const PROFILE: &str = "profile";
    /// `profile`'s own `profile_stats` sibling, one tap away either
    /// direction.
    pub const PROFILE_STATS: &str = "profile_stats";
    /// `Options_Definition.xml`'s `optionsshell->options`, the settings hub -
    /// reached from [`OPTIONS_CAMERA`]'s own tick-less back gesture, never
    /// directly from `Home` (see that constant).
    pub const OPTIONS: &str = "options";
    /// **What `HOME`'s `FE_OPT_PLUS` tile actually redirects to** - not
    /// [`OPTIONS`] itself. The disc jumps straight into the camera panel;
    /// `options`'s own four buttons are reached from there by an unauthored
    /// back gesture, not the other way around.
    pub const OPTIONS_CAMERA: &str = "OptionsCamera";
    pub const OPTIONS_AUDIO: &str = "OptionsAudio";
    pub const OPTIONS_CONTROLS: &str = "OptionsControls";
    pub const OPTIONS_PILOT: &str = "OptionsPilot";
    /// `options`'s own tick: `<ProfileController task="Auto Save">` then an
    /// unconditional `<Redirect delay="0.2">` to `Home` - a save this build
    /// has nothing to write, so it is a timed pass-through like
    /// [`BOOT_STUDIO_LOGO`]'s own delay.
    pub const SAVE_2048_OPTIONS: &str = "save_2048_options";
    /// `Community_Definition.xml`'s network-refusal screen -
    /// `HOME`'s `FE_COMMUNITY` tile's actual `redirect`, never `community`
    /// itself (which needs a live session this build never has and so is
    /// never entered, the same standing `GameModeChoice`'s three network
    /// modes carry).
    pub const COMMUNITY_ADHOC_CHECK: &str = "communityAdhocCheck";
    /// `Extras_Definition_EU.xml`'s `2048extrasshell->2048extras`, `HOME`'s
    /// `FE_EXTRAS` tile's `redirect`.
    pub const EXTRAS: &str = "2048extras";
    /// `2048extras`'s manual viewer - one tap away, plain `Text`/`Image`.
    pub const EXTRAS_MANUAL: &str = "manual3D";
    /// `2048extras`'s credits reel - one tap away, plain `Text` widgets.
    pub const EXTRAS_CREDITS: &str = "extrasCredits";
}

/// The screens the boot walks and the grids it lands on live in the root's
/// `<LoadXML>` includes, not in the root - and that is this title's shape,
/// not a gap in the reading.
///
/// `NEWGUI/Skin.xml` declares eight colour globals, the inherited `HD_Colours`
/// block and six `<LoadXML>` lines, and **no screen of its own**
/// (`docs/formats/2048-frontend.md`, the file quoted in full). Its first
/// include, `Definition.xml`, declares `overshell` -> `newFEshell` ->
/// `GameModeChoice`/`Home` and pulls in two more: `Bootup_Definition.xml`
/// (`localised="true"`, so really `Bootup_Definition_EU.xml`, holding
/// `Boot Connect`) and `Intro_Definition.xml` (the other four boot screens,
/// `Boot Studio Logo` through `TitleScreen`).
pub mod includes {
    /// The includes the boot follows, spelled as their `SrcRel` attributes
    /// are before any region suffix, in the order the files list them.
    ///
    /// **Ten files: the boot chain, its footer, the two grids, `Home`'s five
    /// destinations and the unlock screens.** `Skin.xml`'s five remaining
    /// includes are the in-race, end-race and demo overlays. Following every
    /// include was measured once: 46 textures into a 1024x6766 sprite sheet,
    /// for screens nothing samples; the others are the deliberate cost of
    /// drawing the screens a player reaches rather than leaving them a "screen
    /// not loaded" note. A list, the same way [`oag_title::FrontEnd::race_box`] names
    /// Pulse's one selection include by file rather than following its
    /// root's whole `LoadXML` list.
    pub const FOLLOWED: &[&str] = &[
        "Definition.xml",
        "Bootup_Definition.xml",
        "Intro_Definition.xml",
        // `TitleScreen`'s legal footer, `DirectEmbed="true"` and
        // `localised="true"`: one bare `<Text>` per territory, embedded
        // into the screen that names it.
        "Legal_Line_Definition.xml",
        "Team_Definition.xml",
        "Unlocks_Definition.xml",
        "Community_Definition.xml",
        "Profile_Definition.xml",
        "Options_Definition.xml",
        // `localised="true"`: `Extras_Definition_EU.xml` on this package,
        // the same territory switch `Bootup_Definition.xml` goes through.
        "Extras_Definition.xml",
    ];
    /// The region suffix a `localised="true"` include resolves to.
    ///
    /// **A package fact, not a choice.** `PCSF00007` - the serial under
    /// `data/extracted/vita/PCSF00007` and the only 2048 package this
    /// project has unpacked - is Sony's EU title id, and the EU boot file
    /// is the one the Vita3K capture matched byte for byte
    /// (`Legal_Line_Definition_EU.xml`'s `BOOT_LEGAL_TRADEMARK_FULL_EU`,
    /// `2048-frontend.md`'s "Corroborated on Vita3K" section). A USA or
    /// JP package would need its own serial mapped here; none is extracted.
    pub const LOCALISED_SUFFIX: &str = "_EU";
}

/// Entry names this module reads.
pub mod names {
    /// The front-end root: the colour globals, `HD_Colours`, and the
    /// `LoadXML` list pulling in the rest of `NEWGUI`. 2048's own name for
    /// what [`oag_pulse::names::FRONTEND_ROOT`]/[`oag_hd::names::FRONTEND_ROOT`]
    /// each are on their titles - no `<FEGlobals>` block, unlike either, see
    /// the module docs.
    ///
    /// [`oag_pulse::names::FRONTEND_ROOT`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/pulse/src/lib.rs
    /// [`oag_hd::names::FRONTEND_ROOT`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/hd/src/frontend.rs
    pub const FRONTEND_ROOT: &str = r"Data\Plugins\Frontend\NEWGUI\Skin.xml";
    /// The boot movie `<Movie name="LogoMovie">` names directly - a real
    /// `ftyp`/`mp42` MP4 container, which `oag-video` does not demux yet
    /// (`docs/formats/2048-frontend.md`'s "Movies are MP4" section). Wiring
    /// this into [`super::BOOT_PROFILE`] still gives a caller the right
    /// entry name to refuse by, rather than skipping the step outright.
    pub const INTRO_MOVIE: &str = r"Data\Videos\intro.mp4";
}

/// The seventeen plugins that carry a language, named exactly as
/// `PSP2/data.psarc`'s own manifest spells their directories - **all
/// lowercase**, unlike Wipeout HD's `Languages\American`-style PascalCase.
/// Read directly off the archive, 2026-09-20 (`cargo run -p oag-assets
/// --example psarc_list -- ... plugins/languages`), 17 present and 17
/// checked - see `docs/formats/2048-frontend.md`'s language-plugin section,
/// which corroborates the count without spelling every entry.
///
/// Listed in the order the archive lists them, alphabetical and therefore
/// not a menu order, the same caveat [`oag_hd::frontend::LANGUAGE_PLUGINS`]
/// carries for the same reason.
///
/// [`oag_hd::frontend::LANGUAGE_PLUGINS`]: https://github.com/topaxi/OpenAntiGrav/blob/main/crates/hd/src/frontend.rs
pub const LANGUAGE_PLUGINS: &[&str] = &[
    r"languages\american",
    r"languages\danish",
    r"languages\dutch",
    r"languages\english",
    r"languages\finnish",
    r"languages\french",
    r"languages\german",
    r"languages\italian",
    r"languages\japanese",
    r"languages\korean",
    r"languages\norwegian",
    r"languages\polish",
    r"languages\portuguese",
    r"languages\russian",
    r"languages\spanish",
    r"languages\swedish",
    r"languages\traditionalchinese",
];

/// What each 2048 release offers: the languages `FUN_8122eac0` can reach, **not
/// a manifest** - 2048 has no picker.
///
/// `FrontendRoot_Construct` (0x81063b48) formats one name into
/// `Data/Plugins/languages\%s` (0x8142afa8) and logs `Setting languages : %s`.
/// The name comes from `FUN_8122eac0`, which switches on a mode word at
/// 0x81541318 that `Game_Main` stores once (0x81003e00, `movs r7,#N`): **the EU
/// v1.04 executable stores 0 and the US v1.04 one 1** (file offset 0x4dfe, `00 27`
/// against `01 27`; the two elfs differ nowhere else in that routine).
///
/// - Mode 0 (EU) maps the Vita system language to French (2), Spanish (3),
///   German (4), Italian (5), Dutch (6), Portuguese (7), Russian (8), Finnish
///   (12), Swedish (13), Danish (14), Norwegian (15) or Polish (16), and
///   everything else - Japanese, American English, Korean, Chinese - to
///   `English`. Thirteen names; `american`, `japanese`, `korean` and
///   `traditionalchinese` ship on the disc and are unreachable.
/// - Mode 1 (US) reaches French (2), Spanish (3) and otherwise `American`.
/// - Modes 2 (Japanese or English) and 3 (English) exist in the code and no
///   release held here stores them, so they have no row.
///
/// The picker order is **chosen, not measured**: English (American on the US
/// release) first, then the console's language-id order. Confidence 90 on
/// membership, off two executables.
pub const LANGUAGE_MANIFESTS: &[oag_title::LanguageManifest] = &[
    oag_title::LanguageManifest {
        serial: "PCSF-00007",
        plugins: &[
            r"languages\english",
            r"languages\french",
            r"languages\spanish",
            r"languages\german",
            r"languages\italian",
            r"languages\dutch",
            r"languages\portuguese",
            r"languages\russian",
            r"languages\finnish",
            r"languages\swedish",
            r"languages\danish",
            r"languages\norwegian",
            r"languages\polish",
        ],
        overlays: &[],
        evidence: "2048 EU v1.04 eboot FUN_8122eac0, mode word 0 at Game_Main 0x81003e00",
    },
    oag_title::LanguageManifest {
        serial: "PCSA-00015",
        plugins: &[
            r"languages\american",
            r"languages\french",
            r"languages\spanish",
        ],
        overlays: &[],
        evidence: "2048 US v1.04 eboot, mode word 1 (file offset 0x4dfe), FUN_8122eac0 mode 1",
    },
];

/// The releases whose executable stores a region mode other than zero, which hides the base
/// MANUAL tile on `2048extras` (`docs/formats/2048-frontend.md`, "The EXTRAS row").
pub const MANUAL_HIDDEN_SERIALS: &[&str] = &["PCSA-00015"];

/// 2048's boot sequence, as far as this pass read and watched it.
///
/// **`Declared`, not `Measured` - one boot is not [ADR-0025]'s bar.** Wipeout
/// HD needed three independent cold boots on RPCS3 to move from `Declared` to
/// `Measured`; this title has exactly one, on Vita3K, 2026-09-17, and even
/// that one did not catch [`states::BOOT_CONNECT`] or
/// [`states::LOAD_SAVE_BOOTUP`] as distinct frames (both plausibly
/// sub-0.75s). What the one boot did do is corroborate the other three
/// screens in the declared order with content matching the XML exactly - the
/// Studio Liverpool card's own `delay="4.0"`, the real MP4 playing, and
/// `TitleScreen`'s footer text byte for byte - which is why this chain is
/// carried at all rather than withheld the way Wipeout HD's was before its
/// own captures. See `docs/formats/2048-frontend.md`'s "Corroborated on
/// Vita3K, 2026-09-17" section, confidence 80.
///
/// **Ends at [`states::TITLE_SCREEN`], not [`states::GAME_MODE_CHOICE`].**
/// The five rows `2048-frontend.md`'s own boot-chain table names are exactly
/// this chain; `GameModeChoice` is that table's *destination* column on row
/// 5, reached through an undeclared `LOADING...` screen and attract-mode demo
/// this build does not walk yet - see [`states::GAME_MODE_CHOICE`]'s own doc.
///
/// [ADR-0025]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0025-a-boot-chain-carries-its-provenance.md
pub const BOOT_PROFILE: &oag_title::BootProfile = &oag_title::BootProfile {
    provenance: oag_title::Provenance::Declared,
    chain: &[
        oag_title::BootStep::screen(states::BOOT_CONNECT),
        oag_title::BootStep::screen(states::BOOT_STUDIO_LOGO),
        oag_title::BootStep::playing(states::BOOT_INTRO_MOVIE, names::INTRO_MOVIE),
        oag_title::BootStep::screen(states::LOAD_SAVE_BOOTUP),
        oag_title::BootStep::screen(states::TITLE_SCREEN),
    ],
    // No off-path reel state has been found for this title - the boot-mode
    // strings `game-boot.md` documents (`RaceBox`, `MPStress`, ...) are debug
    // entry points selected off a command-line flag, not a `--reel`-shaped
    // state this build's own mechanism would walk.
    reel: None,
    // 2048's persistent background is `<FE3DCanvas>` (see `TOUCH`), not a
    // looping video - unlike Pulse's `Backdrop.PMF`.
    menu_backdrop: None,
    menu_scene: false,
    // No language-picker screen sits in this chain at all; the 17 plugins in
    // `LANGUAGE_PLUGINS` are read for their `<Font>`/string-table roles, not
    // for a picker screen this boot walks.
    picker_backdrop_parent: None,
    picker_from_loaded_faces: false,
    fallback_globals: &[],
    colour_template: None,
    fallback_images: &[],
};

/// 2048's touch-icon front end. See [`oag_title::TouchFrontEnd`] and the
/// module docs above for why this fills [`oag_title::FrontEnd::touch`]
/// rather than `menu`.
///
/// Every coordinate below was read directly off `NEWGUI/Definition.xml` and
/// `NEWGUI/Team_Definition.xml` in `PSP2/data.psarc`
/// (`data/extracted/vita/PCSF00007/base`), 2026-09-20 - **not** transcribed
/// from `docs/formats/2048-frontend.md`'s own prose, which quotes the shared
/// `140x140` icon size and the button names but not their individual `x`/`y`.
/// Confidence 92, the same cap that page puts on a claim read straight out of
/// the disc's own XML.
pub const TOUCH: &TouchFrontEnd = &TouchFrontEnd {
    // The labels' widths are `NEOSANS_BOLD.fnt`'s advances at scale 1, not the `Default`
    // (`NEOSANS_BOLD_LARGE`) face's at the same height
    // (`docs/formats/2048-frontend.md`, "The tile labels are in `NEOSANS_BOLD`").
    label_face: Some("NEOSANS_BOLD"),
    // `<Screen name="GameModeChoice" type="GameModeChoice_Screen">`'s six
    // `<TouchButton>`s as the v1.04 patch's `data1`/`data2` copy of the file
    // authors them (the base package's copy has four, one row at `y="190"`,
    // 140x140): two rows of three, `FE_RC_HD` and `FE_RC_FURY` beside the
    // single-player tile, in the file's own order.
    game_mode_choice: &[
        TouchButton {
            id: "FE_SP_CAMPAIGN",
            x: 228.0,
            y: 110.0,
            width: 135.0,
            height: 135.0,
        },
        TouchButton {
            id: "FE_RC_HD",
            x: 410.0,
            y: 110.0,
            width: 135.0,
            height: 135.0,
        },
        TouchButton {
            id: "FE_RC_FURY",
            x: 592.0,
            y: 110.0,
            width: 135.0,
            height: 135.0,
        },
        TouchButton {
            id: "FE_MP_CAMPAIGN",
            x: 228.0,
            y: 320.0,
            width: 135.0,
            height: 135.0,
        },
        TouchButton {
            id: "FE_ADHOC",
            x: 410.0,
            y: 320.0,
            width: 135.0,
            height: 135.0,
        },
        TouchButton {
            id: "FE_CROSSPLAY",
            x: 592.0,
            y: 320.0,
            width: 135.0,
            height: 135.0,
        },
    ],
    // `<Screen name="Home" type="Home">`'s five `<TouchButton>`s, in the
    // file's own order. The third and fourth (`FE_PROFILE`, `FE_OPT_PLUS`)
    // are the two of the nine buttons this type carries that author no
    // `name` attribute at all - `idstring` is what `oag_title::TouchButton::id`
    // holds for exactly that reason.
    home: &[
        TouchButton {
            id: "ER_TEAM",
            x: 86.0,
            y: 190.0,
            width: 140.0,
            height: 140.0,
        },
        TouchButton {
            id: "FE_COMMUNITY",
            x: 248.0,
            y: 190.0,
            width: 140.0,
            height: 140.0,
        },
        TouchButton {
            id: "FE_PROFILE",
            x: 410.0,
            y: 190.0,
            width: 140.0,
            height: 140.0,
        },
        TouchButton {
            id: "FE_OPT_PLUS",
            x: 572.0,
            y: 190.0,
            width: 140.0,
            height: 140.0,
        },
        TouchButton {
            id: "FE_EXTRAS",
            x: 734.0,
            y: 190.0,
            width: 140.0,
            height: 140.0,
        },
    ],
    // `Team_Definition.xml`'s `teamshell->team` screen, `type="team2048"`.
    team_screen: Some("team"),
    // That screen's `<Model name="ShipModel">`: `<Values OriginX="1400"
    // OriginY="264" z="-25.0" ...>`.
    team_model: Some(oag_title::ScreenModel {
        origin: (1400.0, 264.0),
        z: -25.0,
    }),
    // `Profile_Definition.xml`'s: `OriginX="1385" OriginY="540" z="-23.0"`.
    profile_model: Some(oag_title::ScreenModel {
        origin: (1385.0, 540.0),
        z: -23.0,
    }),
    // `newFEshell`'s own `<TouchScroll name="FeShellTouchScroll">` nests
    // `<FE3DCanvas>` - see `oag_title::TouchFrontEnd::canvas_screen`'s own
    // doc for why no `<CanvasLabel>` coordinate is carried here.
    canvas_screen: "newFEshell",
    canvas_definition: None,
    // Recovered, not authored on the widget - see
    // `oag_title::TouchFrontEnd::canvas_texture`'s own doc. Verified present
    // in the base package this session: `cargo run -p oag-assets --example
    // psarc_list -- ... canvasTexture` -> `data/FE/NewImages/canvasTexture.gxt`.
    canvas_texture: r"Data\FE\NewImages\canvasTexture.gxt",
    map_nodes: crate::campaign::tier::MAP,
    canvas_shapes: &crate::campaign::shapes::ALL,
};

/// The key an event card titles each HD-lineage circuit by: rows 0 to 27 of
/// the executable's `g_track_alias_table` (`0x814b1578` in the v1.04 `eboot.elf`),
/// the circuits DLC1 and DLC2 ship, one row per direction. Not derived from
/// `soundregister` (DLC2 breaks that). The table's remaining rows (2048's own
/// ten and the `WV_` scenes) are not listed: 2048's own events title
/// themselves from `m_displayName`
/// (`docs/ghidra/functions/vita-2048-eu-v104/circuit-name-key.md`, "The card's
/// key: the track alias table", confidence 85; read statically, no live run
/// watched the lookup).
pub const CARD_TRACK_ALIASES: &[oag_title::TrackAlias] = &[
    oag_title::TrackAlias {
        name: "Vineta_K",
        reversed: false,
        key: "01_Track",
    },
    oag_title::TrackAlias {
        name: "Anulpha_Pass",
        reversed: false,
        key: "08_Track",
    },
    oag_title::TrackAlias {
        name: "Moa_Therma",
        reversed: false,
        key: "03_Track",
    },
    oag_title::TrackAlias {
        name: "Chenghou_Project",
        reversed: false,
        key: "04_Track",
    },
    oag_title::TrackAlias {
        name: "Metropia",
        reversed: false,
        key: "02_Track",
    },
    oag_title::TrackAlias {
        name: "Sebenco_Climb",
        reversed: false,
        key: "06_Track",
    },
    oag_title::TrackAlias {
        name: "Ubermall",
        reversed: false,
        key: "05_Track",
    },
    oag_title::TrackAlias {
        name: "Sol_2",
        reversed: false,
        key: "07_Track",
    },
    oag_title::TrackAlias {
        name: "Vineta_K_R",
        reversed: true,
        key: "09_Track",
    },
    oag_title::TrackAlias {
        name: "Anulpha_Pass_R",
        reversed: true,
        key: "16_Track",
    },
    oag_title::TrackAlias {
        name: "Moa_Therma_R",
        reversed: true,
        key: "11_Track",
    },
    oag_title::TrackAlias {
        name: "Chenghou_Project_R",
        reversed: true,
        key: "12_Track",
    },
    oag_title::TrackAlias {
        name: "Metropia_R",
        reversed: true,
        key: "10_Track",
    },
    oag_title::TrackAlias {
        name: "Sebenco_Climb_R",
        reversed: true,
        key: "14_Track",
    },
    oag_title::TrackAlias {
        name: "Ubermall_R",
        reversed: true,
        key: "13_Track",
    },
    oag_title::TrackAlias {
        name: "Sol_2_R",
        reversed: true,
        key: "15_Track",
    },
    oag_title::TrackAlias {
        name: "Talons_Junction",
        reversed: false,
        key: "17_Track",
    },
    oag_title::TrackAlias {
        name: "Talons_Junction_R",
        reversed: true,
        key: "18_Track",
    },
    oag_title::TrackAlias {
        name: "Amphiseum",
        reversed: false,
        key: "19_Track",
    },
    oag_title::TrackAlias {
        name: "Amphiseum_R",
        reversed: true,
        key: "20_Track",
    },
    oag_title::TrackAlias {
        name: "Modesto_Heights",
        reversed: false,
        key: "21_Track",
    },
    oag_title::TrackAlias {
        name: "Modesto_Heights_R",
        reversed: true,
        key: "22_Track",
    },
    oag_title::TrackAlias {
        name: "Tech_De_Ra",
        reversed: false,
        key: "23_Track",
    },
    oag_title::TrackAlias {
        name: "Tech_De_Ra_R",
        reversed: true,
        key: "24_Track",
    },
    oag_title::TrackAlias {
        name: "Zone_1",
        reversed: false,
        key: "25_Track",
    },
    oag_title::TrackAlias {
        name: "Zone_2",
        reversed: false,
        key: "26_Track",
    },
    oag_title::TrackAlias {
        name: "Zone_3",
        reversed: false,
        key: "27_Track",
    },
    oag_title::TrackAlias {
        name: "Zone_4",
        reversed: false,
        key: "28_Track",
    },
];

/// 2048's front end, as [`oag_title::Title::front_end`] carries it.
///
/// **`menu: None`, `touch: Some(TOUCH)` - the one title in the corpus that
/// fills the second axis and not the first.** See the module docs for why:
/// this title's front end is real and read (its boot chain, its language
/// plugins), but it draws no `FEGlobals`/`<Menu>`/`<HorizMenu>` vocabulary
/// anywhere for [`oag_title::MenuSkin`] to hold.
pub const FRONT_END: &oag_title::FrontEnd = &oag_title::FrontEnd {
    root: names::FRONTEND_ROOT,
    language_plugins: LANGUAGE_PLUGINS,
    disc_strings: Some("2048"),
    language_manifests: LANGUAGE_MANIFESTS,
    assumed_release: None,
    menu: None,
    menu_ps2: None,
    back_button_ps2: None,
    back_button_psp: None,
    touch: Some(TOUCH),
    boot: BOOT_PROFILE,
    // No frame screen in this idiom - `newFEshell` is the touch shell itself,
    // not a `FE Screen`-style rule-and-corner-marks wrapper the way Pulse,
    // Pure and HD each author one.
    menu_frame: None,
    bottom_up_gnf: &[],
    runtime_palette_faces: false,
    legend_flow: None,
    // 2048's team/track pickers are the touch idiom `TOUCH` describes, not
    // the `oag_ui_screens::picker::Layout` dialect this field names a definition
    // file for.
    race_box: None,
    team_select: None,
    track_select: None,
    news: None,
    race_setup: None,
    list_screens: &[],
    page_headings: &[],
    track_label_overrides: &[],
    track_zone_labels: &[],
    card_track_aliases: CARD_TRACK_ALIASES,
    track_record_empty: "-",
    track_distance_authored: false,
    // Inert either way: `race_box` is `None`, so no picker opens to read
    // this. The real evidence that 2048 previews a mesh on its team screen
    // lives in `TOUCH::team_model` instead - see that field's own doc
    // for why it is not routed through this flag.
    preview_meshes: false,
    ship_preview_hull: None,
    ship_preview_pose: None,
    ship_preview_fit: None,
    ship_control: None,
    circuit_models: &[],
    circuit_turntable: None,
    circuit_fly_by: None,
    // Plain XML (not dictionary-shortened) in the base package's `data.psarc`;
    // `patch-v104/data2.psarc` re-ships only the `Legacy` sibling, so the base
    // copy is the live one. See `docs/ui/endrace-2048.md`.
    endrace_entry: Some(r"Data\Plugins\Frontend\NEWGUI\EndRace_Definition.xml"),
    endrace_style: Some(
        oag_title::EndRaceStyle::measured(oag_title::EndRaceDialect::Touch)
            .with_emblems(&crate::emblems::EMBLEMS),
    ),
    borrows_ps2_split_screens: false,
    model_lighting: None,
    hex_selected_fill: None,
    team_hex_ring_peak: None,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boot_chain_ends_at_title_screen() {
        assert_eq!(BOOT_PROFILE.chain.len(), 5);
        assert_eq!(BOOT_PROFILE.start().state, states::BOOT_CONNECT);
        assert_eq!(
            BOOT_PROFILE.chain.last().unwrap().state,
            states::TITLE_SCREEN
        );
        assert_eq!(BOOT_PROFILE.provenance, oag_title::Provenance::Declared);
    }

    #[test]
    fn the_intro_movie_is_the_only_step_that_plays_one() {
        let playing: Vec<_> = BOOT_PROFILE
            .chain
            .iter()
            .filter(|step| step.movie.is_some())
            .collect();
        assert_eq!(playing.len(), 1);
        assert_eq!(playing[0].state, states::BOOT_INTRO_MOVIE);
        assert_eq!(playing[0].movie, Some(names::INTRO_MOVIE));
    }

    #[test]
    fn every_language_plugin_is_lowercase_and_named_once() {
        let mut sorted = LANGUAGE_PLUGINS.to_vec();
        sorted.sort_unstable();
        let before = sorted.len();
        sorted.dedup();
        assert_eq!(sorted.len(), before, "no plugin listed twice");
        assert_eq!(before, 17, "2048-frontend.md counted 17");
        for plugin in LANGUAGE_PLUGINS {
            assert_eq!(
                *plugin,
                plugin.to_lowercase(),
                "2048's own plugin directories are lowercase, unlike HD's"
            );
        }
    }

    #[test]
    fn each_touch_grid_shares_one_icon_size() {
        for button in TOUCH.game_mode_choice {
            assert_eq!((button.width, button.height), (135.0, 135.0));
        }
        for button in TOUCH.home {
            assert_eq!((button.width, button.height), (140.0, 140.0));
        }
    }

    #[test]
    fn game_mode_choice_has_six_buttons_and_home_has_five() {
        assert_eq!(TOUCH.game_mode_choice.len(), 6);
        assert_eq!(TOUCH.home.len(), 5);
    }
}
