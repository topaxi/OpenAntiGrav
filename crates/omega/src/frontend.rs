//! Omega's front end, read off its own `data09.psarc` copy of
//! `skin.xml`/`mainmenu_definition.xml`/`additional_definition.xml` - not
//! copied from [`oag_hd::frontend`], even though every number below turns out
//! to match HD's to the digit. See `docs/formats/omega-frontend.md` for the
//! full census this module's numbers were re-derived against, and
//! `crates/omega/tests` for the ground-truth check that reads them back off
//! the archive.
//!
//! # What is *not* here, and why
//!
//! - **[`BOOT`]'s provenance is [`oag_title::Provenance::Declared`], and
//!   stays that way for this lane.** shadPS4 runs Omega, but `oag_trace`
//!   has no transport to it (its list is PCSX2/PPSSPP/RPCS3) and nothing has
//!   watched an Omega boot the way HD's three RPCS3 runs did before
//!   [`oag_hd::frontend::BOOT`] upgraded. See [ADR-0025].
//! - **[`MENU_BLOCKS`] is HD's, inherited and not measured on Omega.** The
//!   numbers are read out of HD's `EBOOT.elf`, nothing is authored in any XML,
//!   and nobody has disassembled Omega's PS4 executable. It is carried over
//!   because the one thing that can be checked agrees (Omega's `file2.gnf`
//!   decodes to HD's `file2.gtf` exactly) and because without it the menu is
//!   bare labels on a flat box, which the maintainer reported on 2026-10-06
//!   as not rendering correctly. Labelled where it is declared.
//! - **No race box of its own pages.** `racebox_definition.xml` exists in `data09.psarc` and
//!   is HD's dialect; its `Single Player` page is not walked, so `race_box` stays `None` - see
//!   `docs/formats/omega-status.md`.
//!
//! [ADR-0025]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0025-a-boot-chain-carries-its-provenance.md

/// Omega's menu layout, out of `data09.psarc`'s `skin.xml`/
/// `mainmenu_definition.xml`/`additional_definition.xml`.
///
/// Every field below was read directly against the archive (see
/// `crates/omega/tests`), not copied from [`oag_hd::frontend::MENU_SKIN`] -
/// the fact that the numbers agree is the finding
/// `docs/formats/omega-frontend.md`'s "`FEGlobals` is bit-identical to HD's"
/// section already made, confirmed independently here rather than assumed.
pub const MENU_SKIN: &oag_title::MenuSkin = &oag_title::MenuSkin {
    // `skin.xml` authors no `<Movie>` tag with an explicit width/height the
    // way HD's own six copies do (checked: none found in `data09`'s copy) -
    // but `Studio Logo`'s own `<Movie>` widget states `Width="1920"
    // height="1080"`, and every widget coordinate in the file (`x="1340"`,
    // `y="994"`-scale values in `mainmenu_definition.xml`) reads consistently
    // against that grid. Confidence carried at HD's own level for the same
    // reason: one authored `1920x1080` widget plus a whole file of
    // coordinates consistent with it, not a second independent copy to agree
    // with the way HD had six.
    space: (1920.0, 1080.0),
    // `FEGlobals->MenuXOffset`/`MenuYOffset`/`MenuScale`, read directly:
    // `800`/`300`/`1.0`. Matches HD's to the digit.
    menu_x: 800.0,
    menu_scale: 1.0,
    // `FEGlobals->TitleXOffset`/`TitleYOffset`/`TitleScale`: `194`/`62`/`1.0`.
    title_x: 194.0,
    title_y: 62.0,
    title_scale: 1.0,
    // `mainmenu_definition.xml`'s own title widget: `<Text idstring="FE_MM"
    // font="Title" x="FEGlobals->TitleXOffset" y="FEGlobals->TitleYOffset"
    // color="FEGlobals->HD_Grey">`.
    title_font: Some("Title"),
    body_font: None,
    small_font: None,
    stats_font: None,
    snapped_pens: false,
    bearing_pens: false,
    one_pass_text: false,
    default_face_is_row_face: true,
    // Not authored, on HD's own terms: Omega's main menu is the same
    // `<HorizMenu>` idiom HD's is (see `strip` below), so there is no
    // vertical `<Menu>` first row to converge on either.
    first_row_y: None,
    // A measured field and nothing measured - no capture of Omega running
    // exists in this project.
    row_extra_leading: None,
    menu_font: None,
    menu_face_in_boot: false,
    // `FEGlobals->TextColor`: `0xFFFFFFFF`, matching HD's.
    text: Some(0xFFFF_FFFF),
    // `None`, so the title draws in the frame's own ink (`Skin::title_color`):
    // `mainmenu_definition.xml`'s title authors `color="FEGlobals->HD_Grey"`,
    // as the frame's marks do, and `HD_Grey` is whatever `WOHD_Colours` sets it
    // to (`0xFF010001`), not `TitleColor`'s `0xFF646464` this field held while
    // the template was unread. Reading it off the marks keeps the title and the
    // chrome one colour without a number here.
    title: None,
    background: None,
    // `None` for HD's reason (the highlight is the FE style's `HD_Blue`, and a
    // number here would hard-code one style). Which style Omega runs is read now:
    // `colour_template` below, `WOHD_Colours`, whose `HD_Blue` is `0xffee0707`.
    selected: None,
    selected_pulse_period_secs: None,
    selector_origin: None,
    pulse_text_glow: true,
    glow_by_texel: false,
    // Not independently re-measured this lane - carried at HD's own
    // confidence-70 figure since Omega's own front end spreads transitions
    // the same wide way HD's does (`0.4`, `0.5` and others all appear in the
    // files this module reads), and no capture exists to pick a dominant one.
    transition_secs: 0.5,
    page_zoom: oag_title::PageZoom::Assumed,
    change_drops_presses: false,
    // `mainmenu_definition.xml`'s own `<HorizMenu name="Mode" focus="true"
    // transition="0.4" delay="0.2"><Values align="left" x="160" y="125"
    // color="0xff705070">` - read directly, matches HD's to the digit.
    strip: Some(oag_title::MenuStrip {
        x: 160.0,
        y: 125.0,
        color: 0xFF70_5070,
        // Not independently confirmed live on Omega (HD's own confirmation
        // was a captured settings-screen frame; no Omega capture exists) -
        // carried as the same global name since `HD_Blue` is declared in
        // Omega's own `skin.xml` unchanged.
        selected_fill: Some("HD_Blue"),
    }),
    blocks: Some(MENU_BLOCKS),
    // `additional_definition.xml`'s own `<Item OffsetX="160" OffsetY="170">`
    // (three `type="Settings"` screens) - read directly, matches HD's x/y to
    // the digit. `pitch`/`text_scale` not independently re-measured this
    // lane (the row-stepping and label-scale values HD's own page reads off
    // the same widget kind); carried at HD's figures since the two widgets
    // otherwise agree exactly.
    settings: None,
    list: Some(oag_title::MenuList {
        x: 160.0,
        y: 170.0,
        pitch: 50.0,
        text_scale: 0.8,
    }),
    help_text: None,
    glow: None,
    detail_in_title_ink: true,
    off_row_percent: (50, 75),
};

/// The boot order Omega's `skin.xml` declares, read redirect by redirect out
/// of `data09.psarc` - **not watched**, see this module's own doc comment.
///
/// Same eight screens, same order, as [`oag_hd::frontend::BOOT_CHAIN`] - and
/// **no dead `LogoFMV`**, confirmed absent from `data09`'s `skin.xml` the
/// same way it is absent from HD's own `DATA00`/`DATA05`/`DATA06` family.
pub const BOOT_CHAIN: &[oag_title::BootStep] = &[
    oag_title::BootStep::screen(states::LANGUAGE_SELECTION),
    oag_title::BootStep::screen(states::PRE_FMV_CONNECT),
    oag_title::BootStep::playing(states::STUDIO_LOGO, names::STUDIO_LOGO_MOVIE),
    oag_title::BootStep::screen(states::EPILEPSY_WARNING),
    oag_title::BootStep::screen(states::FIRST_PLAY),
    oag_title::BootStep::screen(states::SAVE_WARNING),
    oag_title::BootStep::screen(states::EULA),
    oag_title::BootStep::screen(states::UPDATE_ANNOUNCEMENT),
];

/// Omega's boot sequence, as data, with [`BOOT_CHAIN`] as its order.
///
/// **`provenance` is [`oag_title::Provenance::Declared`]** - read out of the
/// XML, never watched. See this module's own doc comment and [ADR-0025].
///
/// [ADR-0025]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0025-a-boot-chain-carries-its-provenance.md
pub const BOOT: &oag_title::BootProfile = &oag_title::BootProfile {
    provenance: oag_title::Provenance::Declared,
    chain: BOOT_CHAIN,
    reel: None,
    // Omega's menus sit on the same real-time backdrop idiom HD's do
    // (`Top FE Screen`/`FE Screen`), not a looping movie - no entry to name,
    // on the same terms `oag_hd::frontend::BOOT`'s own `None` states.
    menu_backdrop: None,
    // The `BackgroundAnim` scene is the only backdrop Omega has of its own: it ships
    // no `.points2` clouds for the Fury widget. See
    // `docs/ghidra/functions/ps3-hdfury-eu/menu-backdrop-scene.md`.
    menu_scene: true,
    picker_backdrop_parent: None,
    storage_warning: None,
    picker_from_loaded_faces: true,
    fallback_globals: &[],
    // `FUN_0154dd80`, the boot screen's constructor, compares `"HD"` with
    // itself to choose between `WOHD_Colours` and `Fury_Colours` and so always
    // takes the first, on the patch's `eboot.bin` as well as the base's - see
    // `docs/formats/omega-frontend.md`, "The colour-skin switch".
    colour_template: Some("WOHD_Colours"),
    unused_styles: &[oag_title::boot::UnusedStyle {
        colour_template: "Fury_Colours",
        loading: crate::loading::FURY,
    }],
    fallback_images: &[],
};

/// The circuit-model scene of each circuit Omega ships a `fe` scene for in
/// `data00.psarc`: the twelve pairs HD names, under Omega's own folder names
/// (`02_metropia`, `03_moa_therma`), then 2048's ten circuits under
/// `environments2048`, each `fe/Track01.vex`, and the four Zone circuits
/// (`zone_1..4`, `fe/track01.vex`), which the screen lists as `25_Track` to
/// `28_Track`. Looked up by folder, so the order carries nothing (HD's is its
/// record order; Omega's is unmeasured).
const CIRCUIT_MODELS: [oag_title::CircuitModel; 26] = {
    const fn row(environment: &'static str, file: &'static str) -> oag_title::CircuitModel {
        oag_title::CircuitModel { environment, file }
    }
    [
        row("01_vineta_k", "track01.vex"),
        row("15_anulpha_pass", "track08.vex"),
        row("03_moa_therma", "track03.vex"),
        row("04_chenghou_project", "track04.vex"),
        row("02_metropia", "track02.vex"),
        row("10_sebenco_climb", "track06.vex"),
        row("05_ubermall", "track05.vex"),
        row("12_sol_2", "track07.vex"),
        row("talons_junction", "talons_junction.vex"),
        row("amphiseum", "amphiseum.vex"),
        row("modesto_heights", "modesto.vex"),
        row("tech_de_ra", "tech_de_ra.vex"),
        row("zone_1", "track01.vex"),
        row("zone_2", "track01.vex"),
        row("zone_3", "track01.vex"),
        row("zone_4", "track01.vex"),
        row("altima", "Track01.vex"),
        row("arena", "Track01.vex"),
        row("bridge", "Track01.vex"),
        row("cathedral", "Track01.vex"),
        row("mall", "Track01.vex"),
        row("park", "Track01.vex"),
        row("sol", "Track01.vex"),
        row("square", "Track01.vex"),
        row("subway", "Track01.vex"),
        row("tower", "Track01.vex"),
    ]
};

/// The touch vocabulary Omega keeps: 2048's campaign map and nothing else of
/// the Vita shell (no `GameModeChoice`, `Home` or `team` screen ships).
///
/// The map screen is `Cell Selection 2048` in `Campaign2048_Definition.xml`,
/// read by its own entry because `Skin.xml` does not include it
/// (`docs/formats/omega-frontend.md`, "The campaign-map content"). Its canvas
/// labels equal 2048's name for name and cell for cell
/// (`omega_2048_map_ground_truth`).
pub const TOUCH: &oag_title::TouchFrontEnd = &oag_title::TouchFrontEnd {
    label_face: None,
    game_mode_choice: &[],
    home: &[],
    team_screen: None,
    team_model: None,
    profile_model: None,
    canvas_screen: "Cell Selection 2048",
    canvas_definition: Some(r"Data\Plugins\Frontend\Gui\Campaign2048_Definition.xml"),
    // The same atlas name 2048 ships, as `.gnf`; the case is the archive's.
    canvas_texture: r"Data\FE\NewImages\canvasTexture.gnf",
    // **Chosen, not measured:** 2048's projection (`oag_2048::campaign::tier::MAP`,
    // read off the Vita executable), used on Omega because Omega's `SP.xml`
    // events and canvas labels carry 2048's cells (`omega_2048_map_ground_truth`);
    // no Omega executable readout of the quad exists.
    map_nodes: oag_title::NodeMap {
        scale: (4, 2),
        bias: (55, 25),
        group_offsets: &[(0, 0)],
        odd_column_drop: 0,
    },
    // 2048's button classes: the events carry the same `M_BUTTONSHAPE` values
    // (`omega_2048_map_ground_truth`).
    canvas_shapes: &oag_2048::campaign::shapes::ALL,
};

/// Omega's front end: the layout it authors and the boot order it takes.
/// The player's own turn, zoom and pan of the craft, read off Omega's `Team Selection` update
/// (`0x0157f360`), which carries HD's law with the same constants but a push scale of `3.5`
/// (`docs/ghidra/functions/ps3-hdfury-eu/team-selection-model.md`, "The player's own turn, pan
/// and zoom").
pub const SHIP_CONTROL: oag_title::ShipControl = oag_title::ShipControl {
    deadzone: 0.2,
    turn_rate: 1.0 / 30.0,
    turn_ease: 0.125,
    wrap: 3.1459,
    zoom_scale: 0.5,
    zoom_ease: 0.25,
    zoom_active: 0.1,
    fov_per_zoom: -60.0,
    // HD's reach (`[2.0, 1.0]`) scaled by the visible half-height at Omega's rest pose over HD's
    // (about 0.98 over 6.5 model units): the pose's units are ours, so the update's own
    // reach would fling the craft off the frame. **Chosen, not measured.**
    pan_scale: [0.3, 0.15],
    pan_ease: 0.125,
    push_decay: 0.875,
    push_scale: 3.5,
    idle_frames: 181,
    idle_step: 0.05,
    keeps_in_frame: false,
    turned_floor: 0.0,
};

pub const FRONT_END: &oag_title::FrontEnd = &oag_title::FrontEnd {
    root: names::FRONTEND_ROOT,
    language_plugins: LANGUAGE_PLUGINS,
    disc_strings: None,
    language_manifests: LANGUAGE_MANIFESTS,
    assumed_release: Some("CUSA-05670"),
    manual_hidden_serials: &[],
    menu: Some(MENU_SKIN),
    menu_ps2: None,
    back_button_ps2: None,
    back_button_psp: None,
    // HD's `FEGlobals`/`<HorizMenu>` vocabulary is the front end; `touch` is
    // only the 2048 campaign map the chooser hands off to.
    touch: Some(TOUCH),
    boot: BOOT,
    menu_frame: Some(states::FE_SCREEN),
    // The eight `.gnf` that are HD's `.gtf` bytes in HD's own row order,
    // measured against HD's file of the same stem: the nine-patch and its two
    // marks, the rule texture `skin.xml` stretches into the frame's two lines,
    // and four corner and square tiles. See `docs/formats/omega-status.md`.
    bottom_up_gnf: &[
        "file",
        "file2",
        "cursor",
        "corner",
        "corner2",
        "square",
        "line",
        "unlocked_corner",
    ],
    runtime_palette_faces: false,
    legend_flow: Some(oag_title::legend::LegendFlow {
        gap: 20.0,
        word_after: oag_title::legend::WordAfter::GlyphWidthPlus(14.0),
        snap_pen: false,
    }),
    // See this module's own "What is not here" section.
    race_box: None,
    // Omega's own `Team Selection`, `Team Selection Player 1` and `Player 2` (`data09`), HD's
    // dialect: HD's reader parses them as they stand. The logos sit under `hdships\<Team>\FE`
    // (`TITLE.race.ship_dir`) and the rosters' models and ratings come from the teams definition
    // (`race::TEAM_VARIANTS`); see `docs/formats/omega-status.md`, "Ship Select".
    team_select: Some(names::TEAM_SELECTION_DEFINITION),
    track_select: Some(names::TRACK_SELECTION_DEFINITION),
    news: None,
    race_setup: None,
    list_screens: &[],
    page_headings: &[],
    track_label_overrides: &[],
    track_zone_labels: &[],
    card_track_aliases: &[],
    track_record_empty: "-",
    track_distance_authored: false,
    preview_meshes: false,
    ship_preview_hull: Some("ship.vex"),
    // Omega's screen update (`FUN_015a3b80`, `docs/ghidra/functions/ps4-omega-eu/team-selection-pose.md`)
    // writes the item's rotation (`+0.4307`, `-0.4438` over the player's turn), position (the
    // constants at `0x01854b20`: `0.4`, `0.1`, `-2.05`), scale (`0.1`) and lens (`100`) every
    // frame; the origin, `nearZ` and `ObeySafeZone` stay the widget's. Those draw the craft 2.5
    // times smaller than the frame shows, and `zoom` is the factor that fits it (fitted to one
    // frame, its cause unread).
    ship_preview_pose: Some(oag_title::ShipPose {
        rotation: [0.430_769_83, -0.443_762_5],
        position: [0.4, 0.1, -2.05],
        scale: 0.1,
        fov_degrees: 100.0,
        zoom: 2.5,
    }),
    // The same update runs HD's fit and eases its result into three fields nothing reads, so no
    // depth fit frames the craft and a step has no settle.
    ship_preview_fit: None,
    ship_control: Some(SHIP_CONTROL),
    circuit_models: &CIRCUIT_MODELS,
    // Omega's `PI_Track` authors `RotX`, `PosX`, `PosY`, `PosZ` and `Scale` (`RotX` 0.45, `PosZ`
    // -2.05, `Scale` 0.012 on Vineta K), in the widget's own scaled units; its screen's update is
    // not read, so HD's law is not borrowed and the widget draws as authored.
    circuit_turntable: None,
    circuit_fly_by: None,
    // HD-lineage `EndRace Results`/`EndRace Menu`, at HD's path. A 2048 event shows the
    // `2048Items` groups of the same screen.
    endrace_entry: Some(r"data\plugins\frontend\gui\endrace_definition.xml"),
    // `FUN_01557230` shows `2048Items` only for a 2048 event, the next two only
    // fill from the online leaderboards, and `ZBGridSideBarL` holds Zone
    // Battle's panels, which HD's copy authors none of. For a 2048 event it shows
    // `2048Items` and hides `HDFuryItems` and the loyalty group, and `FUN_014c49b0` swaps
    // the two XP blocks (`docs/ui/endrace-screens.md`, "Omega's widget groups" and
    // "Omega's 2048 event page").
    endrace_style: Some(
        oag_title::EndRaceStyle::measured(oag_title::EndRaceDialect::Field)
            .omitting(&[
                "2048Items",
                "RankingBlock",
                "RetrievingRecordsBlock",
                "ZBGridSideBarL",
            ])
            .showing_events(oag_title::EventGroups {
                omitted: &[
                    "HDFuryItems",
                    "HDFuryLoyaltyItems",
                    "RankingBlock",
                    "RetrievingRecordsBlock",
                    "ZBGridSideBarL",
                ],
                race_face: "eventxp_block",
                total_face: "totalxp_block",
            }),
    ),
    borrows_ps2_split_screens: false,
    model_lighting: Some(oag_title::ModelLighting {
        fury_file: OMEGA_MODEL_LIGHT,
        hd_file: OMEGA_MODEL_LIGHT,
        ps4: true,
        tone: None,
    }),
    // `FUN_0145af70`, the widget's `_SetCell`, writes `0xff808080` over the selected column
    // (`docs/ghidra/functions/ps3-hdfury-eu/ship-select-ring.md`, "Omega").
    hex_selected_fill: Some(0xff80_8080),
    // The ring's update computes white to this red to black inline, not a lookup of `HD_Blue`
    // (`FUN_0142caa0`, `docs/ghidra/functions/ps3-hdfury-eu/ship-select-ring.md`, "Omega").
    team_hex_ring_peak: Some(0xffee_0707),
};

/// The file Omega's front end lights its models with. Omega always runs the HD style, so the
/// one file serves both; its path and its keys are read from the package, **the loader that
/// picks it is not traced** (`docs/ghidra/functions/ps3-hdfury-eu/front-end-model-lighting.md`,
/// "Omega"). No tone stage: Omega's is its own `Tonemap` and its front end's adaptation is
/// unread.
pub const OMEGA_MODEL_LIGHT: &str = "data/fe/fe.EnvSettings";

/// Screen names, spelled exactly as `data09.psarc`'s `skin.xml` spells them -
/// confirmed identical to HD's own spellings for every one of these eight,
/// read directly rather than assumed.
pub mod states {
    pub const LANGUAGE_SELECTION: &str = "Language Selection";
    pub const PRE_FMV_CONNECT: &str = "PreFMVConnect";
    pub const STUDIO_LOGO: &str = "Studio Logo";
    pub const EPILEPSY_WARNING: &str = "EpilepsyWarning";
    pub const FIRST_PLAY: &str = "FirstPlay";
    pub const SAVE_WARNING: &str = "Save Warning";
    pub const EULA: &str = "EULA";
    pub const UPDATE_ANNOUNCEMENT: &str = "Update Announcement";
    pub const MAIN_MENU: &str = "Main Menu";
    /// `<Screen type="FEMain" name="Top FE Screen">`, [`FE_SCREEN`]'s parent -
    /// read directly, same nesting HD's own copy uses.
    pub const TOP_FE_SCREEN: &str = "Top FE Screen";
    /// `<Screen name="FE Screen">`, nested inside [`TOP_FE_SCREEN`] - the
    /// frame every menu screen draws inside. Not re-read field by field the
    /// way `oag_hd::frontend::states::FE_SCREEN`'s own doc comment quotes its
    /// `<ScreenClear>`/line widgets; confirmed present and nested correctly,
    /// not confirmed to carry the same three images.
    pub const FE_SCREEN: &str = "FE Screen";
}

/// The assets Omega's front-end XML names for itself, read directly rather
/// than assumed off HD's.
pub mod names {
    /// The front-end root. Same relative path as HD's, spelled with the same
    /// backslash/PascalCase convention this project's other titles use for
    /// readability - the archive's own directory entries are lowercase with
    /// forward slashes (`data/plugins/frontend/gui/skin.xml`), and
    /// `oag_assets`'s path folding resolves either spelling identically. Read
    /// off `data09.psarc`, confirmed present.
    pub const FRONTEND_ROOT: &str = r"Data\Plugins\Frontend\Gui\Skin.xml";

    /// `Team Selection` and its two per-player copies, at HD's own path (`data09`, 14,480 bytes).
    pub const TEAM_SELECTION_DEFINITION: &str =
        r"Data\Plugins\Frontend\Gui\Team_Selection_Definition.xml";

    /// `Track Creation`, at HD's own path; `data08` and `data09` carry it, and
    /// the front end's `skin.xml` includes it as HD's does.
    pub const TRACK_SELECTION_DEFINITION: &str =
        r"Data\Plugins\Frontend\Gui\Track_Selection_Definition.xml";

    /// `Studio Logo`'s own `<Movie>` widget:
    /// `src="Data/FE/Images/StudioLiverpool.bik"` - **the base name, not
    /// `_fury`**, matching HD's own finding that this is the one string that
    /// used to settle which PS3 archive was live.
    /// `StudioLiverpool_fury.bik` was not found in any of the nine Omega
    /// archives' path listings this lane checked - unlike HD, which still
    /// ships both cuts. Whether Omega unified the two or dropped Fury's is
    /// unread; `docs/formats/omega-frontend.md`'s own "Open" section already
    /// carries this as unresolved.
    pub const STUDIO_LOGO_MOVIE: &str = "Data/FE/Images/StudioLiverpool.bik";
}

/// What each Omega release offers: the rows of the executable's own language
/// table whose region mask matches the package, **not a manifest** - Omega has no
/// picker either.
///
/// `FrontendRoot_Construct` (0x013c3d53) formats `FUN_0174ca60`'s answer into
/// `Data/Plugins/languages\%s`. That function reads the console language
/// (`sceSystemServiceParamGetInt(1)`) and walks 23 rows at 0x01947160 (24 bytes
/// each: console id, index, name, region mask) for the one whose id matches and
/// whose mask meets the region word `Game_Main` stores at 0x02037c98 (0x0163ba10)
/// from `sceAppContentAppParamGetInt(1)`, which is `param.sfo`'s
/// `USER_DEFINED_PARAM_1`. Both EU packages carry 1. A console language with no
/// row for the region falls back per region (EU to `English`).
///
/// Mask 1 rows, in table order: English, French, Spanish, German, Italian, Dutch,
/// Portuguese, Russian, Finnish, Swedish, Danish, Norwegian, Polish - and
/// **Turkish only in the 1.07 patch's table** (file offset 0x9ba330, mask 1
/// there, 0 in the base's). The console requires the patch, so EU offers fourteen.
/// `american`, `japanese`, `korean`, `portuguesebr`, `spanishla`, the Chinese
/// pair and `arabic` ship on the disc and are not reachable on an EU package;
/// `portuguesebr` is **not reachable** (mask 2) and is listed last anyway: this
/// project offers Brazilian Portuguese on every title, and the disc's own text
/// for it is the base it should stand on rather than a copy of English
/// (`docs/ui/project-languages.md`) - chosen, not measured. Retail's EU store text counts twelve: not matched by
/// either table, corroboration only.
///
/// This project's PS4 extract keeps no `param.sfo`, so a source reports no serial
/// and [`oag_title::FrontEnd::assumed_release`] names this release for it. Order is the table's.
pub const LANGUAGE_MANIFESTS: &[oag_title::LanguageManifest] = &[oag_title::LanguageManifest {
    serial: "CUSA-05670",
    plugins: &[
        r"Languages\english",
        r"Languages\french",
        r"Languages\spanish",
        r"Languages\german",
        r"Languages\italian",
        r"Languages\dutch",
        r"Languages\portuguese",
        r"Languages\russian",
        r"Languages\finnish",
        r"Languages\swedish",
        r"Languages\danish",
        r"Languages\norwegian",
        r"Languages\polish",
        r"Languages\turkish",
        r"Languages\portuguesebr",
    ],
    overlays: &[],
    evidence: "omega-ps4-eu eboot FUN_0174ca60 table, region mask 1 (USER_DEFINED_PARAM_1 = 1); patch 1.07 table adds Turkish",
}];

/// The language plugins `data09.psarc` carries, in the archive listing's own
/// order (alphabetical, and therefore **not** a menu order, on the same
/// terms HD's own list states).
///
/// **Twenty-three against HD's sixteen**, and lowercase where HD's are
/// capitalised (`Languages\american`, not `Languages\American`) - confirmed
/// by direct directory listing, not assumed. `asia` is present as its own
/// directory and its role (a shared catch-all, or a distinct locale) was not
/// read.
pub const LANGUAGE_PLUGINS: &[&str] = &[
    r"Languages\american",
    r"Languages\arabic",
    r"Languages\asia",
    r"Languages\danish",
    r"Languages\dutch",
    r"Languages\english",
    r"Languages\finnish",
    r"Languages\french",
    r"Languages\german",
    r"Languages\italian",
    r"Languages\japanese",
    r"Languages\korean",
    r"Languages\norwegian",
    r"Languages\polish",
    r"Languages\portuguese",
    r"Languages\portuguesebr",
    r"Languages\russian",
    r"Languages\simplifiedchinese",
    r"Languages\spanish",
    r"Languages\spanishla",
    r"Languages\swedish",
    r"Languages\traditionalchinese",
    r"Languages\turkish",
];

/// The box behind every entry of the menu, carried over from `oag_hd::frontend::MENU_BLOCKS`.
///
/// **Inherited, not measured on Omega.** Every number is HD's executable's
/// (`Block_Item.cpp`, `HorizMenu_Item.cpp`, `List_Item.cpp`); nobody has read
/// Omega's `eboot.bin`. What supports carrying them: the nine-patch Omega
/// ships (`file2.gnf`) is HD's `file2.gtf` byte for byte once decoded, and the
/// three textures are named the way HD's loader names them. What does not
/// carry is the row order, see `oag_title::FrontEnd::bottom_up_gnf`.
pub const MENU_BLOCKS: oag_title::MenuBlocks = oag_title::MenuBlocks {
    frame_texture: r"Data\FE\Images\file2.gtf",
    cursor_texture: r"Data\FE\Images\cursor.gtf",
    arrow_texture: r"Data\FE\Images\HD_options_arrow.gtf",
    unselectable_arrow_texture: r"Data\FE\Images\NonSelectable_Arrow_HD.gtf",
    strip: oag_title::StripBlocks {
        // `HorizMenu_Construct`, `0x001b47c8`: `+0xe0 = 298.0`, the field
        // `HorizMenu_ParseXml` fills from `ItemWidth`.
        item_width: 298.0,
        // `HorizMenu_LayoutBlocks`, `0x001b4158`: `0x008ad5a0`.
        focus_extra: 70.0,
        // The same function: `0x008ad59c`, the block pitch's `+10` and the
        // label's inset.
        gap: 10.0,
        // `HorizMenu_AddEntryBlock`, `0x001b2b98`: `0x008ad4f0`.
        height: 64.0,
        // `HorizMenu_LayoutBlocks`: `0x008ad59c` and `0x008ad5a4`.
        underline_offset: (10.0, 35.0),
        // The same function: the `Image` child's `+0xac`/`+0xb0`.
        underline_size: (32.0, 16.0),
        // The same function's 17-frame counter: white for `0..7`, invisible
        // for `8..16`. Confidence 70 - see the page for the captures that
        // argue with it.
        underline_on_ticks: 8,
        underline_off_ticks: 9,
    },
    list: oag_title::ListBlocks {
        // `List_Construct`, `0x001bf7f8`: `+0x12c`, `+0x13c`, `+0x140`.
        label_width: 520.0,
        value_width: 280.0,
        value_focus_width: 340.0,
        // `List_CreateWidgets`, `0x001bdb48`: `0x008ad8d0`.
        gap: 10.0,
        // `Block_Construct`'s own default, `0x0018b818`, which `List` keeps.
        height: 40.0,
        // `List_CreateWidgets`: `0x008ad8cc` and `0x008ad8c8`.
        marker_offset: (8.0, 4.0),
        // `List_Construct`: `+0xe8..+0xf4` (32), `+0xf8` (-18), `+0xfc` (-30).
        arrow_size: 32.0,
        arrow_left_offset: -18.0,
        arrow_right_offset: -30.0,
        // `List_Update`, `0x001c03e0`, and measured at alpha `0.247` in
        // `hd-settings-screenshot-2/01.png`.
        arrow_inert: 0x3FFF_FFFF,
    },
    // `0x008ad594`, `0x008afc94` and `0x008ad9c0`: one sixth, in all three.
    ease: 1.0 / 6.0,
};
