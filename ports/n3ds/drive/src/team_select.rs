//! Pulse's `Team Selection` on a console, drawn by `oag_ui_screens::picker` and filled by
//! `oag_raceplay::ship_select`, as the desktop's is. The host opens it over whatever it came
//! from and takes the picked team.
//!
//! [`ForCell`] is the page between a confirmed campaign cell and its race.
//!
//! A team whose screen authors no turning ship (Wipeout Pure's) authors a still of it with its
//! stat bars. Those are read once the cursor rests, each still a texture of its own in rows
//! below the sheet's last ([`TeamSelect::cards`]), and the team's description is typed along
//! the footer.
//!
//! The livery row is the shared one less what the port's data does not hold: `Classic`, the
//! paints and hulls the team has open, and a mode's own fixed craft or paint as its label.

use oag_core::buttons::Input;
use oag_core::math::Mat4;
use oag_display::space::Space;
use oag_race::Mode;
use oag_raceplay::campaign::unlock::{gates_variants, model_gate::ModelGate};
use oag_raceplay::front::Item;
use oag_raceplay::ship_select::livery_row::hull_of;
use oag_raceplay::ship_select::page::{Offered, Page};
use oag_records::Store;
use oag_tables::race_campaign::{Cell, Difficulty};
use oag_title::Title;
use oag_ui::frontend::{Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui_screens::campaign::footer::{
    NavigationLegend, Prompts, TickerLayout, description_draws,
};
use oag_ui_screens::picker::slideshow::{
    CARD_FADE_SECONDS, STEP_FADE_SECONDS, Slideshow, fade_draw,
};
use oag_ui_screens::picker::{Event, Kind, Layout, Picker, draw_list};
use oag_ui_screens::shell::selection::{read_selection, selection_layout};

use crate::campaign::Look;
use crate::field::painted_file;
use crate::track_select::{Card, cards_below};

/// Seconds the cursor rests on a paint before a port reads it.
const REST_SECONDS: f32 = 0.2;

/// What a frame's presses asked for.
pub enum Outcome {
    Stay,
    Back,
    /// A team was confirmed.
    Picked(Chosen),
}

/// The team the cursor is on, and what its livery row says of the craft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub team: String,
    /// The row's value: an alternate hull's stem, a paint's name, empty for `Classic`; `None`
    /// where the row holds no pick, which leaves the one there was.
    pub livery: Option<String>,
}

/// What the page opens with.
pub struct Opening<'a> {
    /// The source the race is read off.
    pub source: &'a str,
    pub title: &'static Title,
    pub layout: &'a crate::shell::Layout,
    pub strings: &'a StringTable,
    pub records: &'a Store,
    /// The teams the port offers, the RACE page's, in its order.
    pub teams: &'a [Item],
    pub mode: Mode,
    /// The team the page opens on.
    pub selected: &'a str,
    /// What the page's row opens on, a value of [`Chosen::livery`]; one the row does not
    /// offer opens on `Classic`.
    pub livery: &'a str,
    /// The alternate hulls a team may fly ([`crate::variants::Variants::hulls`]).
    pub hulls_of: &'a dyn Fn(&str) -> Vec<String>,
    /// The paints a team's row offers ([`crate::variants::Variants::skins`]).
    pub skins_of: &'a dyn Fn(&str) -> Vec<String>,
}

/// The file name a port's converted front-end hull goes by, from its disc entry.
#[must_use]
pub fn hull_pack(entry: &str) -> String {
    let lower = entry.to_ascii_lowercase();
    let short = lower.strip_prefix(r"data\ships\").unwrap_or(&lower);
    let short = short.strip_suffix(".vex").unwrap_or(short);
    format!("fe-{}", short.replace('\\', "-"))
}

pub struct TeamSelect {
    picker: Picker,
    layout: Layout,
    sprites: oag_hud::sprite::Sheet,
    nav_legend: Option<NavigationLegend>,
    ticker: Option<TickerLayout>,
    craft: CraftSource,
    /// Seconds since the cursor last moved.
    rested: f32,
    /// Whether this title's screens show a still and type a description; `None` until the
    /// first team's screen is read.
    pictured: Option<bool>,
    /// The team [`Self::load`] last read, with its screen's chain.
    shown: Option<(usize, Option<Slideshow>)>,
    cards: Vec<(String, Card)>,
}

/// What the turning ship of the selected team is read from.
struct CraftSource {
    title: &'static Title,
    mode: Mode,
    globals: Vec<(String, String)>,
    locations: Vec<(String, String)>,
    /// Each team's declared paints, `(name, archive entry)`.
    skins: Vec<(String, Vec<(String, String)>)>,
}

/// The selected team's front-end hull, the race hull its airbrake hinges come from, and the
/// screen's own camera and pose.
pub struct Craft {
    /// The name of the model a port converts this hull to ([`hull_pack`]).
    pub pack: String,
    pub entry: String,
    pub race_entry: Option<String>,
    /// The paint over it, as its archive entry. [`Self::pack`] names the painted model.
    pub skin: Option<String>,
    pub view_projection: Mat4,
    pub place: Mat4,
    /// The game's own eye offsets for it in 3D, `None` for a model at screen depth.
    pub eyes: Option<oag_title::EyeBase>,
}

impl TeamSelect {
    /// # Errors
    ///
    /// The disc's screen or team definitions do not read, or no team is offered.
    pub fn open(opening: &Opening<'_>) -> Result<(Self, Vec<String>), String> {
        let Opening {
            source,
            title,
            layout,
            strings,
            records,
            teams,
            mode,
            selected,
            livery,
            hulls_of,
            skins_of,
        } = *opening;
        let mut report = Vec::new();
        let base = crate::shell::menu_sheet(source, title, &mut report)?;
        let mut archives =
            oag_assets::Archives::open(source, title).map_err(|e| format!("the disc: {e}"))?;
        let globals: Vec<(&str, &str)> = layout
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let race_box = title
            .front_end
            .and_then(|front_end| front_end.race_box)
            .ok_or("the title authors no race box")?;
        let race_box = archives
            .read_name(race_box)
            .map_err(|e| format!("Team Selection: {race_box}: {e}"))?;
        let screen = selection_layout(
            Kind::Ship,
            &race_box,
            title,
            strings,
            // The desktop's: `default` text in the `Default` face, which the menu loads.
            oag_ui_screens::picker::FaceScales {
                native_default: true,
                ..layout.faces
            },
            layout.grid,
            &globals,
        )
        .and_then(|layout| read_selection(&mut archives, title, layout, strings, &base, &globals))
        .map_err(|e| format!("Team Selection: {e:#}"))?;
        let documents =
            oag_raceplay::catalogue::documents(&mut archives, &[title.plugin_definition]);
        let details = oag_raceplay::catalogue::all_teams(&documents);
        report.extend(screen.report);
        let gate = ModelGate::read(title, &mut archives);
        let page = Page {
            title,
            layout: &screen.layout,
            details: &details,
            strings,
            records,
            gate: &gate,
            mode,
            shows_loyalty: gates_variants(title),
        };
        // A mode's own craft or paint is flown, so its fixed label is true; of the other rows
        // only what the port holds is offered.
        let fixed = matches!(mode, Mode::Zone | Mode::Detonator)
            || oag_raceplay::mode_forces_skin(title.race, mode);
        let has_hulls = title.race.hull_variants.is_some();
        let rows: Vec<_> = teams
            .iter()
            .filter_map(|team| {
                let (hulls, skins) = (hulls_of(&team.id), skins_of(&team.id));
                let keeps = |id: &str| {
                    fixed
                        || (has_hulls && id.is_empty())
                        || hulls.iter().chain(&skins).any(|offered| offered == id)
                };
                let offered = Offered {
                    keeps: &keeps,
                    bare: true,
                    own_craft: false,
                };
                page.row(&team.id, &team.label, &[], &offered)
            })
            .map(|row| (row.entry, row.help, row.description))
            .collect();
        if rows.is_empty() {
            return Err("Team Selection offers no team".into());
        }
        let mut picker = page.picker(rows, selected, livery, &|_| Vec::new());
        picker.set_help_available(screen.layout.help.is_some());
        // Pure lists nine teams and scrolls the rest (`docs/ui/selection-screens.md`).
        picker.fit(&screen.layout);
        // Neither console has a music playlist to open.
        picker.hide_playlist_prompt();
        Ok((
            Self {
                picker,
                layout: screen.layout,
                sprites: screen.sprites,
                nav_legend: screen.nav_legend,
                ticker: screen.ticker,
                pictured: None,
                shown: None,
                cards: Vec::new(),
                craft: CraftSource {
                    title,
                    mode,
                    globals: layout.globals.clone(),
                    locations: details
                        .iter()
                        .map(|team| (team.id.clone(), team.location.clone()))
                        .collect(),
                    skins: details
                        .iter()
                        .map(|team| {
                            let skins = team
                                .skins
                                .iter()
                                .map(|skin| (skin.name.clone(), skin.location.clone()));
                            (team.id.clone(), skins.collect())
                        })
                        .collect(),
                },
                rested: REST_SECONDS,
            },
            report,
        ))
    }

    /// One frame's presses.
    pub fn update(&mut self, input: &mut Input) -> Outcome {
        self.picker.tick(crate::TICK_SECONDS);
        self.rested += crate::TICK_SECONDS;
        for event in self.picker.update(input) {
            match event {
                Event::Back => return Outcome::Back,
                Event::Confirmed => {
                    if let Some(chosen) = self.chosen() {
                        return Outcome::Picked(chosen);
                    }
                }
                Event::Moved | Event::VariantChanged => self.rested = 0.0,
                Event::Help => {}
            }
        }
        Outcome::Stay
    }

    /// Whether the cursor has rested on a team whose still is not read.
    #[must_use]
    pub fn wants_load(&self) -> bool {
        self.pictured != Some(false)
            && self.rested >= REST_SECONDS
            && self
                .shown
                .as_ref()
                .is_none_or(|(index, _)| *index != self.picker.index())
    }

    /// Whether the stills shown are another team's than the one under the cursor.
    #[must_use]
    pub fn outdated(&self) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|(index, _)| *index != self.picker.index())
    }

    /// Lets go of the stills shown. A port whose graphics chip reads them frees its copies
    /// first and then calls this.
    pub fn drop_cards(&mut self) {
        self.shown = None;
        self.cards.clear();
    }

    /// Counts the team under the cursor as shown with nothing, for a port whose disc did not
    /// open: it asks again when the cursor moves, not on every picture.
    pub fn give_up(&mut self) {
        self.drop_cards();
        self.shown = Some((self.picker.index(), None));
    }

    /// Reads the selected team's screen and its stills, and returns the loader's lines. A
    /// screen with a turning ship reads nothing further and is not asked again.
    pub fn load(
        &mut self,
        archives: &mut oag_assets::Archives,
        strings: &StringTable,
    ) -> Vec<String> {
        self.load_at(self.picker.index(), archives, strings)
    }

    fn load_at(
        &mut self,
        index: usize,
        archives: &mut oag_assets::Archives,
        strings: &StringTable,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        self.drop_cards();
        let Some(team) = self
            .picker
            .entries()
            .get(index)
            .map(|entry| entry.id.as_str())
        else {
            return lines;
        };
        let Some((_, location)) = self.craft.locations.iter().find(|(id, _)| id == team) else {
            self.shown = Some((index, None));
            return lines;
        };
        let globals: Vec<(&str, &str)> = self
            .craft
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let chain =
            oag_raceplay::ship_select::show::chain(archives, location, false, &globals, strings);
        let show = match chain {
            Ok(show) => show,
            Err(error) => {
                lines.push(format!("{error:#}"));
                self.shown = Some((index, None));
                return lines;
            }
        };
        let pictured = show.model.is_none();
        self.pictured = Some(pictured);
        if !pictured {
            return lines;
        }
        let stills =
            oag_raceplay::ship_select::show::read_stills(archives, show.sources(), &mut lines);
        self.cards = cards_below(stills, self.sprites.height, &mut lines);
        self.shown = Some((index, Some(show)));
        lines
    }

    /// Reads every team listed, as a converter recording the page's files does, and returns
    /// the loader's lines.
    pub fn load_every(
        &mut self,
        archives: &mut oag_assets::Archives,
        strings: &StringTable,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        for index in 0..self.picker.entries().len() {
            lines.extend(self.load_at(index, archives, strings));
        }
        self.drop_cards();
        lines
    }

    /// The selected team's stills, once [`Self::load`] read them.
    #[must_use]
    pub fn cards(&self) -> &[(String, Card)] {
        &self.cards
    }

    /// The selected team's id.
    #[must_use]
    pub fn selected(&self) -> Option<&str> {
        self.picker.selected().map(|entry| entry.id.as_str())
    }

    /// The selected team with what its row says.
    #[must_use]
    pub fn chosen(&self) -> Option<Chosen> {
        Some(Chosen {
            team: self.selected()?.to_string(),
            livery: (!self.picker.fixed_livery()).then(|| self.livery().to_string()),
        })
    }

    /// The row's value on the selected team, a fixed one too.
    #[must_use]
    pub fn livery(&self) -> &str {
        self.picker.variant().map_or("", |(id, _)| id)
    }

    /// The archive entry of the paint `team` wears with the row on `livery`.
    fn paint_of(&self, team: &str, livery: &str) -> Option<&str> {
        let (_, skins) = self.craft.skins.iter().find(|(id, _)| id == team)?;
        skins
            .iter()
            .find(|(name, _)| name == livery)
            .map(|(_, entry)| entry.as_str())
    }

    /// Whether the cursor has just moved onto a painted craft: a port keeps the model it shows
    /// until the cursor rests.
    #[must_use]
    pub fn settling(&self) -> bool {
        self.rested < REST_SECONDS
            && self
                .selected()
                .is_some_and(|team| self.paint_of(team, self.livery()).is_some())
    }

    /// Whether `Ship Help` covers the page, the ship with it.
    #[must_use]
    pub fn help_open(&self) -> bool {
        self.picker.help_open()
    }

    /// The selected team's turning ship, [`Self::craft_of`].
    ///
    /// # Errors
    ///
    /// The team's `screen.xml` does not read.
    pub fn craft(
        &self,
        archives: &mut oag_assets::Archives,
        strings: &StringTable,
        space: Space,
    ) -> Result<Option<Craft>, String> {
        match self.selected() {
            Some(team) => self.craft_of(team, self.livery(), archives, strings, space),
            None => Ok(None),
        }
    }

    /// `team`'s turning ship with the row on `livery`, `None` where its screen authors no
    /// `<Mode3D>`.
    ///
    /// # Errors
    ///
    /// The team's `screen.xml` does not read.
    pub fn craft_of(
        &self,
        team: &str,
        livery: &str,
        archives: &mut oag_assets::Archives,
        strings: &StringTable,
        space: Space,
    ) -> Result<Option<Craft>, String> {
        // A page of stills has no ship to read, and its screen is not opened again to say so.
        if self.pictured == Some(true) {
            return Ok(None);
        }
        let source = &self.craft;
        let Some((_, location)) = source.locations.iter().find(|(id, _)| id == team) else {
            return Ok(None);
        };
        let globals: Vec<(&str, &str)> = source
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let mut report = Vec::new();
        let (show, _) = oag_raceplay::ship_select::show::slideshow(
            archives,
            location,
            false,
            &globals,
            strings,
            &mut report,
        )
        .map_err(|e| format!("{e:#}"))?;
        let Some(model) = show.model else {
            return Ok(None);
        };
        let model = oag_raceplay::ship_select::show::placed_mode3d(&model, Kind::Ship, space);
        let Some((view_projection, place)) =
            oag_raceplay::ship_select::show::mode3d_view_projection(&model, space)
        else {
            return Ok(None);
        };
        let ships = source.title.race.ships_for(team);
        // A mode's own craft is flown whatever hull is picked.
        let own = ships.own_craft(source.mode == Mode::Zone, source.mode == Mode::Detonator);
        let variant = hull_of(source.title, livery).filter(|_| own.is_none());
        let skin = self
            .paint_of(team, livery)
            .filter(|_| own.is_none())
            .map(str::to_string);
        let preview = variant
            .map(|stem| (format!(r"{location}\{stem}_FE.vex"), stem))
            .filter(|(entry, _)| archives.locate(entry).is_some());
        let (entry, race_entry) = match preview {
            Some((entry, stem)) => (entry, Some(ships.hull_entry_name(team, None, Some(stem)))),
            None => (
                oag_raceplay::ship_select::hull::ship_entry(source.title, location, source.mode),
                oag_raceplay::ship_select::hull::race_hull_entry(source.title, team, source.mode)
                    .map(|hull| hull.entry),
            ),
        };
        let pack = match &skin {
            Some(skin) => painted_file(&hull_pack(&entry), skin),
            None => hull_pack(&entry),
        };
        Ok(Some(Craft {
            pack,
            entry,
            race_entry,
            skin,
            view_projection,
            place,
            eyes: source.title.looks.stereo.and_then(|law| law.craft),
        }))
    }

    /// How many liveries the selected team's row holds: none shows no cycler.
    #[must_use]
    pub fn liveries(&self) -> usize {
        self.picker.variants().len()
    }

    /// The menu's sheet with the screen's own pictures, for the port to upload.
    #[must_use]
    pub fn sheet(&self) -> &oag_hud::sprite::Sheet {
        &self.sprites
    }

    /// The page as it stands. `placed` finds a picture on [`Self::sheet`] (the stills of
    /// [`Self::cards`] are found here), `measure` is the text's ink width and `help` what `Ship Help`'s overlay is set in: the rows' face, the
    /// third slot's (the `small` face, as the desktop sets it) and the pen.
    #[must_use]
    pub fn draw(
        &self,
        look: &Look<'_>,
        placed: &dyn Fn(&str) -> Option<Placed>,
        measure: &dyn Fn(&str) -> f32,
        help: HelpFaces<'_>,
    ) -> Vec<Draw> {
        let pictured = |src: &str| {
            self.cards
                .iter()
                .find(|(name, _)| name == src)
                .map(|(_, card)| card.placed)
                .or_else(|| placed(src))
        };
        let mut layers = draw_list(
            &self.picker,
            &self.layout,
            look.skin,
            look.frame,
            None,
            false,
            &pictured,
            measure,
        );
        if !self.outdated()
            && let Some((_, Some(show))) = &self.shown
        {
            let seconds = self.picker.since_selection();
            let alpha = (seconds / CARD_FADE_SECONDS).clamp(0.0, 1.0)
                * self.picker.entry_alpha(self.picker.index());
            layers.body.extend(
                show.draws_fading(seconds, STEP_FADE_SECONDS, &pictured)
                    .into_iter()
                    .map(|draw| fade_draw(draw, alpha)),
            );
        }
        layers
            .body
            .extend(help_layer(&self.picker, &self.layout, &pictured, help));
        let mut list = layers.flatten();
        if self.pictured == Some(true)
            && let (Some(ticker), Some(line)) = (&self.ticker, self.picker.description())
        {
            let (rows, small, pens) = help;
            let measure = oag_ui_screens::shell::fonts::description_ink(rows, small, pens);
            list.extend(description_draws(
                ticker,
                line,
                Some(self.picker.since_selection()),
                &measure,
            ));
        }
        if let Some(legend) = &self.nav_legend {
            let shown = Prompts::of(self.layout.screen.navigation_buttons, Prompts::back(true));
            list.extend(legend.draw_prompts(&self.layout.faces, shown));
        }
        list.retain(|draw| {
            !matches!(
                draw,
                Draw::GlowStamp { .. } | Draw::GlowText { .. } | Draw::GlowTexel
            )
        });
        list
    }
}

/// A confirmed campaign cell waiting on its team.
pub struct ForCell {
    page: TeamSelect,
    cell: Box<Cell>,
    difficulty: Difficulty,
}

/// What [`ForCell::update`] asked for.
pub enum CellOutcome {
    Stay,
    /// Back off the page, with what the cursor was on: the desktop goes to `Grid Selection`
    /// and keeps it on the RACE page.
    Back(Chosen),
    Race {
        cell: Box<Cell>,
        difficulty: Difficulty,
        chosen: Chosen,
    },
}

impl ForCell {
    #[must_use]
    pub fn new(page: TeamSelect, cell: Box<Cell>, difficulty: Difficulty) -> Self {
        Self {
            page,
            cell,
            difficulty,
        }
    }

    #[must_use]
    pub fn page(&self) -> &TeamSelect {
        &self.page
    }

    /// The page, for the port to read its stills into.
    pub fn page_mut(&mut self) -> &mut TeamSelect {
        &mut self.page
    }

    pub fn update(&mut self, input: &mut Input) -> CellOutcome {
        match self.page.update(input) {
            Outcome::Stay => CellOutcome::Stay,
            Outcome::Back => CellOutcome::Back(self.page.chosen().unwrap_or(Chosen {
                team: String::new(),
                livery: None,
            })),
            Outcome::Picked(chosen) => CellOutcome::Race {
                cell: self.cell.clone(),
                difficulty: self.difficulty,
                chosen,
            },
        }
    }
}

/// What the `Help` overlay is set in: the rows' face, the third slot's (the `small` face, as
/// the desktop sets it) and the pen.
pub type HelpFaces<'a> = (
    &'a oag_ui::font::Atlas,
    Option<&'a oag_ui::font::Atlas>,
    oag_ui::font::Pens,
);

/// A selection screen's `Help` over the page, nothing while it is closed.
pub(crate) fn help_layer(
    picker: &Picker,
    layout: &Layout,
    placed: &dyn Fn(&str) -> Option<Placed>,
    help: HelpFaces<'_>,
) -> Vec<Draw> {
    let Some(overlay) = layout.help.as_ref().filter(|_| picker.help_open()) else {
        return Vec::new();
    };
    let small = layout.faces.small_role.zip(help.1);
    let small = small.map(|(role, atlas)| oag_ui_screens::campaign::HelpFace {
        role,
        atlas,
        pens: help.2,
    });
    overlay.draw(placed, help.0, small, picker.help_text())
}
