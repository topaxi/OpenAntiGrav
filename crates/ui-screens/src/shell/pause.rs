//! A title's pause screens off its definition file, with the words and pictures
//! they name ([`crate::pause`] draws them).

use crate::picker::FaceScales;
use oag_ui::language::StringTable;
use oag_ui::screen::Screens;
use oag_ui::state_machine::SEPARATOR;

/// What [`read_pause_screens`] reads them against: the title, the front end's globals and
/// served strings, its own `entries.xml` where it has one, the face ratios and the grid.
#[derive(Debug, Clone, Copy)]
pub struct PauseSources<'a> {
    pub title: &'static oag_title::Title,
    pub globals: &'a std::collections::HashMap<String, String>,
    pub served: &'a StringTable,
    pub entries: Option<&'a str>,
    /// The archive whose copy of `entries` has what the served one lacks.
    pub entries_archive: &'a str,
    pub faces: crate::picker::FaceScales,
    pub space: oag_display::space::Space,
}

/// The pause screens of a title that draws them from its definition file, and the words they
/// use: the served string table with what it lacks filled in from the archive that has it
/// (`FE_GHOST` is in `DATA06`'s English table and in none of the base game's).
#[derive(Debug, Clone, Default)]
pub struct PauseScreens {
    /// One per screen [`oag_title::PauseMenu::screens`] names that read.
    pub screens: Vec<crate::pause::PauseScreen>,
    /// The words for the rows and the chrome.
    pub strings: StringTable,
    /// The OPTIONS page of tiles, on a title that draws one.
    pub hub: Option<crate::options_hub::HubScreens>,
}

/// A race's own screen out of [`PauseScreens`], and the screens its rows open as pages of their
/// own (the QUIT and RESTART rows' confirm screens, the ghost list), where the title authors them.
#[derive(Debug, Clone)]
pub struct RaceScreens {
    pub screen: crate::pause::PauseScreen,
    pub opened: Vec<crate::pause::PauseScreen>,
    /// The OPTIONS page of tiles, on a title that draws one.
    pub hub: Option<crate::options_hub::HubScreens>,
}

impl PauseScreens {
    /// The screens a race whose pause mode is `mode` draws; `None` where the disc's screen for it
    /// did not read.
    #[must_use]
    pub fn for_mode(&self, table: &oag_title::PauseMenu, mode: &str) -> Option<RaceScreens> {
        let authored = table.screen_for(mode);
        let find = |name: &str| self.screens.iter().find(|screen| screen.name() == name);
        Some(RaceScreens {
            hub: self.hub.clone(),
            screen: find(authored.name)?.clone(),
            opened: authored
                .rows
                .iter()
                .filter_map(|row| row.opens)
                .filter_map(|name| find(name).cloned())
                .collect(),
        })
    }
}

impl RaceScreens {
    /// The disc's screen the menu page `id` is drawn from: the pause screen, or the confirm screen
    /// the page of one of its rows stands for.
    #[must_use]
    pub fn on_page(&self, id: &str) -> Option<&crate::pause::PauseScreen> {
        if id == oag_ui::menu::PAUSE_PAGE {
            return Some(&self.screen);
        }
        let name = id.strip_prefix(oag_ui::menu::SCREEN_PAGE_PREFIX)?;
        self.opened.iter().find(|screen| screen.name() == name)
    }

    /// Every picture the screens name, once each.
    #[must_use]
    pub fn sprite_srcs(&self) -> std::collections::BTreeSet<&str> {
        std::iter::once(&self.screen)
            .chain(&self.opened)
            .flat_map(crate::pause::PauseScreen::sprite_srcs)
            .chain(
                self.hub
                    .iter()
                    .flat_map(crate::options_hub::HubScreens::sprite_srcs),
            )
            .collect()
    }
}

/// The textures the pause screens of a title that draws them from its definition file name, for
/// the menus' sheet: every image and tile icon of each screen of [`oag_title::PauseMenu::screens`],
/// of the screen it is nested in (a touch screen's panel and heading) and of the screens nested in
/// it (a touch screen's confirm dialogs). Empty when the title names no layout or the file will
/// not read; [`read_pause_screens`] says why.
pub fn pause_textures(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    globals: &std::collections::HashMap<String, String>,
) -> Vec<String> {
    let Some((table, layout)) = title
        .pause_menu
        .and_then(|table| table.layout.map(|layout| (table, layout)))
    else {
        return Vec::new();
    };
    // Only a screen of tiles carries icons of its own; the other titles' pause screens draw
    // from the sheet their menus already have.
    if layout.touch.is_none() {
        return Vec::new();
    }
    let Ok(xml) = archives
        .read_name(layout.definition)
        .map_err(|e| e.to_string())
        .and_then(|blob| oag_ui::xml::expand(&blob).map_err(|e| format!("{e:#}")))
    else {
        return Vec::new();
    };
    let fallback: Vec<(&str, &str)> = globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let parsed = Screens::from_xml_with_fallback_globals(&xml, &fallback);
    let wanted: Vec<&str> = parsed
        .screens
        .iter()
        .filter(|screen| table.screens.iter().any(|pause| pause.name == screen.name))
        .map(|screen| screen.path.as_str())
        .collect();
    let under = |outer: &str, inner: &str| inner.starts_with(&format!("{outer}{SEPARATOR}"));
    let mut out: Vec<String> = layout
        .touch
        .and_then(|touch| touch.hub)
        .map(|hub| hub_textures(archives, hub, &fallback))
        .unwrap_or_default();
    for screen in &parsed.screens {
        let path = screen.path.as_str();
        if !wanted
            .iter()
            .any(|wanted| *wanted == path || under(wanted, path) || under(path, wanted))
        {
            continue;
        }
        let icons = screen
            .touch_buttons
            .iter()
            .filter_map(|button| button.src.as_ref());
        let strips = screen
            .touch_lists
            .iter()
            .flat_map(|list| &list.entries)
            .filter_map(|entry| entry.src.as_ref());
        for src in screen
            .images
            .iter()
            .map(|image| &image.src)
            .chain(icons)
            .chain(strips)
        {
            if !out.contains(src) {
                out.push(src.clone());
            }
        }
    }
    out
}

/// The textures the OPTIONS page of tiles draws: its tiles' icons and what its screens name.
fn hub_textures(
    archives: &mut oag_assets::Archives,
    hub: &'static oag_title::pause_menu::options_hub::OptionsHub,
    fallback: &[(&str, &str)],
) -> Vec<String> {
    let Ok(xml) = hub_text(archives, hub) else {
        return Vec::new();
    };
    let parsed = Screens::from_xml_with_fallback_globals(&xml, fallback);
    crate::options_hub::HubScreens::read(
        hub,
        &parsed,
        &StringTable::default(),
        FaceScales::default(),
        [960.0, 544.0],
    )
    .map(|screens| screens.sprite_srcs().map(str::to_string).collect())
    .unwrap_or_default()
}

/// The title's pause screens off its definition file: every screen of
/// [`oag_title::PauseMenu::screens`] with the chrome screen behind it, laid out as the disc
/// authors them. Empty for a title that names no layout, and for one whose file will not read
/// (said in `report`, and the page is then the front end's own list).
pub fn read_pause_screens(
    archives: &mut oag_assets::Archives,
    sources: PauseSources<'_>,
    report: &mut Vec<String>,
) -> PauseScreens {
    let PauseSources {
        title,
        globals,
        served,
        entries,
        entries_archive,
        faces,
        space,
    } = sources;
    let Some((table, layout)) = title
        .pause_menu
        .and_then(|table| table.layout.map(|layout| (table, layout)))
    else {
        return PauseScreens::default();
    };
    let xml = match archives
        .read_name(layout.definition)
        .map_err(|e| e.to_string())
        .and_then(|blob| oag_ui::xml::expand(&blob).map_err(|e| format!("{e:#}")))
    {
        Ok(xml) => xml,
        Err(error) => {
            report.push(format!(
                "{}: {error} - the pause page is the front end's list",
                layout.definition
            ));
            return PauseScreens::default();
        }
    };
    let hub = layout.touch.and_then(|touch| touch.hub);
    let hub_xml = hub.and_then(|hub| {
        hub_text(archives, hub)
            .map_err(|error| {
                report.push(format!(
                    "{}: {error} - OPTIONS is the menu's own list",
                    hub.definition
                ));
            })
            .ok()
    });
    let gaps: Vec<&str> = xml
        .split("idstring=\"")
        .chain(hub_xml.iter().flat_map(|xml| xml.split("idstring=\"")))
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .filter(|id| served.get(id).is_none())
        .collect();
    let mut strings = served.clone();
    if let Some(entries) = entries {
        strings.merge(strings_in_archive(
            archives,
            entries_archive,
            entries,
            &gaps,
        ));
    }
    let fallback: Vec<(&str, &str)> = globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let parsed = Screens::from_xml_with_fallback_globals(&xml, &fallback);
    let grid = [space.size.0, space.size.1];
    let screens: Vec<_> = table
        .screens
        .iter()
        .filter_map(|screen| {
            let read = match layout.touch {
                Some(touch) => crate::pause::PauseScreen::read_touch(
                    &parsed,
                    screen.name,
                    touch,
                    &strings,
                    faces,
                    grid,
                ),
                None => crate::pause::PauseScreen::read(
                    &parsed,
                    screen.name,
                    layout.chrome,
                    &strings,
                    faces,
                    grid,
                ),
            };
            if read.is_none() {
                report.push(format!(
                    "{}: no screen {:?} or {:?}",
                    layout.definition, screen.name, layout.chrome
                ));
            }
            read
        })
        .collect();
    report.push(format!(
        "pause screens: {} of {} read",
        screens.len(),
        table.screens.len()
    ));
    let hub = hub.zip(hub_xml).and_then(|(table, xml)| {
        let parsed = Screens::from_xml_with_fallback_globals(&xml, &fallback);
        let read = crate::options_hub::HubScreens::read(table, &parsed, &strings, faces, grid);
        if read.is_none() {
            report.push(format!(
                "{}: no screen {:?}, {:?} or their colours - OPTIONS is the menu's own list",
                table.definition, table.chrome, table.audio
            ));
        }
        read
    });
    PauseScreens {
        screens,
        strings,
        hub,
    }
}

/// The hub's definition file, expanded.
fn hub_text(
    archives: &mut oag_assets::Archives,
    hub: &oag_title::pause_menu::options_hub::OptionsHub,
) -> Result<String, String> {
    archives
        .read_name(hub.definition)
        .map_err(|e| e.to_string())
        .and_then(|blob| oag_ui::xml::expand(&blob).map_err(|e| format!("{e:#}")))
        .map(|xml| lone_first_colours(&xml))
}

/// The hub's file authors its veil as an `<Image>` with `Color1` alone, which the widget reader
/// drops (it wants `color` or all four corners). One colour is read as the whole rect's
/// (**chosen**), for this file only.
fn lone_first_colours(xml: &str) -> String {
    xml.lines()
        .map(|line| {
            if line.contains("Color1=") && !line.contains("Color2=") {
                line.replace("Color1=", "color=")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The pause list's face scales off the body and menu fonts' line heights: the default role
/// scaled from the menu face onto the body one, when a menu face loaded.
#[must_use]
pub fn faces(body_line: f32, menu_line: Option<f32>) -> FaceScales {
    FaceScales {
        default: menu_line.map_or(FaceScales::default().default, |menu| body_line / menu),
        ..FaceScales::default()
    }
}

/// `ids`, resolved off the copy of `entries_path` in the archive named `archive`, for an id
/// the precedence-served table lacks. An id that copy lacks too is left out.
#[must_use]
pub fn strings_in_archive(
    archives: &mut oag_assets::Archives,
    archive: &str,
    entries_path: &str,
    ids: &[&str],
) -> std::collections::HashMap<String, String> {
    archives
        .read_every_name(entries_path)
        .into_iter()
        .find(|(label, _)| label.ends_with(archive))
        .and_then(|(_, blob)| oag_tables::fexml::text(&blob).ok())
        .map(|xml| {
            let table = StringTable::from_xml(&xml);
            ids.iter()
                .filter_map(|id| {
                    table
                        .get(id)
                        .map(|value| ((*id).to_string(), value.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}
