//! The front-end XML loaders: the skin, one of its includes, and the
//! selection screens' layouts read off that include.
//!
//! Split out of [`super`] under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change.

use anyhow::{Context, Result};
use oag_tables::fexml;
use oag_ui::language::StringTable;
use oag_ui::screen::Screens;
use oag_ui::state_machine::SEPARATOR;

/// The front-end root's own `Confirm`/`Back` legend, off `skin_xml` -
/// already-decoded text, the same blob [`super::fury::load`] reads a few
/// lines up in `super::load_shell`, re-parsed here rather than re-fetched
/// from the archive a second time. `globals` is that same root's own
/// `Screens::from_xml`-resolved table (`screens.globals` in the caller),
/// needed to follow a `FEGlobals->` indirection a prompt's own `x`/`y`/
/// `color` may carry. `None` when `skin_xml` is `None` (the root did not
/// decode at all, already reported by the caller) or the file authors no
/// `NavigationController` with either half
/// `oag_ui_screens::campaign::footer::NavigationLegend::read` reads.
///
/// Split out under the 1,000-line rule alongside every other loader in this
/// file, not because this one function is large - it is not - but because
/// `super::load_shell` had no room left for it inline.
#[must_use]
pub(super) fn read_nav_legend(
    skin_xml: Option<&str>,
    globals: &std::collections::HashMap<String, String>,
    strings: &StringTable,
) -> Option<oag_ui_screens::campaign::footer::NavigationLegend> {
    let xml = skin_xml?;
    oag_ui_screens::campaign::footer::NavigationLegend::read(
        &oag_ui::screen::parse(xml),
        globals,
        strings,
    )
}

/// The front-end root's own scrolling tip ticker layout, off the identical
/// `skin_xml`/`globals` pair [`read_nav_legend`] reads - mirrors that
/// function for [`oag_ui_screens::campaign::footer::TickerLayout`], the ordinary
/// menu pages' own footer read rather than `Cell Selection`'s own copy
/// (`oag_game::campaign::read_footer`, which reads the same root a second
/// time for the campaign screens - see that function's own doc for why it
/// cannot share this one's parse). `None` when `skin_xml` is `None`, or the
/// root authors no `TextInfoIsAlwaysLast` viewport - every title but Pulse
/// today.
#[must_use]
pub(super) fn read_ticker(
    skin_xml: Option<&str>,
    globals: &std::collections::HashMap<String, String>,
) -> Option<oag_ui_screens::campaign::footer::TickerLayout> {
    let xml = skin_xml?;
    oag_ui_screens::campaign::footer::TickerLayout::read(&oag_ui::screen::parse(xml), globals)
}

/// One of the skin's `LoadXML` includes, parsed on its own with the skin's
/// globals as fallbacks - which is how an include resolves `FEGlobals->`
/// names it never declares.
pub(super) fn load_included_screens(
    archives: &mut oag_assets::Archives,
    name: &str,
    skin: &Screens,
) -> Result<Screens> {
    load_included(archives, name, skin).map(|(screens, _)| screens)
}

/// A title's standalone `Team Selection` or `Track Creation` definition
/// ([`oag_title::FrontEnd::team_select`], [`oag_title::FrontEnd::track_select`]), parsed with the skin's globals
/// and kept beside its own text - `oag_ui_screens::picker::hd::read` walks the tree
/// again for the widgets [`Screens`] does not collect - and the strings its
/// `idstring`s resolve to in `entries`' own `DATA06` copy, the archive the
/// file itself is on (see `crate::campaign::hd_data06_strings`).
pub(super) struct TeamBox {
    pub(super) screens: Screens,
    pub(super) xml: String,
    pub(super) strings: std::collections::HashMap<String, String>,
}

/// Reads [`TeamBox`]. `None` on a title naming no file, and on one whose
/// file will not read, which is reported.
pub(super) fn load_team_select(
    archives: &mut oag_assets::Archives,
    name: Option<&str>,
    entries: Option<&str>,
    skin: &Screens,
    report: &mut Vec<String>,
) -> Option<TeamBox> {
    load_hd_selection(archives, name, entries, skin, &[], "ship", report)
}

/// Reads [`TeamBox`] for the track screen. `extra_ids` are strings the
/// screen's code looks up that no `idstring` in the file names - the RECORDS
/// table's row labels.
pub(super) fn load_track_select(
    archives: &mut oag_assets::Archives,
    name: Option<&str>,
    entries: Option<&str>,
    skin: &Screens,
    report: &mut Vec<String>,
) -> Option<TeamBox> {
    load_hd_selection(
        archives,
        name,
        entries,
        skin,
        &oag_ui_screens::picker::hd::track::RECORD_ROW_IDS,
        "track",
        report,
    )
}

fn load_hd_selection(
    archives: &mut oag_assets::Archives,
    name: Option<&str>,
    entries: Option<&str>,
    skin: &Screens,
    extra_ids: &[&str],
    which: &str,
    report: &mut Vec<String>,
) -> Option<TeamBox> {
    let name = name?;
    let (screens, xml) = load_included(archives, name, skin)
        .inspect_err(|error| report.push(format!("{name}: {error:#} - no {which} screen")))
        .ok()?;
    let ids: Vec<&str> = xml
        .split("idstring=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .chain(extra_ids.iter().copied())
        .collect();
    let strings = entries
        .map(|path| crate::campaign::hd_data06_strings(archives, path, &ids))
        .unwrap_or_default();
    Some(TeamBox {
        screens,
        xml,
        strings,
    })
}

/// The pictures of the race load that no screen names: the game tips' (`oag_title::loading::GameTips`)
/// and the attract demo's still. Asked for by name, so they are in the sheet the load draws from.
pub(super) fn race_load_textures(loading: Option<&oag_title::Loading>) -> Vec<String> {
    let Some(loading) = loading else {
        return Vec::new();
    };
    let mut out: Vec<String> = loading.demo_still.map(str::to_string).into_iter().collect();
    if let Some(tips) = loading.game_tips {
        out.extend(tips.rows.iter().map(|row| tips.entry(row.texture)));
        out.push(tips.entry(tips.question_mark));
    }
    out
}

/// Every team's own `FE\Logo.gtf`, every model's own thumbnail and the
/// cursor ring, for a source whose ship screen draws them - asked for by
/// name alongside what the screens name, since the `Logo` widget authors no
/// `src` and the `HexSelection` widget names no art at all. See
/// `oag_ui_screens::picker::hd::logo_src` and `picker::hd::hex`.
pub(super) fn team_logos(team_box: bool, teams: &[oag_raceplay::catalogue::Team]) -> Vec<String> {
    if !team_box {
        return Vec::new();
    }
    let mut out: Vec<String> = teams
        .iter()
        .map(|team| oag_ui_screens::picker::hd::logo_src(&team.location))
        .collect();
    out.extend(teams.iter().flat_map(|team| {
        team.models.iter().filter_map(|model| {
            model.livery_number.map(|number| {
                oag_ui_screens::picker::hd::hex::thumb_src(&model.model_location, number)
            })
        })
    }));
    out.push(oag_ui_screens::picker::hd::hex::THICK_OUT_SRC.to_string());
    out.push(oag_ui_screens::picker::hd::hex::LOCK_SRC.to_string());
    out.push(oag_ui_screens::picker::hd::BLOCK_ARROW_SRC.to_string());
    out.push(oag_ui_screens::campaign::hd::cell_brackets::SRC.to_string());
    out.sort_unstable();
    out.dedup();
    out
}

/// Every circuit's own emblem and grid icon, for a source whose track screen draws one -
/// asked for by name, since the `Emblem` widget authors no `src`. See
/// `oag_ui_screens::picker::hd::track::emblem_src`.
pub(super) fn track_emblems(
    track_box: bool,
    tracks: &[oag_raceplay::catalogue::Track],
) -> Vec<String> {
    if !track_box {
        return Vec::new();
    }
    let mut out: Vec<String> = tracks
        .iter()
        .flat_map(|track| {
            [
                oag_ui_screens::picker::hd::track::emblem_src(&track.location),
                oag_ui_screens::picker::hd::track::grid_icon_src(&track.location),
            ]
        })
        .collect();
    // `TrackHexSelection` names no art either: the same hexagon and cursor
    // ring as `Team Selection`'s grid, and its own direction glyph.
    out.push(oag_ui_screens::picker::hd::track::DIRECTION_SRC.to_string());
    out.push(oag_ui_screens::picker::hd::hex::HEX_SRC.to_string());
    out.push(oag_ui_screens::picker::hd::hex::THICK_OUT_SRC.to_string());
    out.push(oag_ui_screens::campaign::hd::cell_brackets::SRC.to_string());
    out.sort_unstable();
    out.dedup();
    out
}

fn load_included(
    archives: &mut oag_assets::Archives,
    name: &str,
    skin: &Screens,
) -> Result<(Screens, String)> {
    let blob = archives
        .read_name(name)
        .with_context(|| format!("reading {name} out of {}", archives.layout.describe()))?;
    let xml = if fexml::is_fexml(&blob) {
        fexml::expand(&blob).map_err(|e| anyhow::anyhow!("expanding the front-end XML: {e}"))?
    } else {
        String::from_utf8(blob).context("the front-end XML is not text")?
    };
    let globals: Vec<(&str, &str)> = skin
        .globals
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    Ok((Screens::from_xml_with_fallback_globals(&xml, &globals), xml))
}

/// The globals every *activated* style skin declares, sorted by name.
///
/// **Pure's front end is skinnable and Pulse's is not**, and that is why its
/// own `Data\Plugins\PI001\GUI\Skin.xml` declares 13 globals against Pulse's
/// 56: the other 37 - every colour the selection screens, the stat panels and
/// the title text draw in - live in `Data\Skins\Default\Skin.xml`, a second
/// skin the plugin definition activates alongside the UI one:
///
/// ```xml
/// <PI_Skin name="UI">      <Values location="Data\Plugins\PI001\GUI" activate="true"/>
/// <PI_Skin name="Default"> <Values location="Data\Skins\Default" style="true" activate="true"/>
/// <PI_Skin name="Hacker">  <Values location="Data\Skins\Hacker" style="true"/>
/// ```
///
/// `Hacker` is the same file with a black background and is **not**
/// activated, so it is not read - which is the whole reason to follow
/// `activate` rather than load every `PI_Skin` on the disc.
///
/// Pulse declares exactly one `PI_Skin`, the UI one, whose `Skin.xml` is the
/// front-end root already loaded - so this returns nothing there and changes
/// nothing, measured on both pressings rather than assumed.
///
/// A skin that will not read is reported and skipped: a missing colour falls
/// back the way it always did, which is a duller screen and not a dead one.
fn style_skin_globals(
    archives: &mut oag_assets::Archives,
    plugin_definition: &str,
    front_end_root: &str,
    report: &mut Vec<String>,
) -> Vec<(String, String)> {
    let Ok(blob) = archives.read_name(plugin_definition) else {
        return Vec::new();
    };
    let Ok(xml) = expand_front_end_xml(&blob) else {
        return Vec::new();
    };
    let mut skins = Vec::new();
    collect_skins(&fexml::parse(&xml), &mut skins);
    let mut out: Vec<(String, String)> = Vec::new();
    for location in skins {
        let name = format!(r"{location}\Skin.xml");
        // The UI skin is the front-end root, already loaded with its own
        // globals; reading it again here would only shadow itself.
        if name.eq_ignore_ascii_case(front_end_root) {
            continue;
        }
        match archives
            .read_name(&name)
            .map_err(|e| e.to_string())
            .and_then(|blob| expand_front_end_xml(&blob).map_err(|e| e.to_string()))
        {
            Ok(xml) => {
                let globals = Screens::from_xml(&xml).globals;
                report.push(format!("style skin {name}: {} globals", globals.len()));
                out.extend(globals);
            }
            Err(error) => report.push(format!("{name}: {error} - its globals are unread")),
        }
    }
    out.sort();
    out
}

/// Every activated `PI_Skin`'s `location`, in document order.
fn collect_skins(node: &fexml::Node, out: &mut Vec<String>) {
    for skin in node.children_named("PI_Skin") {
        if skin.flag("activate") == Some(true)
            && let Some(location) = skin.value("location")
        {
            out.push(location.to_string());
        }
    }
    for child in &node.children {
        collect_skins(child, out);
    }
}

/// Front-end XML is stored with its element and attribute names shortened
/// through a per-file dictionary; files that begin `<?xml` are already plain.
fn expand_front_end_xml(blob: &[u8]) -> Result<String> {
    if fexml::is_fexml(blob) {
        fexml::expand(blob).map_err(|e| anyhow::anyhow!("expanding the front-end XML: {e}"))
    } else {
        String::from_utf8(blob.to_vec()).context("the front-end XML is not text")
    }
}

/// Reads the front-end root, with the activated style skins' globals seeded
/// under the title's own measured stand-ins.
///
/// **The style skins first**, because on a skinnable front end most of the
/// colours are the style's - see [`style_skin_globals`]. Both go in as
/// *fallbacks*, so the root's own declarations win over either.
///
/// Which order they are in turns out not to matter on the one title that has
/// a style skin: Pure's root declares 9 globals, its style skin 41, and the
/// union is 50 - **the two files name no global in common**, measured rather
/// than assumed. The precedence is stated anyway so that a title that does
/// overlap resolves predictably rather than by whichever file was read last.
///
/// `profile` supplies the title's own stand-in globals and its
/// [`colour_template`](oag_title::BootProfile::colour_template), applied to the
/// root's declarations before any widget is built.
pub(super) fn load_screens(
    archives: &mut oag_assets::Archives,
    root: &str,
    plugin_definition: &str,
    profile: &oag_title::BootProfile,
    fallback_images: &[(&str, &str)],
    movie_region: &str,
    report: &mut Vec<String>,
) -> Result<Screens> {
    let style = style_skin_globals(archives, plugin_definition, root, report);
    let fallback_globals: Vec<(&str, &str)> = style
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .chain(profile.fallback_globals.iter().copied())
        .collect();
    let fallback_globals = fallback_globals.as_slice();
    // The one piece with no degraded form: a front end with no screens is not a
    // front end. The message names the archives searched, because on a source
    // whose front-end root has never been located that is the useful half.
    let blob = archives
        .read_name(root)
        .with_context(|| format!("reading {} out of {}", root, archives.layout.describe()))?;

    // Front-end XML is stored with its element and attribute names shortened
    // through a per-file dictionary. Files that begin `<?xml` are already plain.
    let xml = if fexml::is_fexml(&blob) {
        fexml::expand(&blob).map_err(|e| anyhow::anyhow!("expanding the front-end XML: {e}"))?
    } else {
        String::from_utf8(blob).context("the front-end XML is not text")?
    };

    // This title's own measured stand-ins, not every title's. Pure's table used
    // to be handed to every source on the grounds that `or_insert` made it a
    // no-op on Pulse - true, and true only for as long as no two titles measure a
    // *different* value for one name. Pulse's own table is empty.
    let screens = Screens::from_xml_with_fallbacks(
        &xml,
        fallback_globals,
        fallback_images,
        profile.colour_template,
    );
    report.push(format!(
        "{}: {} screens, {} globals, {} LoadXML includes",
        root,
        screens.screens.len(),
        screens.globals.len(),
        screens.load_xml.len()
    ));
    for screen in screens.with_movies() {
        // One line per widget. A screen with four of them used to report one,
        // whichever the parser happened to keep last, which made the other three
        // look absent from the disc.
        for movie in &screen.movies {
            report.push(format!(
                "  screen {:?} plays {}",
                screen.name,
                movie.entry_name(movie_region)
            ));
        }
    }
    Ok(screens)
}

/// The race box's two layouts off its parsed definition, or neither when
/// the title names none.
///
/// The face ratios are measured off the faces actually loaded where both
/// are - `default` against `menu` - and Pulse's own `small` where the third
/// is not. See [`oag_ui_screens::picker::FaceScales`].
#[allow(
    clippy::too_many_arguments,
    reason = "each is a separate fact of the two screens: the three files, the strings and faces, the grid"
)]
pub(super) fn selection_layouts(
    race_box: Option<&Screens>,
    team_box: Option<&TeamBox>,
    track_box: Option<&TeamBox>,
    strings: &oag_ui::language::StringTable,
    font: &oag_ui::font::Atlas,
    menu_font: Option<&oag_ui::font::Atlas>,
    native_default: bool,
    // `MenuSkin::small_font`: the glyph slot that holds the `small` face.
    small_role: Option<&'static str>,
    // `MenuSkin::default_face_is_row_face`: HD's rows are the `default` face, ratio 1.
    default_is_row_face: bool,
    space: oag_display::space::Space,
    front_end: Option<&oag_title::FrontEnd>,
    entry_pitch: Option<f32>,
    report: &mut Vec<String>,
) -> (
    Option<oag_ui_screens::picker::Layout>,
    Option<oag_ui_screens::picker::Layout>,
    Option<[oag_ui_screens::picker::Layout; 2]>,
) {
    let borrows_ps2_split = front_end.is_some_and(|front_end| front_end.borrows_ps2_split_screens);
    let ship_pose = front_end.and_then(|front_end| front_end.ship_preview_pose);
    let hex_fill = front_end.and_then(|front_end| front_end.hex_selected_fill);
    let hex_ring = front_end.and_then(|front_end| front_end.team_hex_ring_peak);
    let track_labels = front_end.map_or(&[][..], |front_end| front_end.track_label_overrides);
    let faces = oag_ui_screens::picker::FaceScales {
        default: oag_ui_screens::picker::FaceScales::default_ratio(
            font.line_height,
            menu_font.map(|menu| menu.line_height),
            default_is_row_face,
        ),
        native_default,
        small_role,
        ..oag_ui_screens::picker::FaceScales::default()
    };
    let track_select = race_box
        .and_then(|included| {
            oag_ui_screens::picker::Layout::read(
                included,
                oag_ui_screens::picker::Kind::Track,
                strings,
                faces,
                [space.size.0, space.size.1],
            )
        })
        .map(|mut layout| {
            layout.override_labels(track_labels, strings);
            layout.entry_pitch = entry_pitch;
            layout
        })
        .or_else(|| {
            let track_box = track_box?;
            let strings = with_served_gaps(strings, track_box);
            let grid = [space.size.0, space.size.1];
            oag_ui_screens::picker::hd::track::read(
                &track_box.xml,
                &track_box.screens,
                &strings,
                faces,
                grid,
            )
            .map(|mut layout| {
                if let Some(fill) = hex_fill
                    && let Some(grid) = layout
                        .hd_track
                        .as_mut()
                        .and_then(|screen| screen.hex_grid.as_mut())
                {
                    grid.selected_column = fill;
                }
                layout
            })
        });
    let ship_select = race_box
        .and_then(|included| {
            oag_ui_screens::picker::Layout::read(
                included,
                oag_ui_screens::picker::Kind::Ship,
                strings,
                faces,
                [space.size.0, space.size.1],
            )
            .map(|layout| oag_ui_screens::picker::Layout {
                entry_pitch,
                ..layout
            })
        })
        .or_else(|| {
            let team_box = team_box?;
            let strings = with_served_gaps(strings, team_box);
            let grid = [space.size.0, space.size.1];
            oag_ui_screens::picker::hd::read(
                &team_box.xml,
                &team_box.screens,
                &strings,
                faces,
                grid,
            )
            .map(|mut layout| {
                // A title whose screen update writes the craft's rest values over the widget
                // draws those; the origin, `nearZ` and `ObeySafeZone` stay authored.
                if let Some(pose) = ship_pose
                    && let Some(model) = layout
                        .hd
                        .as_mut()
                        .and_then(|screen| screen.ship_model.as_mut())
                {
                    report.push(format!(
                        "ship preview: rest pose from the screen's update (rotation {:?}, position {:?}, scale {}, lens {} degrees, picture zoom {})",
                        pose.rotation, pose.position, pose.scale, pose.fov_degrees, pose.zoom
                    ));
                    [model.rot_x, model.rot_y] = pose.rotation;
                    model.position = [pose.position[0], pose.position[1]];
                    model.z = pose.position[2];
                    model.scale = pose.scale;
                    model.fov_degrees = pose.fov_degrees;
                    model.zoom = pose.zoom;
                }
                if let Some(grid) = layout.hd.as_mut().and_then(|screen| screen.hex.as_mut()) {
                    if let Some(fill) = hex_fill {
                        grid.selected_column = fill;
                    }
                    if let Some(peak) = hex_ring {
                        grid.ring_peak = Some(peak);
                    }
                }
                layout
            })
        });
    // A source that authors `Team SelectionSplit` has one (Pulse's PS2 pressing); a title
    // whose pressings borrow the PS2's design builds it from the PS2's numbers on the
    // pressing's own grid when this one authors none.
    let grid = [space.size.0, space.size.1];
    let authored = race_box.and_then(|included| {
        oag_ui_screens::picker::Layout::read_split(included, strings, faces, grid)
    });
    let borrowed = authored.is_none() && borrows_ps2_split;
    let ship_select_split = authored.or_else(|| {
        borrowed
            .then(|| {
                oag_ui_screens::picker::borrow::read_borrowed(
                    &race_box?.globals,
                    strings,
                    faces,
                    grid,
                )
            })
            .flatten()
    });
    report.push(format!(
        "selection screens: track {}, ship {}, split ship {}",
        track_select.as_ref().map_or("unread", |_| "read"),
        ship_select.as_ref().map_or("unread", |_| "read"),
        match (&ship_select_split, borrowed) {
            (Some(_), true) => "borrowed from the PS2 pressing (placement not measured on it)",
            (Some(_), false) => "read",
            (None, _) => "not authored",
        },
    ));
    (track_select, ship_select, ship_select_split)
}

/// `strings` with what the served table lacks filled in from `file`'s own
/// `DATA06` copy. An id both copies carry keeps the served copy's text, as
/// every other screen does.
fn with_served_gaps(
    strings: &oag_ui::language::StringTable,
    file: &TeamBox,
) -> oag_ui::language::StringTable {
    let mut strings = strings.clone();
    strings.merge(
        file.strings
            .iter()
            .filter(|(id, _)| strings.get(id).is_none())
            .map(|(id, text)| (id.clone(), text.clone()))
            .collect(),
    );
    strings
}

/// What the race box's `Single Player` screen authors for the rows this build
/// reads: the `KILLS` row's targets and the `WEAPONS` row's two states, each in
/// the order the disc's own list has them. Empty when the title names no such
/// file ([`oag_title::FrontEnd::race_setup`]) or it will not read (reported),
/// which leaves the row unusable rather than offering values nothing authored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RaceSetup {
    /// The `Eliminations` list (`5`, `10`, `15`, `20`, `25` on Pulse).
    pub kill_targets: Vec<String>,
    /// The `TARGET` row's values on a title whose Eliminator ends on a score: the
    /// `Eliminations` slider's steps (`200` to `600` by `20` on HD), read off the file the
    /// score rule names ([`oag_title::eliminator::ScoreTarget::Slider`]). Empty elsewhere.
    pub score_targets: Vec<String>,
    /// Where that slider opens ([`oag_tables::race_setup::Slider::opens_on`]): `200` on Omega
    /// by its own `default`, the minimum on HD, which authors none.
    pub score_target_default: Option<String>,
    /// The `ZONE TARGET` row's values: the `NitroTarget` slider's steps (`15` to `55` by `5` on
    /// HD and Omega), read off the file the title's Zone Battle names
    /// ([`oag_title::zone_battle::ZoneBattle::target_slider`]). Empty elsewhere.
    pub zone_targets: Vec<String>,
    /// Where the `ZONE TARGET` row opens: the slider's own `default` where it authors one, else
    /// the title's [`oag_title::zone_battle::ZoneBattle::default_target`].
    pub zone_target_default: Option<String>,
    /// The `Weapons` list as `(string id, value)`: `("FE_ON", "On")` then
    /// `("FE_OFF", "Off")` on Pulse. The value is what the original's
    /// `Race_ReadSetupOptions` compares against `"On"`; the string id is the
    /// row's label in the front end's own string table.
    pub weapons: Vec<(String, String)>,
    /// The entries of the title's own mode data ([`oag_ui::menu::mode_data`]) that something
    /// other than a mod answered when the source opened: the disc, its DLC, the player's
    /// override or this project's fallback. With the mods registered now they decide which
    /// modes are offered ([`Self::modes`]), so switching a mod needs no second open.
    pub mode_data_held: Vec<String>,
    /// The modes a network race does not offer because their package is not mounted
    /// ([`oag_title::AddOn::network_modes`]).
    pub network_modes_withheld: Vec<oag_race::Mode>,
}

impl RaceSetup {
    /// The race modes `title` offers on this source ([`oag_ui::menu::offered_modes`]): its own
    /// mode data held by [`Self::mode_data_held`] or by a mod that is on now
    /// ([`oag_source::layers::registered_mods_hold`]).
    #[must_use]
    pub fn modes(&self, title: &oag_title::Title) -> Vec<oag_race::Mode> {
        offered_modes(title, &self.mode_data_held)
    }

    /// The `WEAPONS` row's options: stored as the disc's `value` (`On`/`Off`),
    /// shown as its own string for the entry (`FE_ON`/`FE_OFF`, in the
    /// language `strings` is for).
    #[must_use]
    pub fn weapon_choices(
        &self,
        strings: &oag_ui::language::StringTable,
    ) -> Vec<oag_ui::menu::Choice> {
        self.weapons
            .iter()
            .map(|(id, value)| oag_ui::menu::Choice::labelled(value, strings.get_or_id(id)))
            .collect()
    }
}

/// The race box's `Single Player` lists - see [`RaceSetup`]: the `KILLS` and `WEAPONS` rows'
/// off [`oag_title::FrontEnd::race_setup`], read only where the title names its file.
pub(super) fn read_race_setup(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    front_end: &oag_title::FrontEnd,
    report: &mut Vec<String>,
) -> RaceSetup {
    let mut setup = read_setup_lists(archives, front_end.race_setup, report);
    setup.mode_data_held = mode_data_held(archives, title);
    setup.network_modes_withheld = oag_raceplay::catalogue::network_modes_withheld(archives, title);
    if let oag_title::eliminator::EliminatorRule::Score(rule) = title.eliminator.value
        && let oag_title::eliminator::ScoreTarget::Slider(path) = rule.target
    {
        let slider = read_score_slider(archives, path, report);
        setup.score_targets = (slider.iter())
            .flat_map(oag_tables::race_setup::Slider::values)
            .map(|step| step.to_string())
            .collect();
        setup.score_target_default = slider.map(|slider| slider.opens_on().to_string());
    }
    if let Some(zone_battle) = title.race.zone_battle
        && let Some(path) = zone_battle.target_slider
    {
        let slider = read_slider(archives, path, ("NitroTarget", "ZONE TARGET"), report);
        setup.zone_targets = (slider.iter())
            .flat_map(oag_tables::race_setup::Slider::values)
            .map(|step| step.to_string())
            .collect();
        let default = u32::from(zone_battle.default_target);
        setup.zone_target_default = slider.map(|slider| {
            (slider.default)
                .filter(|authored| slider.values().contains(authored))
                .unwrap_or(default)
                .to_string()
        });
    }
    setup
}

/// The race modes `title` offers ([`oag_ui::menu::offered_modes`]) where `held` is the mode data
/// something other than a mod holds ([`RaceSetup::mode_data_held`]) and the mods registered now
/// ([`oag_source::layers::registered_mods_hold`]) hold the rest.
#[must_use]
pub fn offered_modes(title: &oag_title::Title, held: &[String]) -> Vec<oag_race::Mode> {
    oag_ui::menu::offered_modes(title, &|name| {
        held.iter().any(|h| h.eq_ignore_ascii_case(name))
            || oag_source::layers::registered_mods_hold(title, name)
    })
}

/// The entries of `title`'s own mode data that `archives` holds anywhere but in a mod layer
/// ([`RaceSetup::mode_data_held`]).
#[must_use]
pub fn mode_data_held(archives: &oag_assets::Archives, title: &oag_title::Title) -> Vec<String> {
    oag_race::Mode::ALL
        .into_iter()
        .filter_map(|mode| oag_ui::menu::mode_data(mode, title))
        .flatten()
        .filter(|name| {
            archives.locate(name).is_some()
                && archives.layer_of(name) != Some(oag_assets::layers::Kind::Mod)
        })
        .map(str::to_string)
        .collect()
}

/// The `Eliminations` slider in `name`: HD's `TARGET` row. `None`, and reported, when the
/// file will not read or authors no such slider, which leaves the row unusable rather than
/// offering numbers nothing authored.
fn read_score_slider(
    archives: &mut oag_assets::Archives,
    name: &str,
    report: &mut Vec<String>,
) -> Option<oag_tables::race_setup::Slider> {
    read_slider(archives, name, ("Eliminations", "TARGET"), report)
}

/// The slider `slider` off the front-end file `name`, reported by the `row` it fills when the
/// file or the slider will not read.
fn read_slider(
    archives: &mut oag_assets::Archives,
    name: &str,
    (slider_name, row): (&str, &str),
    report: &mut Vec<String>,
) -> Option<oag_tables::race_setup::Slider> {
    let xml = archives
        .read_name(name)
        .map_err(anyhow::Error::from)
        .and_then(|blob| {
            fexml::text(&blob).map_err(|e| anyhow::anyhow!("reading the front-end XML: {e}"))
        });
    let slider = match xml {
        Ok(xml) => oag_tables::race_setup::slider(&xml, slider_name),
        Err(error) => {
            report.push(format!("{name}: {error:#} - no {row} row values"));
            return None;
        }
    };
    if slider.is_none() {
        report.push(format!(
            "{name}: no {slider_name} slider - no {row} row values"
        ));
    }
    slider
}

/// The `KILLS` and `WEAPONS` lists off `name`.
fn read_setup_lists(
    archives: &mut oag_assets::Archives,
    name: Option<&str>,
    report: &mut Vec<String>,
) -> RaceSetup {
    let Some(name) = name else {
        return RaceSetup::default();
    };
    let xml = archives
        .read_name(name)
        .map_err(anyhow::Error::from)
        .and_then(|blob| {
            fexml::text(&blob).map_err(|e| anyhow::anyhow!("reading the front-end XML: {e}"))
        });
    match xml {
        Ok(xml) => RaceSetup {
            kill_targets: list_entries(&xml, "Eliminations")
                .into_iter()
                .map(|(string, _)| string)
                .collect(),
            score_targets: Vec::new(),
            score_target_default: None,
            zone_targets: Vec::new(),
            zone_target_default: None,
            weapons: list_entries(&xml, "Weapons")
                .into_iter()
                .filter_map(|(string, value)| Some((string, value?)))
                .collect(),
            mode_data_held: Vec::new(),
            network_modes_withheld: Vec::new(),
        },
        Err(error) => {
            report.push(format!(
                "{name}: {error:#} - no KILLS or WEAPONS row values"
            ));
            RaceSetup::default()
        }
    }
}

/// The original's settings-screen look, read off the file the skin names -
/// Pulse's `RaceBox_Definition.xml`, which holds `Single Player`. `None` on a title
/// whose skin names no settings screen, and on a file that will not read or
/// whose screen authors no `<List>`, which is reported.
pub(super) fn read_settings_layout(
    archives: &mut oag_assets::Archives,
    skin: &oag_title::MenuSkin,
    globals: &std::collections::HashMap<String, String>,
    sprites: &[(String, oag_ui::frontend::Placed)],
    report: &mut Vec<String>,
) -> Option<oag_ui::menu::SettingsLayout> {
    let spec = skin.settings?;
    let name = spec.file;
    let xml = archives
        .read_name(name)
        .map_err(anyhow::Error::from)
        .and_then(|blob| {
            fexml::text(&blob).map_err(|e| anyhow::anyhow!("reading the front-end XML: {e}"))
        });
    let layout = xml.map(|xml| oag_ui::menu::SettingsLayout::read(&xml, globals, spec, sprites));
    match layout {
        Ok(Some(layout)) => {
            report.push(layout.describe());
            Some(layout)
        }
        Ok(None) => {
            report.push(format!(
                "{name}: no {:?} screen with a <List> to place a settings column by; the pages draw as plain rows",
                spec.screen
            ));
            None
        }
        Err(error) => {
            report.push(format!("{name}: {error:#}; the pages draw as plain rows"));
            None
        }
    }
}

/// The `string` (`idstring` on an entry that names a string-table id) and the
/// `value`, when the entry has one, of every tag in the first list named `list`
/// that carries one, unparsed. The tag's own name is
/// not matched: the front end's shortened XML expands it per file.
fn list_entries(xml: &str, list: &str) -> Vec<(String, Option<String>)> {
    let Some(at) = xml.find(&format!("name=\"{list}\"")) else {
        return Vec::new();
    };
    let body = &xml[at..];
    let body = &body[..body.find("</List>").unwrap_or(body.len())];
    body.split('<')
        .filter_map(|tag| {
            let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
            // The row's own settings (`<Values idstring="RB_NUMP" x= ...>`): its
            // `idstring` is the row's label, not one of its entries.
            if tag.split_whitespace().next() == Some("Values") {
                return None;
            }
            let attribute = |key: &str| {
                let rest = tag.split(&format!(" {key}=\"")).nth(1)?;
                rest.split('"').next().map(str::to_string)
            };
            Some((
                attribute("string").or_else(|| attribute("idstring"))?,
                attribute("value"),
            ))
        })
        .collect()
}

#[cfg(test)]
mod race_setup_tests {
    use super::list_entries;

    #[test]
    fn a_list_is_read_in_authored_order_and_nothing_else() {
        let xml = r#"<List name="Weapons" global="Weapons"><Entry idstring="FE_ON" value="On"></Entry><Entry idstring="FE_OFF" value="Off"></Entry></List>
<List name="Eliminations" focus="true" global="Eliminations"><Anim x="250"/><Data string="5"/><Data string="10"/><Data string="25"/></List>
<Text string="later"/>"#;
        let kills: Vec<String> = list_entries(xml, "Eliminations")
            .into_iter()
            .map(|(string, _)| string)
            .collect();
        assert_eq!(kills, ["5", "10", "25"]);
        assert_eq!(
            list_entries(xml, "Weapons"),
            [
                ("FE_ON".to_string(), Some("On".to_string())),
                ("FE_OFF".to_string(), Some("Off".to_string())),
            ]
        );
        assert!(list_entries("<List name=\"Mode\"/>", "Eliminations").is_empty());
    }

    /// HD's lists put the row's own `idstring` on a `Values` tag ahead of the entries: that is
    /// the label, not an entry.
    #[test]
    fn a_rows_own_values_tag_is_not_one_of_its_entries() {
        let xml = r#"<List name="NumberOfPlayers" global="NumberOfPlayers" default="1" delay="0.35">
      <Values idstring="RB_NUMP" x="160" y="370" font="small"></Values>
      <Entry string="1" intvalue="14"></Entry>
      <Entry string="2" intvalue="15"></Entry>
    </List>
    <List name="SplitScreen" global="SplitScreen" default="RB_HORIZ">
      <Values idstring="RB_SPLSCR" x="160" y="420" IDCantFocusString="FE_OFF"></Values>
      <Entry idstring="RB_HORIZ" intvalue="18"></Entry>
      <Entry idstring="RB_VERT" intvalue="19"></Entry>
    </List>"#;
        let ids = |list| -> Vec<String> {
            list_entries(xml, list)
                .into_iter()
                .map(|(string, _)| string)
                .collect()
        };
        assert_eq!(ids("NumberOfPlayers"), ["1", "2"]);
        assert_eq!(ids("SplitScreen"), ["RB_HORIZ", "RB_VERT"]);
    }
}

/// The pause screens of a title that draws them from its definition file, and the words they
/// use: the served string table with what it lacks filled in from the archive that has it
/// (`FE_GHOST` is in `DATA06`'s English table and in none of the base game's).
#[derive(Debug, Clone, Default)]
pub struct PauseScreens {
    /// One per screen [`oag_title::PauseMenu::screens`] names that read.
    pub screens: Vec<oag_ui_screens::pause::PauseScreen>,
    /// The words for the rows and the chrome.
    pub strings: StringTable,
}

/// The textures the pause screens of a title that draws them from its definition file name, for
/// the menus' sheet: every image and tile icon of each screen of [`oag_title::PauseMenu::screens`],
/// of the screen it is nested in (a touch screen's panel and heading) and of the screens nested in
/// it (a touch screen's confirm dialogs). Empty when the title names no layout or the file will
/// not read; [`read_pause_screens`] says why.
pub(super) fn pause_textures(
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
    let mut out: Vec<String> = Vec::new();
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

/// The title's pause screens off its definition file: every screen of
/// [`oag_title::PauseMenu::screens`] with the chrome screen behind it, laid out as the disc
/// authors them. Empty for a title that names no layout, and for one whose file will not read
/// (said in `report`, and the page is then the front end's own list).
#[allow(
    clippy::too_many_arguments,
    reason = "each is read from a different place in `load_shell`"
)]
pub(super) fn read_pause_screens(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    globals: &std::collections::HashMap<String, String>,
    served: &StringTable,
    entries: Option<&str>,
    faces: oag_ui_screens::picker::FaceScales,
    space: oag_display::space::Space,
    report: &mut Vec<String>,
) -> PauseScreens {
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
    let gaps: Vec<&str> = xml
        .split("idstring=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .filter(|id| served.get(id).is_none())
        .collect();
    let mut strings = served.clone();
    if let Some(entries) = entries {
        strings.merge(crate::campaign::hd_data06_strings(archives, entries, &gaps));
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
                Some(touch) => oag_ui_screens::pause::PauseScreen::read_touch(
                    &parsed,
                    screen.name,
                    touch,
                    &strings,
                    faces,
                    grid,
                ),
                None => oag_ui_screens::pause::PauseScreen::read(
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
    PauseScreens { screens, strings }
}
