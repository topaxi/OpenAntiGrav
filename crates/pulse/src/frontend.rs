//! What Pulse's own front end is called, and when its dev/pub reel acts.
//!
//! Literals, in the [ADR-0022] sense: every state name here is a string from the
//! original's executable or from the front-end XML on the disc, and every frame
//! count was read out of `0x088d7e1c`. The state *machine* that drives them is
//! `oag_game::frontend` and stays there - a second title with different screen
//! names would reuse the whole of it.
//!
//! Where this build's sequence diverges from the disc's own is documented at
//! `docs/architecture/frontend-boot.md`, and the divergences are the composition
//! root's, not this table's.
//!
//! [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md

/// Frame counts at which the dev/pub reel state acts, from `0x088d7e1c`.
pub const PAUSE_FRAMES: [usize; 2] = [144, 231];
/// The frame at which the dev/pub reel state sets its finish flag.
pub const FINISH_FRAME: usize = 260;
/// How long a pause is held, in seconds.
pub const HOLD_SECONDS: f64 = 2.0;

/// State names this build drives. Every one is a literal from the original -
/// from its executable, or from the front-end XML on the disc.
pub mod states {
    /// The screen that plays `Data\Movies\Intro.PMF`, named by the front-end
    /// XML. This is the leg the disc's own boot runs.
    pub const LOGO_FMV: &str = "LogoFMV";
    /// The dev/pub reel's parent state.
    pub const INTRO: &str = "Intro Screen";
    /// The dev/pub reel state, spelled the way the original's own string
    /// literal is. Not on the disc's boot path; see
    /// `oag_game::frontend`'s module docs.
    pub const INTRO_MOVIE: &str = "Intro Screen->IntroMovie1";
    /// The one-shot redirect the reel state fires when it finishes or is
    /// skipped.
    pub const DEV_PUB_REDIRECT: &str = "DevPubRedirect";
    /// The one-shot redirect `LogoFMV`'s five skip buttons fire.
    ///
    /// A real screen in the front-end XML, and it holds nothing but a single
    /// `Redirect` with `forward="none"` - so its whole job is to leave, the
    /// same shape as [`DEV_PUB_REDIRECT`]. On the disc it goes to
    /// [`SHOW_LOGO`], which is where `LogoFMV`'s own `AutoRedirect` goes too;
    /// here it goes to [`LANGUAGE_SELECTION`], because the picker is what this
    /// build has next. See `oag_game::frontend`'s module docs.
    pub const LOGO_FMV_REDIRECT: &str = "LogoFMVRedirectScreen";
    /// The Pulse logo and PRESS START.
    ///
    /// **Spelled bare rather than as a path, and that is evidence rather than
    /// convenience.** In the XML this screen is nested three deep, at
    /// `Top FE Screen->FE Screen->Show Logo`, but the running machine's own
    /// current-state buffer reads `"Show Logo"`: at `0x08d0a820+0x18c` it was
    /// caught holding `"Show Logo\0election\0"`, the shorter name overwriting
    /// `"Language Selection"` in place. Every `goto` that reaches it spells it
    /// bare as well. Confidence **95**, runtime-observed - see
    /// `docs/ghidra/functions/psp-pulse-usa/main-loop.md`. What the buffer does
    /// with a name that genuinely needs its parents is not established, so
    /// nothing here concludes that the original's states are flat.
    pub const SHOW_LOGO: &str = "Show Logo";

    /// The boot screen whose task is `display warning icon`, which raises the save notice
    /// (`docs/ui/save-notice.md`, "Boot notice").
    pub const REMOVE_MEMORY_STICK_WARNING: &str = "RemoveMemoryStickWarning";
    /// The language picker.
    pub const LANGUAGE_SELECTION: &str = "Language Selection";
    /// Where picking a language goes, and where a race starts.
    pub const LAUNCH_GAME: &str = "Launch Game";
    /// The screen every menu is nested inside, and the one that carries
    /// Pulse's own frame: a light angled top bar and two bars framing the
    /// footer's news ticker, all three patches of one shared
    /// `Data\FE\Images\pulse_assets.mip`. Spelled bare rather than as
    /// `Top FE Screen->FE Screen`: `oag_game::screen::Screens::by_name`
    /// matches a screen's own `name`, not its path, the same as
    /// [`SHOW_LOGO`] already is for the same reason. See
    /// [`super::FRONT_END`]'s own `menu_frame`.
    pub const FE_SCREEN: &str = "FE Screen";
}

/// Pulse's save notice. The icon's box is the original's (`display warning icon` draws it at
/// (107, 104), 32x32); the dialog's box and the text's place are measured off the PSP's notice
/// (`docs/ui/save-notice.md`, "Boot notice").
const SAVE_NOTICE: oag_title::SaveNotice = oag_title::SaveNotice {
    screen: states::REMOVE_MEMORY_STICK_WARNING,
    // The PlayStation 2 raises it before the film and the title (`docs/ui/save-notice.md`,
    // "Boot notice"); its text is centred by eye, its own layout not being found.
    ps2: Some(oag_title::Ps2Notice {
        ahead_of: states::LOGO_FMV,
        body_top: 98.0,
    }),
    layout: oag_title::NoticeLayout {
        panel: Some([90.0, 59.0, 300.0, 121.0]),
        rules: None,
        icon: [107.0, 104.0, 32.0, 32.0],
        body: [155.0, 82.0],
        body_width: 225.0,
        text_global: None,
        flowed: true,
        answers: [[100.0, 186.0, 60.0, 18.0], [170.0, 186.0, 210.0, 18.0]],
    },
};

/// Pulse's boot sequence, cold-boot measured.
///
/// **The chain is the runtime's, not the XML's, and they disagree.** The disc's
/// own `Skin.xml` runs `Language Selection` first, its `LanguageAutoRedirect`
/// going on to `LogoFMV`. A cold boot of `pulse-psp-eu.chd` does not: the first
/// frame after power-on is *inside* `Data\Movies\Intro.PMF` - the movie's own
/// SCEE presents card, in a proportional font rather than the front end's bitmap
/// one - and the sequence runs on to `Show Logo` with no picker in between.
/// Confidence **90**, observed 2026-08-10.
///
/// This is the measurement that makes a boot sequence a per-title table rather
/// than anything derivable: the same question asked of Pure's XML gets the right
/// answer, and asked of Pulse's gets the wrong one. See [ADR-0023].
///
/// **Where the picker belongs on Pulse is still open.** This build puts it
/// between `LogoFMV` and `Show Logo`, which is where it has always been and is
/// the order that was asked for; the disc showed no picker there on a cold boot,
/// and what it does with an unset language is not established. Recorded in the
/// chain as this build's order, flagged here as unfinished rather than evidenced.
///
/// The save notice follows `Show Logo` as the disc's `Redirect` has it; the PlayStation 2
/// raises it first, through [`SAVE_NOTICE`]'s `ps2` (`docs/ui/save-notice.md`, "Where each disc
/// puts it").
///
/// [ADR-0023]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0023-boot-sequence-as-title-data.md
pub const BOOT_PROFILE: &oag_title::BootProfile = &oag_title::BootProfile {
    // Cold-booted under PPSSPP, and **this title is why the field exists**: the
    // disc's own `Skin.xml` declares the picker first and its runtime opens on
    // `LogoFMV` instead, so the declaration and the measurement disagree here in
    // exactly the way that makes reading one for the other a real bug.
    provenance: oag_title::Provenance::Measured,
    chain: &[
        oag_title::BootStep::playing(states::LOGO_FMV, crate::names::INTRO_MOVIE),
        oag_title::BootStep::screen(states::LANGUAGE_SELECTION),
        oag_title::BootStep::screen(states::SHOW_LOGO),
        oag_title::BootStep::screen(states::REMOVE_MEMORY_STICK_WARNING),
    ],
    // `Intro Screen->IntroMovie1` is real, evidenced code at `0x088d7e1c` with
    // its own frame holds - and its trigger is unknown, so it is reached by
    // `--reel` rather than at boot. See this module's own docs.
    reel: Some(oag_title::BootStep::playing(
        states::INTRO_MOVIE,
        crate::names::DEVPUB_REEL,
    )),
    menu_backdrop: Some(crate::names::BACKDROP_MOVIE),
    menu_scene: false,
    // The picker carries its own background on this title.
    picker_backdrop_parent: None,
    storage_warning: Some(SAVE_NOTICE),
    picker_from_loaded_faces: false,
    // Pulse's own `Skin.xml` declares every global its screens name.
    fallback_globals: &[],
    colour_template: None,
    unused_styles: &[],
    // No src-less widget found on this title yet.
    fallback_images: &[],
};

/// The PSP's page zoom, measured off two page pairs: the shallower page's scale at each
/// thirteenth of the change, and the deeper page growing linearly from 0.55
/// (`docs/ui/menus-original.md`, "The transition").
const PAGE_ZOOM: oag_title::PageZoom = oag_title::PageZoom::Measured {
    leaving: &[
        1.0, 1.026, 1.053, 1.079, 1.10, 1.13, 1.18, 1.23, 1.30, 1.40, 1.56, 1.81, 2.33,
    ],
    arriving_from: 0.55,
};

/// How Pulse lays its menus out and moves between them.
///
/// **Presentation, not structure.** The tree these numbers arrange is this
/// project's own (`assets/ui/menu.toml`, and `docs/architecture/menus.md` for
/// why); what is Pulse's here is where the rows sit, what colour they are, and
/// how a page change moves.
///
/// Every value is either read out of `Data\Plugins\PI001\GUI\Skin.xml`'s
/// `FEGlobals` block and `MainMenu_Definition.xml`, or measured off a capture
/// of the original under an emulator. `oag_title::MenuSkin`'s own field docs say
/// which is which, and `docs/ui/menus-original.md` carries the captures and the
/// confidence scores.
pub const MENU_SKIN: &oag_title::MenuSkin = &oag_title::MenuSkin {
    // The PSP's screen. **The PS2 pressing is not a second answer here**: this
    // table was read off `pulse-psp-usa.chd`, so 480x272 is where its numbers
    // came from whichever pressing is mounted, and the PS2's own 640x448 grid
    // is the source's rather than the title's. The caller scales one into the
    // other; see `oag_title::MenuSkin::space`.
    //
    // Reading the PS2 `Skin.xml`'s own `FEGlobals` would settle whether that
    // scaling is what the disc does - `oag_display::space::Space` records that
    // 30 of the 43 coordinates the two files share land within a pixel of the
    // ratio and 13 do not, so it is an approximation and not a derivation.
    space: (480.0, 272.0),
    // `FEGlobals->MenuXOffset`, and a capture puts the rows' left edge at
    // exactly 50.0.
    menu_x: 50.0,
    menu_scale: 1.0,
    title_x: 50.0,
    title_y: 0.0,
    title_scale: 1.0,
    // `MainMenu_Definition.xml`'s own title widget authors `font="title"`
    // (`TournamentLoad`'s says `font="Title"`), which resolves to the `Title`
    // slot - `Pulse_14.fnt`, 17px, against `menu`'s 22px `Pulse_20.fnt`.
    // Measured 2026-10-08 against a PPSSPP capture: nine glyphs of
    // `MAIN MENU` span 152 px of the 960-wide crop, 17 px a glyph, where the
    // 22px face gave 25 px. `Default` (`pulse_text.fnt`) stays loaded beside
    // it, see `body_font`.
    title_font: Some("Title"),
    body_font: Some("Default"),
    // `Small` and `Title` are both `Pulse_14.fnt` in Pulse's language plugins (`oag_ui::language::roles`),
    // so the third slot's `Title` atlas is the `small` face (`docs/ui/menus-original.md`, "The footer's button glyphs are Pulse_14's").
    small_font: Some("Title"),
    stats_font: None,
    snapped_pens: false,
    bearing_pens: true,
    one_pass_text: false,
    default_face_is_row_face: false,
    // `MainMenu_Definition.xml`'s menu widget, `y="32"`.
    first_row_y: Some(32.0),
    // Measured, not authored - see the field's own docs for the four menus this
    // came off and why the authored `gap` is not it.
    row_extra_leading: Some(6.0),
    menu_font: Some("menu"),
    menu_face_in_boot: true,
    text: Some(0xFF33_A6B9),
    title: Some(0xFF00_0000),
    // `FE Screen` opens with its own full-screen black `<Image>`, so
    // `Frame::marks` already paints over every pixel and the field stays
    // unneeded.
    background: None,
    // Measured. The XML states no selected colour at all - a 2026-09-05
    // frame-accurate capture (150 consecutive `Gfx_PresentFrame` hits) found
    // the selected label's own ink hitting exactly white at its peak, on three
    // independent cycles; this supersedes the two ad hoc, channel-clipped
    // samples this field used to hold. See `oag_title::MenuSkin::selected`.
    selected: Some(0xFFFF_FFFF),
    // Measured, same capture: an exact, repeating 33-presented-frame period
    // (30 Hz) across four consecutive cycles. See
    // `oag_title::MenuSkin::selected_pulse_period_secs`.
    selected_pulse_period_secs: Some(1.1),
    selector_origin: None,
    pulse_text_glow: true,
    glow_by_texel: false,
    transition_secs: 0.5,
    page_zoom: PAGE_ZOOM,
    change_drops_presses: true,
    // **A measurement, not a gap.** Pulse's main menu is a vertical `<Menu>`,
    // and no `<HorizMenu>` exists anywhere on either pressing: every blob of
    // `Data.wad`, `FE.wad` and `FEData.wad` on `pulse-psp-usa.chd` (1,411
    // files), of `Data.wad` on `pulse-psp-eu.chd` (1,138) and of `WADSP.WAD` on
    // `pulse-ps2-eu.chd` (193) was searched, and the literal appears in none of
    // them. See `oag_title::MenuStrip` for the whole census and for why a string
    // search finds a shortened element.
    strip: None,
    blocks: None,
    list: None,
    // Racebox's settings page, as the original draws it - see
    // `oag_title::MenuSettings`. `Single Player` is the screen, in
    // `RaceBox_Definition.xml`; this build's `race` page and the other
    // settings pages with options to change draw with its layout.
    settings: Some(oag_title::MenuSettings {
        file: r"Data\Plugins\PI001\GUI\RaceBox_Definition.xml",
        screen: "Single Player",
        pages: &[
            "race",
            "pulse-single",
            "window",
            "picture",
            "camera",
            "stereo",
            "hud",
            "game",
            "resolution",
            "detail",
            "effects",
            "system",
            "audio",
            "music",
            "controls",
            "buttons",
            "touch_controls",
            "pilots",
            "benchmark_options",
            "mod_detail",
        ],
        font: "Title",
        sheet: r"Data\FE\Images\pulse_assets.mip",
        arrow: [[289.0, 76.0, 9.0, 10.0], [314.0, 76.0, 9.0, 10.0]],
        arrow_glow: [[285.0, 98.0, 20.0, 22.0], [308.0, 98.0, 20.0, 22.0]],
        arrow_offset: [(-23.0, 5.0), (-13.0, 5.0)],
        glow_inset: (-5.0, -6.0),
    }),
    // `helptext0`'s own `y="50"`, 18 below the first row's `y="32"` - the same
    // 18 every other `helptext`/row pair in `MainMenu_Definition.xml` steps by.
    // `scale` used to be `13.0 / 22.0`, a ratio this project derived from two
    // differently-measured numbers because the subtitle drew through the
    // `menu` role's own 22px atlas, the only one the menu stage's renderer
    // loaded. `oag-game`'s menu stage now gives that renderer a second,
    // `Default`-role atlas beside the unchanged `menu`-role primary (see
    // `crates/ui-screens/src/shell/fonts.rs`'s `face_atlas_slot`), and routes this
    // widget's own `Draw::Text` to it (`oag_ui::menu::rows::draw_text_rows`).
    // `1.0` is that face's own native size, which is the 13px
    // `docs/ui/menus-original.md` already measured - so this needs no
    // derived ratio any more and no longer inherits its confidence 70.
    help_text: Some(oag_title::HelpText {
        offset_y: 18.0,
        scale: 1.0,
        color: 0xFFFF_FFFF,
    }),
    glow: Some(MENU_GLOW),
    detail_in_title_ink: false,
    off_row_percent: (50, 75),
};

/// What `Main Menu`'s texts stamp into the glow mask, read out of EDRAM on the PSP
/// (`oag_title::MenuGlow`): rows `110`, help line `128`. The PS2 pressing stamps no text
/// ([`PS2_MENU_SKIN`]'s `glow` is `None`).
const MENU_GLOW: oag_title::MenuGlow = oag_title::MenuGlow {
    row: 110,
    help: 128,
};

/// [`MENU_SKIN`] again, read off the PS2 pressing's own `Skin.xml` and
/// `Data\Plugins\PI001\GUI\MainMenu_Definition.xml` (`WADS2.WAD`, both off
/// `pulse-ps2-eu.chd`) instead of scaled from the PSP's.
///
/// **Why this exists**: `oag_game::menu::Skin::new`'s own doc says scaling
/// [`MENU_SKIN`] by the PS2's 640x448 grid is an approximation, and
/// `oag_display::space::Space`'s doc puts a number on it - 30 of 43 shared
/// coordinates land within a pixel of the ratio, 13 do not. This title's own
/// `<Menu>`/`helptext0` pair is one of the 13, and the miss was not cosmetic:
/// scaling the PSP's `helptext0.y - first_row_y = 18` by the space ratio
/// (`448 / 272 = 1.647`) gives `29.6`, while `row_pitch` scaled the same way
/// only grows to `33.9` - because the PS2's own `Pulse_20.fnt` loads
/// natively at 24px, not `22 * 1.647`. The subtitle crept ahead of the row
/// pitch it is supposed to sit inside, and by row two (`RACEBOX`/`COURSE`)
/// the two lines overlapped - a fresh PCSX2 capture of `pulse-ps2-eu.chd`'s
/// real `Main Menu` (`SCES-54748`, 2026-09-27) confirms the real disc does
/// not.
///
/// Every field but [`MenuSkin::row_extra_leading`] below is **authored**,
/// read directly off `WADS2.WAD` the same way [`MENU_SKIN`]'s own fields
/// were read off the PSP's `Data.wad`:
///
/// | field | PS2 `Skin.xml` / `MainMenu_Definition.xml` |
/// | --- | --- |
/// | `space` | `oag_display::space::Space::PS2.size` (`640x448`), the grid the file's own coordinates are already in |
/// | `menu_x`, `title_x` | `FEGlobals->MenuXOffset` = `FEGlobals->TitleXOffset` = `66` |
/// | `menu_scale` | `FEGlobals->MenuScale` = `1.0` |
/// | `title_y` | `FEGlobals->TitleYOffset` = `9` |
/// | `title_scale` | `FEGlobals->TitleScale` = `0.8` |
/// | `first_row_y` | `<Menu>` widget `y="53"` - shared by `Main Menu`, `Racebox` and `Additional` (Options), the same way the PSP's `32` is shared by `Main Menu` and `Racebox` |
/// | `help_text.offset_y` | `helptext0` `y="75"`, `75 - 53 = 22` |
///
/// `row_extra_leading` is **derived, not authored, and single-source**: the
/// file's own `<!-- +41 for each line -->` comment above `Main Menu`'s seven
/// `helptext` widgets states the row pitch outright, and `41 - 24` (this
/// source's own loaded `menu`-role line height) is `17`. The PSP's matching
/// constant (`6`) was corroborated on four screens across two faces before
/// this crate trusted it; this one has the pitch confirmed only on `Main
/// Menu` and the same `y="53"` corroborated on two more screens that carry
/// no `helptext` of their own to re-check the pitch with. Confidence
/// accordingly lower than the rest of this table, and worth a second
/// screen's `helptext` step before leaning on it anywhere but the pages this
/// build reads `Main Menu`/`Racebox` off.
///
/// `selected`, `selected_pulse_period_secs`, `background`, `strip`, `blocks`
/// and `list` are carried over from [`MENU_SKIN`] unchanged: none of the six
/// is a coordinate in [`MenuSkin::space`], so the PS2/PSP grid disagreement
/// that motivates the rest of this table does not touch them, and nothing has
/// measured a PS2-specific value for any of them to replace a PSP one with.
///
/// `title_font` is **authored**: the PS2's own heading widgets name the
/// `title` role (`docs/ui/menus-original.md`, "Pulse PS2's headings draw in the
/// Title face"). `body_font` keeps `Default` in the renderer's second slot, as
/// on the PSP.
pub const PS2_MENU_SKIN: &oag_title::MenuSkin = &oag_title::MenuSkin {
    // `oag_display::space::Space::PS2.size` - a literal here, not that type,
    // the same way `MENU_SKIN.space` above is a literal `(480.0, 272.0)`
    // rather than `Space::PSP.size`: `MenuSkin::space` is `(f32, f32)`, and
    // this crate has no dependency on `oag-display` to spend on holding the
    // richer type for one field.
    space: (640.0, 448.0),
    menu_x: 66.0,
    menu_scale: 1.0,
    title_x: 66.0,
    title_y: 9.0,
    title_scale: 0.8,
    // PS2-authored: see this skin's own doc.
    title_font: Some("Title"),
    body_font: Some("Default"),
    small_font: None,
    stats_font: None,
    snapped_pens: false,
    // Measured on both: the PSP's `Pulse_14.fnt` heading and legal line, the PS2's headings
    // (`docs/ui/menus-original.md`, "Pulse's text pens step up to whole units").
    bearing_pens: true,
    one_pass_text: true,
    default_face_is_row_face: false,
    first_row_y: Some(53.0),
    row_extra_leading: Some(17.0),
    menu_font: Some("menu"),
    menu_face_in_boot: true,
    text: Some(0xFF33_A6B9),
    title: Some(0xFF00_0000),
    background: None,
    selected: Some(0xFFFF_FFFF),
    selected_pulse_period_secs: Some(1.1),
    selector_origin: Some((-11.0, -14.0)),
    // Measured on the PS2 (`oag_title::MenuSkin::pulse_text_glow`): its card title draws no halo.
    pulse_text_glow: false,
    // Measured on the PS2 (`oag_title::MenuSkin::glow_by_texel`): the `Selector` stamps its texel alpha.
    glow_by_texel: true,
    transition_secs: 0.5,
    // Measured on two page pairs: the PS2 only crossfades.
    page_zoom: oag_title::PageZoom::None,
    // Inherited from PSP.
    change_drops_presses: true,
    strip: None,
    blocks: None,
    list: None,
    settings: None,
    help_text: Some(oag_title::HelpText {
        offset_y: 22.0,
        scale: 1.0,
        color: 0xFFFF_FFFF,
    }),
    // Measured on the PS2 (`docs/ui/campaign-screens.md`, "The front end's only alpha writer on the
    // PS2 is the Selector's sprite"): no text stamps the glow mask, so no row, help line or title does.
    glow: None,
    detail_in_title_ink: false,
    off_row_percent: (50, 75),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boot_leg_plays_the_movie_the_disc_opens() {
        assert_eq!(BOOT_PROFILE.start().state, states::LOGO_FMV);
        assert_eq!(
            BOOT_PROFILE.start().movie,
            Some(crate::names::INTRO_MOVIE),
            "cold-boot confirmed: the first frame after power-on is inside this movie"
        );
    }

    #[test]
    fn nothing_plays_after_the_picker() {
        // The regression guard for "Show Logo is static". It is Pulse's own
        // counterpart to Pure's `FMV Intro`, and the difference between the two
        // titles here is exactly what the profile exists to carry.
        // The PSP raises the save notice after START on the title, and it plays nothing.
        let title = BOOT_PROFILE
            .next_after(states::LANGUAGE_SELECTION, |_| true)
            .expect("the picker is not the last screen");
        assert_eq!(title.state, states::SHOW_LOGO);
        let notice = BOOT_PROFILE
            .next_after(title.state, |_| true)
            .expect("the title is not the last screen");
        assert_eq!(notice.state, states::REMOVE_MEMORY_STICK_WARNING);
        assert!(notice.movie.is_none() && title.movie.is_none());
    }

    #[test]
    fn the_playstation_2_raises_the_notice_before_the_film() {
        let ps2 = BOOT_PROFILE
            .storage_warning
            .and_then(|notice| notice.ps2)
            .expect("a PlayStation 2 place");
        assert_eq!(ps2.ahead_of, BOOT_PROFILE.start().state);
    }

    #[test]
    fn the_reel_names_the_entry_this_crate_hashes() {
        let reel = BOOT_PROFILE
            .reel
            .expect("Pulse has an evidenced reel state");
        assert_eq!(reel.state, states::INTRO_MOVIE);
        assert_eq!(reel.movie, Some(crate::names::DEVPUB_REEL));
        assert_eq!(
            crate::names::DEVPUB_REEL,
            r"Data\Movies\IntroMovieP1_EU.PMF",
            "the name was recovered from the localised movie widgets' suffix rule"
        );
    }

    #[test]
    fn pulse_ships_a_menu_backdrop_and_declares_all_its_globals() {
        assert_eq!(
            BOOT_PROFILE.menu_backdrop,
            Some(crate::names::BACKDROP_MOVIE)
        );
        assert!(BOOT_PROFILE.fallback_globals.is_empty());
        assert!(BOOT_PROFILE.picker_backdrop_parent.is_none());
    }
}
