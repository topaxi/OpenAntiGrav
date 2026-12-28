//! Reads the EndRace screens off an already-open source: their
//! disc-authored layout and the sprite sheet to draw them from.
//!
//! One function, called from two places that cannot share a module tree -
//! `crate::app::session::endrace` (the live session) and
//! `crate::capture::menu_page` (`--menu-page endrace-results`/
//! `endrace-rewards`/`endrace-menu`) - the same reason [`crate::campaign`]
//! exists for the Race Campaign's own two screens, and this mirrors it
//! outright down to the title dispatch: [`load`] picks Pulse's own reader or
//! [`load_hd`] by `title.name`, the identical shape
//! `crate::campaign::load`/`load_hd` already use.

use anyhow::{Context, Result};
use oag_ui::language::StringTable;
use oag_ui_screens::endrace::Layout;
use oag_ui_screens::picker::FaceScales;
use oag_ui_screens::shell::endrace::{PulseScreens, read_pulse};

use oag_hud::sprite::Sheet;

pub mod event;
pub mod own;
pub mod touch;

/// `Data\Plugins\PI001\GUI\EndRace_Definition.xml` - the file all three of
/// The grid the PSP's copy of the file is authored in, which a borrowed screen is built in.
const PSP_GRID: [f32; 2] = [480.0, 272.0];

/// Textures neither screen shares with `Skin.xml`'s own front-end sheet -
/// `EndRace Rewards`' medal/loyalty icons and its hex-grid backdrop. See
/// [`load`]'s own extension step.
const EXTRA_TEXTURES: [&str; 2] = [
    r"Data\FE\Images\reward_icons.mip",
    r"Data\FE\Images\hex_bg.mip",
];

/// The two reward icons the PS2 file names in place of the PSP's one sheet
/// (`MedalImg`, `LoyaltyImg`). Read quietly: a PSP pressing has neither, and says nothing.
const PS2_REWARD_ICONS: [&str; 2] = [
    r"Data\FE\Images\reward_icon_blank.mip",
    r"Data\FE\Images\reward_icon_ship.mip",
];

/// Everything a caller needs to draw and drive the EndRace screens this
/// build reads for the open title - Pulse's three, or Wipeout HD/Fury's
/// three on a copy that authors `EndRace Rewards` (two on `DATA06`'s, which
/// does not - see [`load_hd`]'s own doc).
#[derive(Debug)]
pub struct EndRaceScreens {
    pub results: Layout,
    /// The results screen with the profile's total block in place of the race's XP block,
    /// which [`event::apply`] reads for a 2048 event; `None` for any other race.
    pub event_total: Option<Layout>,
    /// `None` when the served copy of the screen file authors no `EndRace
    /// Rewards` - Wipeout HD/Fury's `DATA06` copy, which this build does not
    /// serve today. **`Some` does not mean the live flow opens it**: on HD
    /// the original never enters this screen at all
    /// (`docs/formats/hd-endrace-screens.md`), so `Session::build_endrace`
    /// builds no rewards model on HD and the layout is drawn only by
    /// `--menu-page endrace-rewards`.
    pub rewards: Option<Layout>,
    /// `EndRace Podium`, read off the first archive whose copy of the screen
    /// file authors it (`DATA05`/`DATA06`; the copy this build serves for the
    /// other three screens, `DATA02`'s, has none). `None` on every other
    /// title and when no copy has it. **Never entered by the live flow**:
    /// the original's entry is untraced
    /// (`docs/ghidra/functions/ps3-hdfury-eu/endrace-podium.md`), so this is
    /// drawn only by `--menu-page endrace-podium`.
    pub podium: Option<Layout>,
    pub menu: Layout,
    /// `EndRace Results Split`, the two-person table: the disc's own where the pressing
    /// authors it (Pulse's PS2), else `None`. See
    /// [`oag_ui_screens::endrace::split_results_draw_list`].
    pub results_split: Option<Layout>,
    /// `EndRace Rewards Split`, a panel per person, read the same way.
    pub rewards_split: Option<Layout>,
    /// `Race End Photo`, the state a Pulse race sits in between the flag and
    /// `EndRace Results` - read off `InGame_Definition.xml`, not
    /// [`oag_ui_screens::shell::endrace::SCREEN_ENTRY`], so it is its own `Option`: a pressing whose copy
    /// will not read still gets its three panels, straight away, and says so
    /// once in the log. `None` on Wipeout HD/Fury, whose equivalent was not
    /// read.
    pub photo: Option<Layout>,
    /// `base` extended with this title's own extra textures - the same
    /// "front end's own sheet plus this screen's own art" shape
    /// [`crate::campaign::load`] already extends it with.
    pub sprites: Sheet,
    /// `EndRace Rewards`' `TrophyPanel` models, decoded - see [`Trophy`].
    /// Empty on Wipeout HD/Fury, whose `MedalBlock` is an `<ImageModel>`
    /// this build does not read, and on a Pulse source whose trophy `.vex`
    /// will not decode (logged, never substituted).
    pub trophies: Vec<Trophy>,
}

/// One of `EndRace Rewards`' three `TrophyPanel` models: which medal it is,
/// where the disc places it, and its decoded mesh.
///
/// **Which medal a model is comes off its widget name**, the switch
/// `EndRaceRewards_OnEnter` (`0x088dbbd4`) makes on the medal ordinal:
/// `0` shows `g_trophy`, `1` `s_trophy`, `2` `b_trophy`
/// (`docs/ghidra/functions/psp-pulse-usa/endrace-screens.md`, confidence 80).
pub struct Trophy {
    pub medal: oag_tables::race_campaign::Medal,
    pub placement: oag_ui::screen::Mode3dModel,
    pub mesh: oag_mesh::mesh::Model,
}

impl std::fmt::Debug for Trophy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Trophy")
            .field("medal", &self.medal)
            .field("src", &self.placement.model.src)
            .finish_non_exhaustive()
    }
}

/// The medal a `TrophyPanel` model's widget name stands for - see
/// [`Trophy`].
fn trophy_medal(name: &str) -> Option<oag_tables::race_campaign::Medal> {
    use oag_tables::race_campaign::Medal;
    match name {
        "g_trophy" | "gold_trophy" => Some(Medal::Gold),
        "s_trophy" | "silver_trophy" => Some(Medal::Silver),
        "b_trophy" | "bronze_trophy" => Some(Medal::Bronze),
        _ => None,
    }
}

/// Decodes every `TrophyPanel` model `rewards` places, through the same
/// [`crate::preview::model`] a picker's ship preview loads with. A model
/// that will not read or decode is logged and left out: the medal it stands
/// for then draws no trophy, rather than another one in its place.
pub(crate) fn load_trophies(archives: &mut oag_assets::Archives, rewards: &Layout) -> Vec<Trophy> {
    let mut out = Vec::new();
    for placement in &rewards.screen.models {
        let Some(medal) = placement.name.as_deref().and_then(trophy_medal) else {
            continue;
        };
        match crate::preview::model(archives, &placement.model.src) {
            Ok(mesh) => out.push(Trophy {
                medal,
                placement: placement.clone(),
                mesh,
            }),
            Err(error) => log::warn!(
                "{}: {error:#} - the {medal:?} trophy draws nothing",
                placement.model.src
            ),
        }
    }
    out
}

/// [`load_trophies`] for Pure's `Race End Results`. The strips draw in by scrolling their
/// picture past its end, which the original holds there: a repeating sampler would leave the
/// finished cup half drawn (`docs/formats/pure-campaign.md`, "The cup on the results page").
pub fn load_pure_trophies(archives: &mut oag_assets::Archives, results: &Layout) -> Vec<Trophy> {
    let mut trophies = load_trophies(archives, results);
    for trophy in &mut trophies {
        trophy.mesh.clamp_textures = true;
    }
    trophies
}

/// The preview of one of Pure's cups: its own pass and the environment map added over it, which
/// is its flash when it faces the player (`docs/formats/pure-campaign.md`, "The cup's camera and
/// size").
///
/// # Errors
///
/// Propagates the pipeline-build errors of either pass.
pub fn pure_cup_preview(
    target: &crate::team_hull::Target<'_>,
    anisotropy: oag_mesh_render::mesh_render::Anisotropy,
    mesh: oag_mesh::mesh::Model,
) -> Result<crate::preview::Preview> {
    let &crate::team_hull::Target {
        device,
        queue,
        format,
    } = target;
    crate::preview::Preview::new(device, queue, format, anisotropy, mesh)?
        .with_hull_shine(device, queue, format, anisotropy, None)
}

/// The dialect `title`'s race-ending file is written in, off its own
/// [`oag_title::FrontEnd::endrace_style`] - what [`load`] and its callers
/// dispatch on instead of asking which title this is.
#[must_use]
pub fn dialect(title: &oag_title::Title) -> Option<oag_title::EndRaceDialect> {
    title
        .front_end
        .and_then(|front_end| front_end.endrace_style)
        .map(|style| style.dialect)
}

/// Reads this open title's own EndRace screens, title-dispatched: Pulse's
/// [`oag_ui_screens::shell::endrace::SCREEN_ENTRY`], or Wipeout HD/Fury's own [`load_hd`] - picked by
/// `title.name` against [`oag_hd::TITLE`]'s own `name`, the identical check
/// `crate::campaign::load` already makes for the Race Campaign's own two
/// screens, for the identical reason that function's own doc gives (a title
/// package declares its `Title` as a `const`, so `std::ptr::eq` against a
/// promoted temporary is not reliable, but the `name` string is).
///
/// # Errors
///
/// Propagates a missing or unreadable screen entry, or a screen definition
/// missing a screen this title's own reader requires.
pub fn load(
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    base: &Sheet,
    // See `crate::campaign::load`'s own doc on this parameter - the
    // identical fallback-globals need, for the identical reason
    // (`Outline_x_y`'s `FEGlobals->CM_HEX_Outline`-shaped indirection has a
    // counterpart on this file too).
    fallback_globals: &[(&str, &str)],
    title: &'static oag_title::Title,
) -> Result<EndRaceScreens> {
    match dialect(title) {
        Some(oag_title::EndRaceDialect::Field) => {
            let omitted = title
                .front_end
                .and_then(|front_end| front_end.endrace_style)
                .map_or(&[][..], |style| style.omitted_groups);
            return load_hd(
                archives,
                strings,
                faces,
                grid,
                base,
                fallback_globals,
                omitted,
            );
        }
        Some(oag_title::EndRaceDialect::Touch) => {
            anyhow::bail!("this title's EndRace screens are the touch dialect: use touch::load")
        }
        Some(oag_title::EndRaceDialect::Pure) => {
            anyhow::bail!(
                "this title's EndRace screens are Pure's chain: use oag_ui_screens::shell::endrace::pure::load"
            )
        }
        // `None` keeps the Pulse reader it always had: a title whose file is
        // unread fails on the missing entry below, which is the answer.
        Some(oag_title::EndRaceDialect::Pulse) | None => {}
    }

    let PulseScreens {
        screens,
        results,
        rewards,
        menu,
    } = read_pulse(archives, strings, faces, grid, fallback_globals)?;
    // The PS2 pressing authors the two-person screens; the PSP borrows its design, built
    // from the PSP's own `EndRace Results`/`Rewards` (`oag_ui_screens::endrace::borrow`).
    let authored = |name| Layout::read(&screens, name, strings, faces, grid);
    let borrows = title
        .front_end
        .is_some_and(|front_end| front_end.borrows_ps2_split_screens);
    let borrowed = |layout: Option<Layout>| {
        (
            layout.filter(|_| borrows),
            if borrows {
                "borrowed from the PS2 pressing (this pressing authors none, placement not measured on it)"
            } else {
                "not authored"
            },
        )
    };
    let (results_split, results_how) = match authored(oag_ui_screens::endrace::RESULTS_SPLIT) {
        Some(layout) => (Some(layout), "read from the disc"),
        None => borrowed(oag_ui_screens::endrace::borrow::results_split(
            &results, PSP_GRID,
        )),
    };
    let (rewards_split, rewards_how) = match authored(oag_ui_screens::endrace::REWARDS_SPLIT) {
        Some(layout) => (Some(layout), "read from the disc"),
        None => borrowed(oag_ui_screens::endrace::borrow::rewards_split(
            &rewards, PSP_GRID,
        )),
    };
    oag_raceplay::loader_log::lines([format!(
        "endrace split screens: Results Split {results_how}; Rewards Split {rewards_how}"
    )]);

    // Through `read_image`: the PS2 pressing keeps these as `.pct` under the same stems.
    let mut blobs = Vec::new();
    for src in EXTRA_TEXTURES {
        match oag_pulse::read_image(archives, src) {
            Ok(blob) => blobs.push((src.to_string(), blob)),
            Err(error) => log::warn!("{src}: {error:#} - the EndRace screens draw without it"),
        }
    }
    for src in PS2_REWARD_ICONS {
        match oag_pulse::read_image(archives, src) {
            Ok(blob) => blobs.push((src.to_string(), blob)),
            Err(error) => log::debug!("{src}: {error:#} - not on this pressing"),
        }
    }
    let mut report = Vec::new();
    let sprites = base.extended(&blobs, &mut report);
    oag_raceplay::loader_log::lines(report.iter().map(|line| format!("endrace sprites {line}")));

    let trophies = load_trophies(archives, &rewards);
    let photo = load_photo(archives, strings, faces, grid, fallback_globals);
    Ok(EndRaceScreens {
        results,
        event_total: None,
        rewards: Some(rewards),
        podium: None,
        menu,
        results_split,
        rewards_split,
        photo,
        sprites,
        trophies,
    })
}

/// Pulse's `Race End Photo`, off `InGame_Definition.xml`. A file that will not
/// read, or a screen that is not in it, is logged and answered with `None`:
/// the legend is then not drawn and the race goes straight to its panels, as
/// it did before this screen was read.
fn load_photo(
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) -> Option<Layout> {
    let entry = oag_pulse::names::INGAME_DEFINITION;
    let mut read = || -> Result<Layout> {
        let blob = archives
            .read_name(entry)
            .with_context(|| format!("reading {entry}"))?;
        let xml = oag_tables::fexml::text(&blob).context("expanding InGame_Definition.xml")?;
        let screens =
            oag_ui::screen::Screens::from_xml_with_fallback_globals(&xml, fallback_globals);
        Layout::read(
            &screens,
            oag_ui_screens::endrace::photo::SCREEN,
            strings,
            faces,
            grid,
        )
        .context("Race End Photo is not on this screen")
    };
    match read() {
        Ok(layout) => Some(layout),
        Err(error) => {
            log::warn!("{error:#} - the race goes straight to its results, with no legend");
            None
        }
    }
}

/// [`load`]'s Wipeout HD/Fury branch - `oag_hd::endrace::SCREEN_ENTRY`, its
/// own 1920x1080 authored grid, and no `oag_tables::fexml` expansion of the
/// screen XML - it is plain UTF-8 on this title, the same divergence
/// `crate::campaign::load_hd`'s own doc gives for `CellMode_Definition.xml`.
///
/// `EndRace Results`/`EndRace Menu` are required; `EndRace Rewards` is read
/// when the served copy authors it (`DATA02`-`05` do, `DATA06` does not) and
/// left `None` otherwise, never failing the other two. See
/// `docs/formats/hd-endrace-screens.md` and [`oag_ui_screens::endrace::hd`]'s module
/// doc for what does and does not draw and why. `EndRace Podium` (`DATA05`/
/// `DATA06` only) is read by [`load_hd_podium`], off whichever copy has it.
fn load_hd(
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    base: &Sheet,
    fallback_globals: &[(&str, &str)],
    omitted_groups: &[&str],
) -> Result<EndRaceScreens> {
    let authored_grid = oag_hd::endrace::AUTHORED_GRID;
    let xml = hd_screen_xml(archives)?;
    let (screens, mut results) =
        hd_results(&xml, strings, faces, grid, fallback_globals, omitted_groups)?;
    add_detonator_logo(
        &mut results,
        archives,
        strings,
        faces,
        grid,
        fallback_globals,
    );
    let rewards = Layout::read_authored(
        &screens,
        "EndRace Rewards",
        strings,
        faces,
        grid,
        authored_grid,
    );
    let menu = Layout::read_authored(
        &screens,
        "EndRace Menu",
        strings,
        faces,
        grid,
        authored_grid,
    )
    .context("EndRace Menu is not on this screen")?;
    let podium = load_hd_podium(archives, strings, faces, grid, fallback_globals);

    let mut blobs = Vec::new();
    for src in oag_hd::endrace::EXTRA_TEXTURES {
        // Omega spells these `.gtf` and ships `.gnf`.
        match crate::campaign::read_omega_texture(archives, src) {
            Ok(blob) => blobs.push((src.to_string(), blob)),
            Err(error) => log::warn!("{src}: {error} - the widget it is for draws nothing"),
        }
    }
    let mut report = Vec::new();
    let sprites = base.extended(&blobs, &mut report);
    oag_raceplay::loader_log::lines(report.iter().map(|line| format!("endrace sprites {line}")));

    Ok(EndRaceScreens {
        results,
        event_total: None,
        rewards,
        podium,
        menu,
        results_split: None,
        rewards_split: None,
        photo: None,
        sprites,
        trophies: Vec::new(),
    })
}

/// HD's screen file, as the source serves it.
fn hd_screen_xml(archives: &mut oag_assets::Archives) -> Result<String> {
    let entry = oag_hd::endrace::SCREEN_ENTRY;
    let blob = archives
        .read_name(entry)
        .with_context(|| format!("reading {entry}"))?;
    String::from_utf8(blob).context("EndRace_Definition.xml is not UTF-8")
}

/// The file's screens with the widgets named in `omitted` cut out, and its `EndRace Results`.
fn hd_results(
    xml: &str,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
    omitted: &[&str],
) -> Result<(oag_ui::screen::Screens, Layout)> {
    let cut = oag_ui::screen::without_named_elements(xml, omitted);
    let screens = oag_ui::screen::Screens::from_xml_with_fallback_globals(&cut, fallback_globals);
    let mut results = Layout::read_authored(
        &screens,
        "EndRace Results",
        strings,
        faces,
        grid,
        oag_hd::endrace::AUTHORED_GRID,
    )
    .context("EndRace Results is not on this screen")?;
    results.read_mini_texts(&cut, &screens, strings);
    Ok((screens, results))
}

/// `EndRace Podium` off the first copy of the screen file that authors it.
///
/// `holder_of` serves `DATA02`, which has no Podium, so the other three screens' copy cannot hold
/// it; this walks every copy (`Archives::read_every_name`) in mount order and takes the first that
/// does. Scoped to this one screen on purpose: the other three keep `DATA02`'s. A copy that will
/// not parse, or none that has the screen, leaves `None` and says so in the log - nothing is drawn
/// in its place.
fn load_hd_podium(
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) -> Option<Layout> {
    let layout = hd_copies(
        archives,
        strings,
        faces,
        grid,
        fallback_globals,
        "EndRace Podium",
    )
    .next();
    if layout.is_none() {
        log::warn!("no copy of EndRace_Definition.xml authors EndRace Podium - it draws nothing");
    }
    layout
}

/// `screen` as every copy of the screen file that authors it reads it, in mount order.
fn hd_copies(
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
    screen: &str,
) -> impl Iterator<Item = Layout> {
    archives
        .read_every_name(oag_hd::endrace::SCREEN_ENTRY)
        .into_iter()
        .filter_map(move |(label, blob)| {
            let xml = String::from_utf8(blob).ok()?;
            let screens =
                oag_ui::screen::Screens::from_xml_with_fallback_globals(&xml, fallback_globals);
            let layout = Layout::read_authored(
                &screens,
                screen,
                strings,
                faces,
                grid,
                oag_hd::endrace::AUTHORED_GRID,
            )?;
            log::debug!("endrace {screen}: read from {label}");
            Some(layout)
        })
}

/// The Detonator record notice's logo, `RecLogoD`: only the Fury copy of the screen file
/// (`DATA06`) authors it, and the served copy takes it alone, its own widgets and colours being
/// the ones the original draws (`docs/ghidra/functions/ps3-hdfury-eu/detonator-endrace.md`,
/// "Checked against the original").
fn add_detonator_logo(
    results: &mut Layout,
    archives: &mut oag_assets::Archives,
    strings: &StringTable,
    faces: FaceScales,
    grid: [f32; 2],
    fallback_globals: &[(&str, &str)],
) {
    let logo = |layout: &Layout| {
        layout
            .screen
            .images
            .iter()
            .find(|image| image.name.as_deref() == Some("RecLogoD"))
            .cloned()
    };
    if logo(results).is_some() {
        return;
    }
    let found = hd_copies(
        archives,
        strings,
        faces,
        grid,
        fallback_globals,
        "EndRace Results",
    )
    .find_map(|layout| logo(&layout));
    match found {
        Some(image) => results.screen.images.push(image),
        None => log::warn!("no copy of EndRace Results authors RecLogoD - it draws nothing"),
    }
}
