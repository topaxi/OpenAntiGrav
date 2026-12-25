//! The disc's main and RACE pages, off the ISO through `oag_ui_screens::shell` and drawn from
//! `oag_ui::menu`'s own list, as the desktop draws them
//! (`crates/ui-screens/tests/shell_menu_ground_truth.rs`). The pages stay loaded through a race,
//! for its pause screen.

use alloc::vec::Vec;
use std::format;
use std::string::String;

use n3ds_drive::field::Choice;
use n3ds_drive::menu::{Item, Offer, Pick};
use n3ds_drive::tuning::{self, Tuning};
use n3ds_drive::ui::Screen;
use oag_core::buttons::Input;
use oag_ui::font::Atlas;
use oag_ui::frontend::{Align, Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui::menu::{
    Choice as Row, Definition, Frame, Menu, MenuEvent, Skin, Value, ValueSource, draw_list,
    read_frame,
};
use oag_ui::prompt::Substitution;
use oag_ui::quads::triangles::{Texture, Vertex};
use oag_ui::quads::{Faces, HudStretch};
use oag_ui_screens::campaign::footer::NavigationLegend;
use oag_ui_screens::picker::FaceScales;
use oag_ui_screens::shell::endrace::read_pulse;
use oag_ui_screens::shell::{fonts, headings, screens, sprites};
use psp::sys::{self, GuState, TexturePixelFormat};

use crate::gu;
use crate::painter::{self, Corner, Picture};
use crate::power::Power;
use crate::results;
use crate::settings::Settings;

/// A band of a page's rows: the GE reads no page higher than [`painter::MOST`].
struct Band {
    top: f32,
    picture: Picture,
}

/// How many rows `menu` shows at once.
fn visible(skin: &Skin, frame: &Frame, menu: &Menu) -> usize {
    oag_ui::menu::visible_rows(skin, frame, menu.reserves_unavailable_note())
}

/// The first page of the menu with the picks on their rows.
fn front_menu(
    definition: &Definition,
    offer: &Offer,
    pick: &Pick,
    settings: &Settings,
    strings: &StringTable,
) -> Menu {
    let mut menu = Menu::new(definition.clone());
    supply(&mut menu, offer, pick, strings);
    let power = settings.power().short();
    menu.seed("power.mode", &Value::Text(power.into()));
    menu.settle();
    menu
}

/// The rows one band of a glyph page shares with the next: a glyph is far lower.
const OVERLAP: u32 = 96;

/// The faces in the order their pages are kept: rows, body, title.
const ROWS: usize = 0;
const BODY: usize = 1;
const TITLE: usize = 2;

pub struct Front {
    sheet: Vec<Band>,
    atlases: [Option<Atlas>; 3],
    faces: [Vec<Band>; 3],
    body_role: Option<&'static str>,
    title_role: &'static str,
    frame: Frame,
    skin: Skin,
    pens: oag_ui::font::Pens,
    menu: Menu,
    definition: Definition,
    strings: StringTable,
    support: String,
    /// Where each picture sits on the sheet, for the widgets that name one.
    placed: Vec<(String, Placed)>,
    /// The end-of-race screens, where the disc's read.
    board: Option<results::Screens>,
    offer: Offer,
    pick: Pick,
    settings: Settings,
    /// Why the last race did not start, drawn over the page.
    note: Option<String>,
    /// The footer's `Confirm` and `Back`, off the front-end root.
    legend: Option<NavigationLegend>,
    screen: Screen,
}

impl Front {
    /// The menu of the ISO at `source`, the loader's lines added to `report`.
    #[inline(never)]
    pub fn load(source: &str, support: &str, report: &mut Vec<String>) -> Result<Self, String> {
        let title = oag_pulse::TITLE;
        let front_end = title.front_end.ok_or("the title has no front end")?;
        let menu_skin = front_end.menu.ok_or("the title has no menu skin")?;
        let mut archives =
            oag_assets::Archives::open(source, title).map_err(|e| format!("the ISO: {e}"))?;
        let languages = oag_ui::language::load::load_languages(
            &mut archives,
            front_end.offered_languages(None),
            front_end.disc_strings,
            report,
        );
        let font = fonts::load_font(&mut archives, &languages, None, title.prompts, report)
            .with_prompts(title.prompts);
        let shell = screens::load_screens(
            &mut archives,
            front_end.root,
            title.plugin_definition,
            front_end.boot,
            front_end.boot.fallback_images,
            "EU",
            report,
        )
        .map_err(|e| format!("the front end's screens: {e}"))?;
        let strings = oag_ui::language::load::load_strings(&mut archives, &languages, None, report);
        let (menu_font, title_font, buttons_font) = fonts::load_role_fonts(
            &mut archives,
            &languages,
            None,
            menu_skin,
            1.0,
            title.prompts,
            report,
        );
        let sheet = sprites::load(&mut archives, &[&shell], &[], front_end, report, |_, _| {
            Vec::new()
        });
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
        let root = archives
            .read_name(front_end.root)
            .ok()
            .and_then(|bytes| oag_ui::xml::expand(&bytes).ok());
        let legend = screens::read_nav_legend(root.as_deref(), &shell.globals, &strings);
        let definition = n3ds_drive::menu::tree(support, &strings, title)?;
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
        let board = match read_pulse(
            &mut archives,
            &strings,
            scales,
            [space.size.0, space.size.1],
            &globals,
        ) {
            Ok(screens) => Some(results::Screens {
                results: screens.results,
                menu: screens.menu,
            }),
            Err(error) => {
                report.push(format!("no end-of-race screens: {error:#}"));
                None
            }
        };
        let (body, body_role) = fonts::face_atlas_slot(menu_skin, &font, title_font.clone());
        let (third, title_role) = fonts::third_atlas_slot(menu_skin, title_font, buttons_font);
        let mut atlases = [Some(menu_font.unwrap_or(font)), body, third];
        let mut faces: [Vec<Band>; 3] = Default::default();
        for (into, atlas) in faces.iter_mut().zip(&atlases) {
            if let Some(atlas) = atlas {
                *into = glyph_bands(atlas)?;
            }
        }
        // The bands hold the pixels now; the layout only reads the glyphs' sizes.
        for atlas in atlases.iter_mut().flatten() {
            atlas.coverage = Vec::new();
            atlas.luma = Vec::new();
        }
        let placed = sheet.entries().to_vec();
        let sheet = sheet_bands(&sheet)?;
        let mut offer = Offer::parse(&n3ds_drive::disc_offer::choices(source)?)?;
        // The official mods' weapon values, as the converter writes them for this folder.
        match std::fs::read_to_string(tuning::FILE) {
            Ok(mods) => offer.tuning = Tuning::parse(&mods)?,
            Err(_) => report.push(format!(
                "no {}: the disc's own weapon numbers",
                tuning::FILE
            )),
        }
        report.push(format!(
            "weapon values from the mods: {}",
            offer.tuning.0.len()
        ));
        let settings = Settings::kept();
        let pick = picked(&offer, &settings);
        let menu = front_menu(&definition, &offer, &pick, &settings, &strings);
        Ok(Self {
            sheet,
            atlases,
            faces,
            body_role,
            title_role,
            frame,
            skin,
            pens: fonts::pens_of(menu_skin),
            menu,
            definition,
            strings,
            support: support.into(),
            placed,
            board,
            offer,
            pick,
            settings,
            note: None,
            legend,
            screen: Screen::default(),
        })
    }

    /// Back on the first page, the picks as they were left, as the desktop returns from a race.
    pub fn home(&mut self) {
        self.note = None;
        self.menu = front_menu(
            &self.definition,
            &self.offer,
            &self.pick,
            &self.settings,
            &self.strings,
        );
    }

    /// The disc's pause screen for a race in `mode`.
    pub fn pause_menu(&self, mode: &str) -> Result<Menu, String> {
        let title = oag_pulse::TITLE;
        let tree = n3ds_drive::menu::pause_tree(&self.support, &self.strings, title, mode)?;
        let mut menu = Menu::new(tree);
        menu.set_pause_screen(true);
        menu.settle();
        Ok(menu)
    }

    /// A line drawn over the page until the next press.
    pub fn say(&mut self, note: String) {
        self.note = Some(note);
    }

    /// One frame's presses; `Some` when START is taken, the picks kept on the card.
    pub fn update(&mut self, input: &mut Input) -> Option<(Choice, Power)> {
        self.skin.tick_pulse(1.0 / 60.0);
        for event in self.menu.update(input) {
            self.note = None;
            match event {
                MenuEvent::Changed {
                    setting,
                    value: Value::Text(value),
                } => match setting.as_str() {
                    "race.mode" => {
                        self.pick.mode = value;
                        supply_drivers(&mut self.menu, &self.offer, &self.pick);
                    }
                    "race.class" => {
                        self.pick.class = value;
                        supply_drivers(&mut self.menu, &self.offer, &self.pick);
                    }
                    "race.kill_target" => self.pick.kills = value,
                    "ai.driver" => self.pick.driver = value,
                    "ai.difficulty" => self.pick.difficulty = value,
                    "race.team" => self.pick.team = value,
                    "race.weapons" => self.pick.weapons = value,
                    "race.track" => self.pick.circuit = value,
                    "power.mode" => self.settings.set_power(if value == Power::Battery.short() {
                        Power::Battery
                    } else {
                        Power::Performance
                    }),
                    _ => {}
                },
                MenuEvent::Fired(_) | MenuEvent::Launch(_) => {
                    self.keep();
                    return Some((self.pick.choice(&self.offer), self.settings.power()));
                }
                _ => {}
            }
        }
        None
    }

    fn keep(&mut self) {
        let pick = &self.pick;
        let race = &mut self.settings.race;
        race.mode.clone_from(&pick.mode);
        race.class = pick.class.to_lowercase();
        race.team.clone_from(&pick.team);
        race.track.clone_from(&pick.circuit);
        race.kill_target.clone_from(&pick.kills);
        race.weapons.clone_from(&pick.weapons);
        self.settings.ai.driver.clone_from(&pick.driver);
        self.settings.ai.difficulty.clone_from(&pick.difficulty);
        let power = self.settings.power();
        self.settings.set_power(power);
        self.settings.keep();
    }

    /// The pages' bytes on the GE's side.
    pub fn bytes(&self) -> usize {
        self.sheet
            .iter()
            .chain(self.faces.iter().flatten())
            .map(|band| band.picture.bytes())
            .sum()
    }

    /// Draws the page into the frame being built.
    #[inline(never)]
    pub fn draw(&mut self) {
        let rows = visible(&self.skin, &self.frame, &self.menu);
        self.menu.set_visible_rows(rows);
        let mut list = self.list(&self.menu, &self.frame, false);
        if let Some(note) = &self.note {
            list.push(Draw::Text {
                x: 240.0,
                y: 222.0,
                scale: 1.0,
                color: [1.0; 4],
                border: None,
                wrap_width: None,
                align: Align::Centre,
                text: note.clone(),
            });
        }
        self.paint(&list);
    }

    /// Draws `menu`, a pause screen, over the race in the frame being built.
    #[inline(never)]
    pub fn draw_pause(&mut self, menu: &mut Menu) {
        self.skin.tick_pulse(1.0 / 60.0);
        let (wide, high) = self.skin.space().size;
        let frame = self.frame.without_footer(high);
        menu.set_visible_rows(visible(&self.skin, &frame, menu));
        let scrim = oag_pulse::TITLE
            .pause_menu
            .map(|pause| oag_ui::screen::argb_to_rgba(pause.scrim_argb));
        let mut list: Vec<Draw> = scrim
            .map(|color| Draw::Fill {
                rect: [0.0, 0.0, wide, high],
                color,
            })
            .into_iter()
            .collect();
        list.extend(self.list(menu, &frame, true));
        self.paint(&list);
    }

    pub fn has_results(&self) -> bool {
        self.board.is_some()
    }

    /// Draws `board`, a finished race's screen, over the race in the frame being built.
    #[inline(never)]
    pub fn draw_board(&mut self, board: &results::Board) {
        let Some(screens) = &self.board else {
            return;
        };
        // The whole frame, footer strips and `Confirm` included, as the desktop's.
        let list = board.list(screens, &self.skin, &self.frame, &self.strings, &|src| {
            self.placed
                .iter()
                .find(|(name, _)| name == src)
                .map(|(_, placed)| *placed)
        });
        self.paint(&list);
    }

    /// `menu` as the desktop lists it, with the footer's prompts.
    fn list(&self, menu: &Menu, frame: &Frame, race_behind: bool) -> Vec<Draw> {
        let Some(rows) = self.atlases[ROWS].as_ref() else {
            return Vec::new();
        };
        let pens = self.pens;
        let measure = |text: &str| oag_ui::font::run_width(rows, text, 1.0, pens);
        let mut list = draw_list(
            menu,
            &self.skin,
            &|_| Vec::new(),
            &measure,
            None,
            frame,
            race_behind,
        )
        .flatten();
        if let Some(legend) = &self.legend {
            let scales = FaceScales {
                small_role: self.skin.small_font(),
                ..FaceScales::default()
            };
            list.extend(legend.draw_gated(&scales, menu.depth() > 1));
        }
        list
    }

    fn paint(&mut self, list: &[Draw]) {
        let Some(rows) = self.atlases[ROWS].as_ref() else {
            return;
        };
        let none = Substitution::none();
        let faces = Faces {
            atlas: rows,
            face_atlas: self.atlases[BODY].as_ref(),
            face_role: self.body_role,
            buttons_atlas: self.atlases[TITLE].as_ref(),
            buttons_role: self.title_role,
            substitution: &none,
            hud: HudStretch::default(),
        };
        self.screen.clear();
        self.screen.set(list, &faces, 0);
        self.submit();
    }

    fn submit(&self) {
        let (wide, high) = self.skin.space().size;
        let scale = (gu::WIDTH as f32 / wide).min(gu::HEIGHT as f32 / high);
        let offset = [
            (gu::WIDTH as f32 - wide * scale) / 2.0,
            (gu::HEIGHT as f32 - high * scale) / 2.0,
        ];
        let vertices = &self.screen.triangles.vertices;
        let count = vertices.len();
        // SAFETY: state calls inside an open list, whose memory the corners are written to,
        // as many as are drawn; the pages were written back.
        unsafe {
            sys::sceGuDisable(GuState::DepthTest);
            sys::sceGuDisable(GuState::CullFace);
            sys::sceGuDisable(GuState::AlphaTest);
            sys::sceGuEnable(GuState::Blend);
            sys::sceGuEnable(GuState::Texture2D);
            if count > 0 {
                let block = sys::sceGuGetMemory((count * size_of::<Corner>()) as i32);
                let corners = block.cast::<Corner>();
                let mut written = 0;
                let mut state = None;
                for run in &self.screen.triangles.runs {
                    // Neighbouring triangles of one band, window and colour are one draw.
                    let mut open: Option<(Key<'_>, usize)> = None;
                    for triangle in vertices[run.vertices.clone()].chunks_exact(3) {
                        let Some(key) = self.key(run.texture, run.additive, triangle) else {
                            continue;
                        };
                        for v in triangle {
                            let sheet = run.texture == Texture::Sheet;
                            corners.add(written).write(Corner {
                                uv: [v.uv[0] - key.from as f32, v.uv[1] - key.top],
                                color: painter::packed(if sheet {
                                    v.color
                                } else {
                                    [v.border[0], v.border[1], v.border[2], v.color[3]]
                                }),
                                at: [
                                    offset[0] + v.at[0] * scale,
                                    offset[1] + v.at[1] * scale,
                                    0.0,
                                ],
                            });
                            written += 1;
                        }
                        match &mut open {
                            Some((last, many)) if last.same(&key) => *many += 3,
                            _ => {
                                if let Some((last, many)) = open.replace((key, 3)) {
                                    last.draw(&mut state, corners.add(written - 3 - many), many);
                                }
                            }
                        }
                    }
                    if let Some((last, many)) = open {
                        last.draw(&mut state, corners.add(written - many), many);
                    }
                }
            }
            sys::sceGuEnable(GuState::DepthTest);
        }
    }

    /// How a triangle of a run is read: `None` for a face this disc did not give.
    fn key(&self, texture: Texture, additive: bool, triangle: &[Vertex]) -> Option<Key<'_>> {
        let bands = match texture {
            Texture::Sheet => &self.sheet,
            Texture::Atlas => &self.faces[ROWS],
            Texture::Face => &self.faces[BODY],
            Texture::Buttons => &self.faces[TITLE],
        };
        // The last band that starts above the triangle holds all of it.
        let highest = triangle.iter().map(|v| v.uv[1]).fold(f32::MAX, f32::min);
        let at = bands.iter().rposition(|band| band.top <= highest + 0.5);
        let band = bands.get(at.unwrap_or(0))?;
        let page = &band.picture;
        // A glyph's first corner is its left one, so past the line it is all past it.
        let second = page.wide() > painter::MOST && triangle[0].uv[0] > painter::MOST as f32;
        Some(Key {
            page,
            top: band.top,
            from: if second { painter::MOST } else { 0 },
            additive,
            body: (texture != Texture::Sheet).then_some(triangle[0].color),
        })
    }
}

/// Triangles that one set of the GE's texture state draws.
struct Key<'a> {
    page: &'a Picture,
    top: f32,
    from: usize,
    additive: bool,
    body: Option<[f32; 4]>,
}

impl Key<'_> {
    fn same(&self, other: &Self) -> bool {
        core::ptr::eq(self.page, other.page)
            && self.from == other.from
            && self.additive == other.additive
            && self.body == other.body
    }

    /// # Safety
    ///
    /// Inside an open list, whose memory `vertices` are.
    unsafe fn draw(&self, state: &mut painter::State, vertices: *const Corner, count: usize) {
        // SAFETY: the caller's.
        unsafe {
            painter::submit(
                self.page,
                self.from,
                self.additive,
                self.body,
                state,
                vertices,
                count,
            );
        }
    }
}

/// What the card says was picked last, where the disc still offers it.
fn picked(offer: &Offer, settings: &Settings) -> Pick {
    let kept = |items: &[Item], wanted: &str, or: String| {
        items
            .iter()
            .find(|item| item.id.eq_ignore_ascii_case(wanted))
            .map_or(or, |item| item.id.clone())
    };
    let first = offer.first();
    let race = &settings.race;
    let mode = offer
        .modes
        .iter()
        .find(|mode| mode.name() == race.mode)
        .map_or_else(|| first.mode.clone(), |mode| mode.name().into());
    let weapons = if race.weapons.is_empty() {
        "On"
    } else {
        &race.weapons
    };
    Pick {
        mode,
        kills: kept(&offer.kills, &race.kill_target, first.kills.clone()),
        circuit: kept(&offer.circuits, &race.track, first.circuit.clone()),
        team: kept(&offer.teams, &race.team, first.team.clone()),
        class: kept(&offer.classes, &race.class, first.class.clone()),
        weapons: kept(&offer.weapons, weapons, first.weapons.clone()),
        driver: settings.ai.driver.clone(),
        difficulty: settings.ai.difficulty.clone(),
    }
}

/// The AI DRIVER row's values, which follow the mode and the class.
fn supply_drivers(menu: &mut Menu, offer: &Offer, pick: &Pick) {
    menu.supply(
        ValueSource::AiDrivers,
        &oag_raceplay::ai_driver::driver_choices(offer.title(), pick.mode(), &pick.class),
    );
}

/// The rows' values and picks.
fn supply(menu: &mut Menu, offer: &Offer, pick: &Pick, strings: &StringTable) {
    let rows = |items: &[Item]| -> Vec<Row> {
        items
            .iter()
            .map(|item| Row::labelled(&item.id, item.label.clone()))
            .collect()
    };
    menu.supply(
        ValueSource::RaceModes,
        &oag_ui::menu::mode_choices(strings, &offer.modes),
    );
    menu.supply(ValueSource::KillTargets, &rows(&offer.kills));
    menu.supply(ValueSource::SpeedClasses, &rows(&offer.classes));
    menu.supply(ValueSource::Weapons, &rows(&offer.weapons));
    menu.supply(ValueSource::Teams, &rows(&offer.teams));
    menu.supply(ValueSource::Tracks, &rows(&offer.circuits));
    supply_drivers(menu, offer, pick);
    for (setting, value) in [
        ("race.mode", &pick.mode),
        ("race.kill_target", &pick.kills),
        ("race.class", &pick.class),
        ("race.weapons", &pick.weapons),
        ("race.team", &pick.team),
        ("race.track", &pick.circuit),
        ("ai.driver", &pick.driver),
        ("ai.difficulty", &pick.difficulty),
    ] {
        menu.seed(setting, &Value::Text(value.clone()));
    }
}

/// A glyph page in bands of equal height, each sharing [`OVERLAP`] rows with the one before.
fn glyph_bands(atlas: &Atlas) -> Result<Vec<Band>, String> {
    let most = painter::MOST as u32;
    let mut bands = Vec::new();
    let mut top = 0;
    loop {
        let end = atlas.height.min(top + most);
        let picture = painter::glyphs(atlas, top..end)
            .ok_or_else(|| format!("a glyph page {} wide does not fit", atlas.width))?;
        bands.push(Band {
            top: top as f32,
            picture,
        });
        if end == atlas.height {
            return Ok(bands);
        }
        top += most - OVERLAP;
    }
}

/// The sheet cut into bands no higher than the GE reads, each cut between two pictures.
fn sheet_bands(sheet: &oag_hud::sprite::Sheet) -> Result<Vec<Band>, String> {
    let mut rows: Vec<(u32, u32)> = sheet
        .entries()
        .iter()
        .map(|(_, placed)| (placed.y, placed.y + placed.height))
        .collect();
    rows.sort_unstable();
    let mut cuts = alloc::vec![0];
    for (from, to) in rows {
        let top = *cuts.last().unwrap_or(&0);
        if to - top > painter::MOST as u32 && from > top {
            cuts.push(from);
        }
    }
    let mut ends: Vec<u32> = cuts[1..].to_vec();
    ends.push(sheet.height);
    let mut bands = Vec::new();
    for (&top, end) in cuts.iter().zip(ends) {
        let first = (top * sheet.width) as usize;
        let picture = painter::picture(
            sheet.width,
            end - top,
            TexturePixelFormat::Psm8888,
            4,
            |at| {
                let p = &sheet.rgba[(first + at) * 4..][..4];
                [p[0], p[1], p[2], p[3]]
            },
        )
        .ok_or_else(|| format!("a menu picture of {} rows does not fit", end - top))?;
        bands.push(Band {
            top: top as f32,
            picture,
        });
    }
    Ok(bands)
}
