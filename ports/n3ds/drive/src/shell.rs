//! The disc's front end as a port loads it, through `oag_ui_screens::shell`: the fonts,
//! sprites, frame, strings, menu definition and end-of-race screens
//! (`crates/ui-screens/tests/shell_menu_ground_truth.rs`). How they are drawn is the port's.

use crate::pure_results;
use crate::results::Screens;
use oag_hud::sprite::Sheet;
use oag_ui::font::Atlas;
use oag_ui::frontend::{Draw, Placed};
use oag_ui::language::{Language, StringTable};
use oag_ui::menu::{Definition, Frame, Menu, Skin, draw_list, read_frame};
use oag_ui::quads::HudStretch;

use oag_ui_screens::campaign::footer::NavigationLegend;
use oag_ui_screens::picker::FaceScales;
use oag_ui_screens::shell::endrace::read_pulse;
use oag_ui_screens::shell::pause::{self as shell_pause, PauseScreens, RaceScreens};
use oag_ui_screens::shell::{fonts, headings, screens, sprites};

/// The faces, by the slot each draws from: the rows', the screen title's and the third.
pub const ROWS: usize = 0;
pub const BODY: usize = 1;
pub const TITLE: usize = 2;

/// `rules` for a screen that draws the layout at `scale` pixels a unit: below one, the snapped
/// pen keeps its positions and the glyphs keep their fractional size
/// (`docs/ui/save-notice.md`, "Boot notice").
#[must_use]
pub fn rules_at(rules: HudStretch, scale: f32) -> HudStretch {
    HudStretch {
        unsnapped_quads: scale < 1.0,
        ..rules
    }
}

pub struct Shell {
    /// Every language of the source, for [`reword`].
    pub plugins: Vec<Language>,
    /// The open source, for what a port reads once the menu has loaded.
    pub archives: oag_assets::Archives,
    /// Whose disc the front end came from.
    pub title: &'static oag_title::Title,
    /// MENU BACK exchanges the disc's circle and triangle glyphs ([`crate::buttons`]).
    pub glyph_swap: bool,
    pub sheet: Sheet,
    /// Where each picture sits on the sheet, for the widgets that name one.
    pub placed: Vec<(String, Placed)>,
    /// The faces by slot ([`ROWS`], [`BODY`], [`TITLE`]).
    pub atlases: [Option<Atlas>; 3],
    pub body_role: Option<&'static str>,
    pub title_role: &'static str,
    pub frame: Frame,
    pub skin: Skin,
    pub pens: oag_ui::font::Pens,
    /// How the menu's pages and the boot notice draw their text, the desktop's own rule.
    /// The results pages take none.
    pub rules: HudStretch,
    pub definition: Definition,
    pub strings: StringTable,
    /// The LANGUAGE row's values: each language of the source the menu's face can spell.
    pub languages: Vec<oag_ui::menu::Choice>,
    /// The one `strings` and the faces are in, by the plugin's English name.
    pub language: String,
    /// The results table and the end menu, where the disc's read.
    pub end_race: Option<Screens>,
    /// Where a title whose race ends in Pure's chain reads it from, after the race.
    pub pure_pages: Option<pure_results::Source>,
    /// The title's stand-ins for buttons in its strings, for a port whose buttons differ.
    pub prompts: &'static oag_title::prompts::Prompts,
    /// The footer's `Confirm` and `Back`, off the front-end root.
    pub legend: Option<NavigationLegend>,
    /// What a screen read off the disc after the menu lays itself out with.
    pub layout: Layout,
    /// The title's own rows for typing a name and a tag, where the disc gives them.
    pub names: Option<oag_ui_screens::tag_entry::Rows>,
    /// The disc's authored pause screens; empty for a title whose pause is the front end's list.
    pub pause_screens: PauseScreens,
    /// The boot notice about saving, for a title whose boot shows one.
    pub warning: Option<oag_ui::storage_warning::Page>,
}

/// The face scales, the design grid and the front-end root's globals of a loaded front end.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub faces: FaceScales,
    pub grid: [f32; 2],
    pub globals: Vec<(String, String)>,
    /// The pause screens' own face scales.
    pub pause_faces: FaceScales,
}

fn root_screens(
    archives: &mut oag_assets::Archives,
    front_end: &'static oag_title::FrontEnd,
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> Result<oag_ui::screen::Screens, String> {
    screens::load_screens(
        archives,
        front_end.root,
        title.plugin_definition,
        front_end.boot,
        screens::Own {
            fallback_images: front_end.boot.fallback_images,
            ..Default::default()
        },
        "EU",
        report,
    )
    .map_err(|e| format!("the front end's screens: {e}"))
}

fn root_sheet(
    archives: &mut oag_assets::Archives,
    shell: &oag_ui::screen::Screens,
    front_end: &'static oag_title::FrontEnd,
    report: &mut Vec<String>,
) -> Sheet {
    sprites::load(archives, &[shell], &[], front_end, report, |_, _| {
        Vec::new()
    })
}

/// The menu's sheet alone, read again for a screen that adds to it after [`load`]'s own pixels
/// went to the GPU.
///
/// # Errors
///
/// The disc's front end does not read.
pub fn menu_sheet(
    source: &str,
    title: &'static oag_title::Title,
    report: &mut Vec<String>,
) -> Result<Sheet, String> {
    let front_end = title.front_end.ok_or("the title has no front end")?;
    let mut archives =
        oag_assets::Archives::open(source, title).map_err(|e| format!("the disc: {e}"))?;
    let screens = root_screens(&mut archives, front_end, title, report)?;
    Ok(root_sheet(&mut archives, &screens, front_end, report))
}

/// The parts of a front end that its language words.
pub struct Words {
    /// The plugin's English name.
    pub language: String,
    pub strings: StringTable,
    pub definition: Definition,
    pub legend: Option<NavigationLegend>,
    pub end_race: Option<Screens>,
    /// The disc's pause screens, their words resolved in this language.
    pub pause_screens: PauseScreens,
}

fn is_pure(front_end: &oag_title::FrontEnd) -> bool {
    front_end
        .endrace_style
        .is_some_and(|style| style.dialect == oag_title::EndRaceDialect::Pure)
}

/// What [`load`] and [`reword`] say in `preferred`, or the source's default.
fn words(
    archives: &mut oag_assets::Archives,
    support: &str,
    title: &'static oag_title::Title,
    languages: &[Language],
    preferred: Option<&str>,
    layout: &Layout,
    report: &mut Vec<String>,
) -> Result<Words, String> {
    let front_end = title.front_end.ok_or("the title has no front end")?;
    let language = oag_ui::language::load::chosen_language(languages, preferred)
        .map_or_else(String::new, |chosen| chosen.name.clone());
    let strings = oag_ui::language::load::load_strings(archives, languages, preferred, report);
    let globals = layout.globals.iter().cloned().collect();
    let root = archives
        .read_name(front_end.root)
        .ok()
        .and_then(|bytes| oag_ui::xml::expand(&bytes).ok());
    let legend = screens::read_nav_legend(root.as_deref(), &globals, &strings);
    let definition = crate::menu::tree(support, &strings, title)?;
    let globals: Vec<(&str, &str)> = layout
        .globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let end_race = if is_pure(front_end) {
        None
    } else {
        match read_pulse(archives, &strings, layout.faces, layout.grid, &globals) {
            Ok(screens) => Some(Screens {
                cups: crate::cup::Cups::read(archives, &screens.rewards),
                results: screens.results,
                menu: screens.menu,
                rewards: screens.rewards,
            }),
            Err(error) => {
                report.push(format!("no end-of-race screens: {error:#}"));
                None
            }
        }
    };
    let mut pause_screens = shell_pause::read_pause_screens(
        archives,
        shell_pause::PauseSources {
            title,
            globals: &layout.globals.iter().cloned().collect(),
            served: &strings,
            entries: None,
            entries_archive: "",
            faces: layout.pause_faces,
            space: oag_display::space::Space::of(archives.layout.platform),
        },
        report,
    );
    // The rows' words are the served table's; a second copy of it is not kept.
    pause_screens.strings = StringTable::default();
    Ok(Words {
        pause_screens,
        language,
        strings,
        definition,
        legend,
        end_race,
    })
}

/// What of a loaded front end [`reword`] starts from.
pub struct Worded<'a> {
    pub plugins: &'a [Language],
    /// The one it is in, by the plugin's English name.
    pub language: &'a str,
    pub layout: &'a Layout,
}

/// The words of `preferred` for a front end already loaded, or `None` where that language draws
/// in other faces than the one loaded, and the whole front end has to be [`load`]ed again.
/// Everything else (sheet, faces, frame, screens) is the same in every language.
///
/// # Errors
///
/// The menu tree does not build in that language.
pub fn reword(
    archives: &mut oag_assets::Archives,
    support: &str,
    title: &'static oag_title::Title,
    from: &Worded<'_>,
    preferred: Option<&str>,
    report: &mut Vec<String>,
) -> Result<Option<Words>, String> {
    let front_end = title.front_end.ok_or("the title has no front end")?;
    let skin = front_end.menu.ok_or("the title has no menu skin")?;
    let choose = |name| oag_ui::language::load::chosen_language(from.plugins, name);
    let (now, next) = (choose(Some(from.language)), choose(preferred));
    if !fonts::same_faces(from.plugins, now, next, skin) {
        return Ok(None);
    }
    words(
        archives,
        support,
        title,
        from.plugins,
        preferred,
        from.layout,
        report,
    )
    .map(Some)
}

/// The front end of the source at `source`, with the menu rows `support` names, the loader's
/// lines added to `report`. `preferred` is the LANGUAGE row's pick; without one, or with a
/// language the source does not hold, the source's default is taken.
#[inline(never)]
pub fn load(
    source: &str,
    support: &str,
    title: &'static oag_title::Title,
    preferred: Option<&str>,
    report: &mut Vec<String>,
) -> Result<Shell, String> {
    let front_end = title.front_end.ok_or("the title has no front end")?;
    let menu_skin = front_end.menu.ok_or("the title has no menu skin")?;
    let mut archives =
        oag_assets::Archives::open(source, title).map_err(|e| format!("the disc: {e}"))?;
    let serial = crate::disc_offer::serial(&archives, source);
    let languages = oag_ui::language::load::with_overlays(
        oag_ui::language::load::load_languages(
            &mut archives,
            front_end.offered_languages(serial.as_deref()),
            front_end.disc_strings,
            report,
        ),
        front_end.language_overlays(serial.as_deref()),
    );
    let chosen = oag_ui::language::load::chosen_language(&languages, preferred);
    let font = fonts::load_font(&mut archives, &languages, chosen, title.prompts, report)
        .with_prompts(title.prompts);
    let shell = root_screens(&mut archives, front_end, title, report)?;
    let offered = oag_ui::language::load::pickable(&languages, &font, report)
        .iter()
        .map(|language| oag_ui::menu::Choice::labelled(&language.name, &language.native_name))
        .collect();
    let (menu_font, title_font, buttons_font) = fonts::load_role_fonts(
        &mut archives,
        &languages,
        chosen,
        menu_skin,
        1.0,
        title.prompts,
        report,
    );
    let sheet = root_sheet(&mut archives, &shell, front_end, report);
    let space = oag_display::space::Space::of(archives.layout.platform);
    let mut frame = read_frame(
        &shell,
        sheet.entries(),
        space,
        front_end.menu_frame,
        menu_skin.strip.and_then(|strip| strip.selected_fill),
        None,
    );
    frame.settings = screens::read_settings_layout(
        &mut archives,
        menu_skin,
        &shell.globals,
        sheet.entries(),
        report,
    );
    frame.heading_scales = headings::read(&mut archives, front_end, &shell.globals, report);
    let rows = oag_ui_screens::tag_entry::Rows::sources(title).and_then(|(root, screens)| {
        let root = archives
            .read_name(root)
            .map_err(|_| "no front-end root on this disc")?;
        let screens = archives
            .read_hash(screens)
            .map_err(|_| "no TagInput screens entry on this disc")?;
        oag_ui_screens::tag_entry::Rows::parse(title, &root, &screens)
    });
    let names = match rows {
        Ok(rows) => Some(rows),
        Err(reason) => {
            report.push(format!("name and tag are typed on the grid: {reason}"));
            None
        }
    };
    let globals: Vec<(&str, &str)> = shell
        .globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let line_height = menu_font.as_ref().unwrap_or(&font).line_height;
    let skin = Skin::new(menu_skin, space, line_height);
    let scales = FaceScales {
        default: FaceScales::default_ratio(
            font.line_height,
            menu_font.as_ref().map(|menu| menu.line_height),
            menu_skin.default_face_is_row_face,
        ),
        small_role: skin.small_font(),
        ..FaceScales::default()
    };
    let grid = [space.size.0, space.size.1];
    let layout = Layout {
        faces: scales,
        grid,
        pause_faces: shell_pause::faces(
            font.line_height,
            menu_font.as_ref().map(|menu| menu.line_height),
        ),
        globals: globals
            .iter()
            .map(|(key, value)| ((*key).into(), (*value).into()))
            .collect(),
    };
    let pure_pages = if is_pure(front_end) {
        front_end.endrace_entry.map(|entry| pure_results::Source {
            entry,
            faces: FaceScales {
                default: scales.default,
                ..FaceScales::default()
            },
            grid,
            globals: layout.globals.clone(),
        })
    } else {
        None
    };
    let Words {
        language,
        strings,
        definition,
        legend,
        end_race,
        pause_screens,
    } = words(
        &mut archives,
        support,
        title,
        &languages,
        preferred,
        &layout,
        report,
    )?;
    let (body, body_role) = fonts::face_atlas_slot(menu_skin, &font, title_font.clone());
    let (third, title_role) = fonts::third_atlas_slot(menu_skin, title_font, buttons_font);
    let atlases = [Some(menu_font.unwrap_or(font)), body, third];
    let placed = sheet.entries().to_vec();
    let warning = oag_ui::storage_warning::Page::read(&shell, front_end.boot, space.size);
    Ok(Shell {
        archives,
        title,
        glyph_swap: false,
        sheet,
        placed,
        atlases,
        body_role,
        title_role,
        frame,
        skin,
        pens: fonts::pens_of(menu_skin),
        rules: fonts::text_rules(menu_skin),
        definition,
        strings,
        languages: offered,
        language,
        end_race,
        plugins: languages,
        pure_pages,
        prompts: title.prompts,
        legend,
        layout,
        names,
        pause_screens,
        warning,
    })
}

/// `menu` as the desktop lists it over `frame`, its rows fitted to the frame and the footer's
/// prompts added. `rows` is the rows' face.
pub fn list(
    menu: &mut Menu,
    skin: &Skin,
    frame: &Frame,
    legend: Option<&NavigationLegend>,
    rows: &Atlas,
    pens: oag_ui::font::Pens,
    race_behind: bool,
) -> Vec<Draw> {
    menu.set_visible_rows(oag_ui::menu::visible_rows(
        skin,
        frame,
        menu.reserves_unavailable_note(),
    ));
    let measure = |text: &str| oag_ui::font::run_width(rows, text, 1.0, pens);
    let mut list = draw_list(
        menu,
        skin,
        &|_| Vec::new(),
        &measure,
        None,
        frame,
        race_behind,
    )
    .flatten();
    if let Some(legend) = legend {
        let scales = FaceScales {
            small_role: skin.small_font(),
            ..FaceScales::default()
        };
        list.extend(legend.draw_gated(&scales, menu.depth() > 1));
    }
    list
}

/// The disc's pause page for a race in `mode`, holding the rows `support` says the port
/// serves.
///
/// # Errors
///
/// [`crate::menu::pause_tree`]'s.
pub fn pause_menu(
    support: &str,
    strings: &StringTable,
    title: &'static oag_title::Title,
    mode: &str,
) -> Result<Menu, String> {
    crate::menu::pause_tree(support, strings, title, mode).map(|tree| paused(tree, title, strings))
}

fn paused(tree: Definition, title: &oag_title::Title, strings: &StringTable) -> Menu {
    let mut menu = Menu::new(tree);
    crate::menu::supply_screen(&mut menu, title, strings);
    menu.set_pause_screen(true);
    menu.settle();
    menu
}

/// The pause page's tree, built once for a race and copied for each pause: building it reads
/// the whole menu file, which takes many times the memory of the tree it leaves.
#[derive(Default)]
pub struct PauseTrees {
    /// The mode and language `.2` was built in.
    held: Option<(String, String, Definition)>,
}

impl PauseTrees {
    /// Builds the tree unless the one held is of `mode` in `language`, the one `strings` are
    /// in. Called as a race loads, so that no pause has to build it.
    ///
    /// # Errors
    ///
    /// [`crate::menu::pause_tree`]'s.
    pub fn ready(
        &mut self,
        support: &str,
        strings: &StringTable,
        title: &'static oag_title::Title,
        mode: &str,
        language: &str,
    ) -> Result<&Definition, String> {
        let held = self
            .held
            .take()
            .filter(|(of, worded, _)| of == mode && worded == language);
        let held = match held {
            Some(held) => held,
            None => {
                let tree = crate::menu::pause_tree(support, strings, title, mode)?;
                // The copy takes a third of the memory: the build's vectors have room to spare.
                (mode.to_owned(), language.to_owned(), tree.clone())
            }
        };
        Ok(&self.held.insert(held).2)
    }

    /// [`pause_menu`] from the tree held.
    ///
    /// # Errors
    ///
    /// [`Self::ready`]'s.
    pub fn menu(
        &mut self,
        support: &str,
        strings: &StringTable,
        title: &'static oag_title::Title,
        mode: &str,
        language: &str,
    ) -> Result<Menu, String> {
        self.ready(support, strings, title, mode, language)
            .map(|tree| paused(tree.clone(), title, strings))
    }
}

/// What [`pause_list`] draws a pause page with.
#[derive(Clone, Copy)]
pub struct PauseArt<'a> {
    pub title: &'static oag_title::Title,
    pub skin: &'a Skin,
    pub frame: &'a Frame,
    pub legend: Option<&'a NavigationLegend>,
    pub rows: &'a Atlas,
    pub pens: oag_ui::font::Pens,
    /// Where each picture sits on the menu's sheet.
    pub placed: &'a [(String, Placed)],
    /// The disc's screens of the race held, where the title authors them.
    pub screens: Option<&'a RaceScreens>,
    /// The pixels of the screen the page is fitted into: the tint covers all of them.
    pub target: (u32, u32),
}

/// `menu`, a pause page, over the race behind it: the disc's own screen where the title authors
/// one, and otherwise the scrim and the front end's list, with no footer strips. Drawn once a
/// step, it moves the cursor's light on: the disc's screen shows the row picked by nothing else.
pub fn pause_list(menu: &mut Menu, art: PauseArt<'_>) -> Vec<Draw> {
    let PauseArt {
        title,
        skin,
        frame,
        legend,
        rows,
        pens,
        placed,
        screens,
        target,
    } = art;
    menu.tick_focus(skin.blocks().map_or(1.0, |blocks| blocks.ease));
    let table = title.pause_menu;
    let authored = table.and_then(|table| {
        let screen = screens?.on_page(&menu.page().id)?;
        Some((table, screen))
    });
    let tint = table.and_then(|table| {
        oag_ui_screens::pause::page_tint(table, authored.is_some())
            .or_else(|| Some(oag_ui::screen::argb_to_rgba(table.scrim_argb)))
    });
    let mut over: Vec<Draw> = tint
        .map(|color| Draw::Fill {
            rect: skin.space().covering(target),
            color,
        })
        .into_iter()
        .collect();
    if let Some((table, screen)) = authored {
        let sprites = |src: &str| {
            placed
                .iter()
                .find(|(path, _)| path == src)
                .map(|(_, placed)| *placed)
        };
        let drawn = oag_ui_screens::pause::draw_list(screen, table, menu, skin, frame, &sprites);
        over.extend(drawn.flatten());
    } else {
        let frame = frame.over_parked_race(skin.space(), screens.is_some());
        over.extend(list(menu, skin, &frame, legend, rows, pens, true));
    }
    over
}

/// The line over the grid while this project's driver learns the circuit, dimmed behind it.
#[must_use]
pub fn learning_list(skin: &Skin, strings: &StringTable) -> Option<Vec<Draw>> {
    let (wide, high) = skin.space().size;
    let said = strings.get(oag_ui_screens::shell::LEARNING_THE_TRACK)?;
    Some(vec![
        Draw::Fill {
            rect: [0.0, 0.0, wide, high],
            color: [0.0, 0.0, 0.0, 0.6],
        },
        Draw::Text {
            x: wide / 2.0,
            y: high / 2.0,
            scale: 1.0,
            color: [1.0; 4],
            border: None,
            wrap_width: None,
            align: oag_ui::frontend::Align::Centre,
            text: said.to_owned(),
        },
    ])
}
