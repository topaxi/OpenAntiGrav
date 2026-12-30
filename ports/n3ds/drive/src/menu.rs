//! The console's menus: the shared `assets/ui/menu.toml`, less what `menu-support.txt` lists as
//! not served, through `oag_ui::menu`. What the rows offer is what the data folder holds
//! (`choices.txt`, written by the converter).
//!
//! The disc's own menu frame, backdrop and menu face are loaded by `oag-game`, which a port
//! does not link: the page is drawn in the HUD's faces over a dimmed grid until that loader
//! moves (ADR-0133).

use oag_core::buttons::Input;
use oag_raceplay::front::options::{Options, Unwritten};
use oag_raceplay::front::{Circuits, Offer, Pick};
use oag_records::Store;
use oag_ui::font::Atlas;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::{
    Action, Definition, For, Frame, Menu, MenuEvent, Skin, Support, Value, ValueSource, draw_list,
};

use oag_ui_screens::licences::{Labels, Reader};
use oag_ui_screens::player::Player;
use oag_ui_screens::player::entry::Field;
use oag_ui_screens::prompt::Outcome;
use oag_ui_screens::prompt::hints::ButtonNames;
use oag_ui_screens::records;

use crate::field::Choice;
use crate::licences;
use crate::locks::Locks;
use crate::naming::Naming;
use crate::screens::Overlay;
use crate::team_select::Chosen;
use crate::variants::Variants;

/// The race page's modes this port races, which a Pulse disc with no mods offers. A mode the
/// desktop's page gains fails `the_3ds_races_every_mode_the_page_offers`.
pub const MODES: [oag_race::Mode; 6] = [
    oag_race::Mode::TimeTrial,
    oag_race::Mode::SpeedLap,
    oag_race::Mode::Zone,
    oag_race::Mode::SingleRace,
    oag_race::Mode::Eliminator,
    oag_race::Mode::Head2Head,
];

/// What this console serves of the shared menu.
pub const SUPPORT: &str = include_str!("../menu-support.txt");

/// Gives the DISPLAY page's rows `title`'s own values.
pub fn supply_screen(menu: &mut Menu, title: &oag_title::Title, strings: &StringTable) {
    // The consoles' titles open every skin from the start (`loyalty` 0), so no record is read.
    let styles = oag_ui::menu::hud_style_choices(title, strings, |skin| {
        oag_raceplay::campaign::unlock::hud_skin_unlocked(skin, &Store::default(), title)
    });
    menu.supply(ValueSource::HudStyles, &styles);
}

/// What the 3DS in hand serves: an old one has no ZL or ZR for the TRIGGERS row.
#[must_use]
pub fn support(new_model: bool) -> std::borrow::Cow<'static, str> {
    if new_model {
        return SUPPORT.into();
    }
    let none = "lacks setting:controls.triggers this 3DS has no ZL or ZR\n";
    SUPPORT
        .replace("serves setting:controls.triggers\n", none)
        .into()
}

/// The shared menu as a host that serves `support` shows it, on `title`.
///
/// # Errors
///
/// The list does not read, or the shared tree does not build.
pub fn tree(
    support: &str,
    strings: &StringTable,
    title: &'static oag_title::Title,
) -> Result<Definition, String> {
    // `RACE CAMPAIGN` opens a grid-shaped or a list campaign; a title with neither does not
    // list it.
    let source = if title.campaign.definition_entry.is_none() && title.campaign.list_entry.is_none()
    {
        support.replace(
            "serves action:open_campaign\n",
            "lacks action:open_campaign no screens for this campaign yet\n",
        )
    } else {
        support.to_owned()
    };
    // The console's DYNAMIC HUD is Pulse's own row: a title whose options list none has none.
    let support = if title.hud_art.dynamic_hud.is_none() {
        parsed(&source.replace(
            "serves setting:display.dynamic_hud\n",
            "lacks setting:display.dynamic_hud the title's options list none\n",
        ))?
    } else {
        parsed(&source)?
    };
    let target = For {
        title,
        platform: oag_assets::Platform::Psp,
        updated: false,
    };
    let mut definition =
        Definition::built_in_for(strings, Some(target)).map_err(|e| e.to_string())?;
    definition.adapt_to_host(title, &support);
    definition.rename_campaign_row(title, strings);
    definition.drop_unavailable_hud_style(title);
    definition.drop_unavailable_chase_camera(title);
    definition.relabel_from_disc(strings);
    Ok(definition)
}

/// Takes RACEBOX out of `definition`, a tree built from `support`, where the RACE page would
/// have nothing to start off `offer`.
///
/// # Errors
///
/// The list does not read.
pub fn hide_racebox(
    definition: &mut Definition,
    title: &'static oag_title::Title,
    support: &str,
    offer: &Offer,
) -> Result<(), String> {
    if crate::locks::nothing_to_race(offer) {
        let without = support.replace(
            "serves page:race\n",
            "lacks page:race nothing this profile has opened\n",
        );
        definition.adapt_to_host(title, &parsed(&without)?);
    }
    Ok(())
}

/// Whether RACE's START on a console leads through the disc's Track Select and Team Selection,
/// which is where the circuit and team are then picked: a title whose campaign is a grid.
#[must_use]
pub fn pages_pick_circuit_and_team(title: &oag_title::Title) -> bool {
    title.campaign.definition_entry.is_some()
}

/// Takes TEAM and TRACK off the RACE page of `definition`, a tree built from `support`, where
/// those pages pick them.
///
/// # Errors
///
/// The list does not read.
pub fn drop_picked_rows(
    definition: &mut Definition,
    title: &'static oag_title::Title,
    support: &str,
) -> Result<(), String> {
    if pages_pick_circuit_and_team(title) {
        let without = support
            .replace(
                "serves setting:race.team\n",
                "lacks setting:race.team picked on Team Selection\n",
            )
            .replace(
                "serves setting:race.track\n",
                "lacks setting:race.track picked on Track Select\n",
            );
        definition.adapt_to_host(title, &parsed(&without)?);
    }
    Ok(())
}

/// Makes `definition`, a tree built from `support`, the one a console's menu runs on:
/// without TEAM and TRACK where [`drop_picked_rows`] takes them off (`pages`), and with the
/// LICENCES page's rows. In this order: the list rows go in after the last pass over the
/// support list, which names their template and would drop them.
///
/// # Errors
///
/// The list does not read.
pub fn complete(
    definition: &mut Definition,
    title: &'static oag_title::Title,
    support: &str,
    pages: bool,
) -> Result<(), String> {
    if pages {
        drop_picked_rows(definition, title, support)?;
    }
    licences::expand(definition);
    Ok(())
}

/// [`tree`] with the disc's pause screen for a race in `mode` at its root, holding the rows
/// the port serves, as the desktop opens it over a parked race.
///
/// # Errors
///
/// A title with no pause screen, or a disc that words no way back to the race.
pub fn pause_tree(
    support: &str,
    strings: &StringTable,
    title: &'static oag_title::Title,
    mode: &str,
) -> Result<Definition, String> {
    let pause = title.pause_menu.ok_or("the title has no pause screen")?;
    // GAME OPTIONS opens the console's OPTIONS page less two rows. A new language loads the
    // whole menu again beside the race; the row can return when that load is fast and small.
    // The PSP's power mode is a device setting.
    let support = support
        .replace(
            "serves setting:language\n",
            "lacks setting:language a parked race does not load the menu again\n",
        )
        .replace(
            "serves setting:power.mode\n",
            "lacks setting:power.mode a device setting, taken in the menu\n",
        );
    let mut definition = tree(&support, strings, title)?;
    definition.open_on_pause_screen(pause, mode, strings);
    definition.adapt_to_host(title, &parsed(&support)?);
    let resumes = definition
        .page(oag_ui::menu::PAUSE_PAGE)
        .is_some_and(|page| page.row_with_id("pause_resume").is_some());
    if !resumes {
        return Err("the disc's words for the pause rows did not resolve".into());
    }
    Ok(definition)
}

fn parsed(support: &str) -> Result<Support, String> {
    Support::parse(support).map_err(|e| format!("menu support: {e}"))
}

/// The race `pick` asks for, with the data folder's circuit entry and weapon values.
#[must_use]
pub fn choice(pick: &Pick, offer: &Offer) -> Choice {
    let entry = offer
        .circuits
        .of(pick.mode())
        .iter()
        .find(|c| c.id == pick.circuit)
        .map_or_else(String::new, |c| c.entry.clone());
    let mode = pick.mode();
    Choice {
        mode,
        track: entry,
        team: pick.team.clone(),
        hull: pick.hull.clone(),
        skin: Some(pick.worn.clone()).filter(|skin| !skin.is_empty()),
        class: mode
            .fixed_class()
            .map_or_else(|| pick.class.clone(), |class| class.as_str().to_uppercase()),
        kill_target: pick.kills.parse().ok(),
        weapons: pick.weapons != "Off",
        ai_ours: pick.ai_ours(offer.title()),
        difficulty: oag_ai::Difficulty::from_name(&pick.difficulty).unwrap_or_default(),
        tuning: offer.tuning.clone(),
        language: offer.language.clone(),
        hud_style: None,
        cell: None,
        seed: crate::luck::TEST_SEED,
        roster_seed: None,
    }
}

/// The RECORDS page's rows under `menu`'s own, as the desktop lists them; empty on any other
/// page.
#[must_use]
pub fn records_table(
    menu: &Menu,
    title: &'static oag_title::Title,
    store: &Store,
    strings: &StringTable,
    circuits: &Circuits,
) -> Vec<(String, String)> {
    let classes =
        |_: &str| records::class_choices(oag_raceplay::campaign::unlock::speed_class_names(title));
    records::records_table(menu, title, store, strings, classes, |mode, id| {
        circuits
            .of(mode)
            .iter()
            .find(|circuit| circuit.id == id)
            .map(|circuit| circuit.entry.clone())
    })
    .unwrap_or_default()
}

/// The race a confirmed campaign cell asks for: the cell's circuit, mode, class and laps, on
/// the RACE page's team.
///
/// # Errors
///
/// A cell whose mode or circuit the data folder cannot race.
pub fn cell_choice(
    pick: &Pick,
    offer: &Offer,
    cell: &oag_tables::race_campaign::Cell,
    difficulty: oag_tables::race_campaign::Difficulty,
) -> Result<Choice, String> {
    let ladder = offer
        .title()
        .race
        .speed_classes
        .map_or(&[][..], |classes| classes.names);
    let plan =
        oag_raceplay::campaign::launch::plan_cell_for(cell, &pick.class, ladder, |mode, id| {
            offer
                .circuits
                .of(mode)
                .iter()
                .find(|c| c.id.eq_ignore_ascii_case(id))
                .map(|c| c.entry.clone())
        })
        .map_err(|refusal| format!("{}: {refusal}", cell.name))?;
    let tournament = (plan.mode == oag_race::Mode::Tournament).then(|| crate::field::Tournament {
        progress: oag_raceplay::tournament::Progress::new(plan.leg_entries.clone()),
        skill_scale: None,
    });
    let mut race = choice(pick, offer);
    race.mode = plan.mode;
    race.track.clone_from(&plan.leg_entries[0]);
    race.class.clone_from(&plan.class);
    race.weapons = cell.weapons;
    race.kill_target = plan.eliminator_kill_target;
    // The AI DRIVER row is the race box's: a cell flies the original's driver.
    race.ai_ours = false;
    race.cell = Some(Box::new(crate::field::CellRace {
        cell: oag_raceplay::campaign::cell::raced_cell(cell, plan.mode, Some(difficulty)),
        difficulty,
        plan,
        tournament,
    }));
    Ok(race)
}

/// `pick` as `choice` flies it: a campaign cell brings its own circuit, class and weapons, a
/// tournament's leg its own circuit. What a race is drawn from is named by this and by the
/// choice's mode, which the MODE row may have no token for.
#[must_use]
pub fn flown(pick: &Pick, offer: &Offer, choice: &Choice) -> Pick {
    let mut flown = pick.clone();
    if choice.cell.is_none() {
        return flown;
    }
    let circuits = offer.circuits.of(choice.mode);
    if let Some(circuit) = circuits.iter().find(|c| c.entry == choice.track) {
        flown.circuit.clone_from(&circuit.id);
    }
    flown.class.clone_from(&choice.class);
    flown.weapons = if choice.weapons { "On" } else { "Off" }.to_owned();
    flown
}

/// What names a race's speed plans ([`crate::plans::parts`]).
#[must_use]
pub fn plans_parts(pick: &Pick, mode: oag_race::Mode) -> [&str; 5] {
    crate::plans::parts(&pick.circuit, &pick.class, &pick.team, mode, &pick.weapons)
}

#[must_use]
pub fn plans_file(pick: &Pick, mode: oag_race::Mode) -> String {
    format!("plans/{}.bin", plans_parts(pick, mode).join("-"))
}

pub struct Front {
    menu: Menu,
    reading: Option<Box<Reader>>,
    labels: Labels,
    options: Options,
    /// Set by a row of the OPTIONS pages, until the host takes it to keep.
    unwritten: Unwritten,
    /// Set by the LANGUAGE row, until the host takes it and loads that language.
    relanguage: bool,
    skin: Skin,
    pick: Pick,
    title: &'static oag_title::Title,
    circuits: Circuits,
    /// What a row's change is gated by, where the class moves the circuit list.
    gated: Option<Box<(Locks, Offer, Store)>>,
    /// Set by `RACE CAMPAIGN`, until the host takes it and opens the screens.
    campaign: bool,
    naming: Naming,
    /// What the records file holds, for the RECORDS page.
    records: Store,
    /// The hulls the picked team may fly; none without it.
    variants: Option<Variants>,
    /// The table the name and tag prompts are worded from.
    strings: StringTable,
}

impl Front {
    /// `strings` is the disc's table with ours laid over it; `line_height` the rows' face's.
    ///
    /// # Errors
    ///
    /// The page does not parse.
    pub fn new(
        offer: &Offer,
        pick: &Pick,
        strings: &StringTable,
        line_height: f32,
    ) -> Result<Self, String> {
        Self::serving(SUPPORT, offer, pick, strings, line_height)
    }

    /// [`Self::new`] on a host that serves `support`.
    ///
    /// # Errors
    ///
    /// [`Self::new`]'s.
    pub fn serving(
        support: &str,
        offer: &Offer,
        pick: &Pick,
        strings: &StringTable,
        line_height: f32,
    ) -> Result<Self, String> {
        Self::paged(support, offer, pick, strings, line_height, false)
    }

    /// The menu whose RACE page leaves the circuit and team to the pages after START, where
    /// `pages` says the data holds them and the title is one [`pages_pick_circuit_and_team`].
    ///
    /// # Errors
    ///
    /// The page does not parse.
    pub fn paged(
        support: &str,
        offer: &Offer,
        pick: &Pick,
        strings: &StringTable,
        line_height: f32,
        pages: bool,
    ) -> Result<Self, String> {
        let mut definition = tree(support, strings, offer.title())?;
        hide_racebox(&mut definition, offer.title(), support, offer)?;
        complete(&mut definition, offer.title(), support, pages)?;
        let mut menu = Menu::new(definition);
        pick.supply(&mut menu, offer, strings);
        supply_screen(&mut menu, offer.title(), strings);
        Options::default().seed(&mut menu, offer.title());
        menu.settle();
        let skin = Skin::new(
            offer
                .title()
                .front_end
                .and_then(|front_end| front_end.menu)
                .ok_or("the title has no menu skin")?,
            oag_display::space::Space::PSP,
            line_height,
        );
        Ok(Self {
            menu,
            reading: None,
            labels: licences::labels(strings),
            options: Options::default(),
            unwritten: Unwritten::default(),
            relanguage: false,
            skin,
            pick: pick.clone(),
            title: offer.title(),
            circuits: offer.circuits.clone(),
            gated: None,
            campaign: false,
            naming: Naming::default(),
            records: Store::default(),
            variants: None,
            strings: strings.clone(),
        })
    }

    /// The menu with the OPTIONS rows on what the host has kept.
    #[must_use]
    pub fn with_options(mut self, options: Options) -> Self {
        options.seed(&mut self.menu, self.title);
        self.menu.settle();
        self.options = options;
        self
    }

    /// The menu moving its circuit list with the class, as `locks` opens them for `records`
    /// out of everything the data holds (`full`).
    #[must_use]
    pub fn with_locks(mut self, locks: Locks, full: Offer, records: Store) -> Self {
        self.gated = Some(Box::new((locks, full, records)));
        self
    }

    /// The LANGUAGE row's values, standing on `current`.
    #[must_use]
    pub fn with_languages(mut self, languages: &[oag_ui::menu::Choice], current: &str) -> Self {
        self.menu.supply(ValueSource::Languages, languages);
        self.menu.seed("language", &Value::Text(current.into()));
        self.menu.settle();
        self
    }

    /// Whether `RACE CAMPAIGN` was taken, once.
    pub fn take_campaign(&mut self) -> bool {
        std::mem::take(&mut self.campaign)
    }

    /// What the RACE page holds.
    #[must_use]
    pub fn pick(&self) -> &Pick {
        &self.pick
    }

    /// Puts `Team Selection`'s team on the RACE page's TEAM row and its livery on the pick.
    pub fn pick_team(&mut self, chosen: &Chosen) {
        let team = chosen.team.as_str();
        if let Some(livery) = &chosen.livery {
            self.pick.choose_livery(self.title, livery);
        }
        self.menu.seed("race.team", &Value::Text(team.into()));
        self.pick.change(
            &mut self.menu,
            self.title,
            (&self.circuits, &self.strings),
            "race.team",
            team.into(),
        );
        self.menu.settle();
        self.offer_variants();
    }

    /// Puts `circuit` on the RACE page's TRACK row, as Track Select's cursor does.
    pub fn pick_circuit(&mut self, circuit: &str) {
        if self.pick.circuit == circuit {
            return;
        }
        self.menu.seed("race.track", &Value::Text(circuit.into()));
        self.pick.change(
            &mut self.menu,
            self.title,
            (&self.circuits, &self.strings),
            "race.track",
            circuit.into(),
        );
        self.menu.settle();
    }

    /// The alternate hulls `team` may fly, as `Team Selection` offers them.
    #[must_use]
    pub fn hulls(&self, team: &str) -> Vec<String> {
        self.variants
            .as_ref()
            .map_or_else(Vec::new, |variants| variants.hulls(team, &self.records))
    }

    /// The paints `team`'s livery row offers in `mode`, as `Team Selection` shows them.
    #[must_use]
    pub fn skins(&self, team: &str, mode: oag_race::Mode) -> Vec<String> {
        self.variants.as_ref().map_or_else(Vec::new, |variants| {
            variants.skins(team, mode, &self.records)
        })
    }

    /// The menu with the stored name and tag, asking for what a launch is missing where
    /// someone is there to answer (`interactive`).
    #[must_use]
    pub fn with_naming(mut self, naming: Naming, interactive: bool) -> Self {
        self.naming = naming;
        self.naming.ask(self.title, &self.strings, interactive);
        self
    }

    /// The menu with the hulls a team may fly.
    #[must_use]
    pub fn with_variants(mut self, variants: Option<Variants>) -> Self {
        self.variants = variants;
        self.offer_variants();
        self
    }

    fn offer_variants(&mut self) {
        if let Some(variants) = &self.variants {
            variants.supply(&mut self.pick, &self.records);
        }
    }

    /// The menu with what the records file holds.
    #[must_use]
    pub fn with_records(mut self, records: Store) -> Self {
        self.records = records;
        self.offer_variants();
        self
    }

    /// The same, for a menu that outlives a race.
    pub fn set_records(&mut self, records: Store) {
        self.records = records;
        self.offer_variants();
    }

    /// [`records_table`] of this menu. Asked before the page is laid out, which it makes room
    /// in.
    pub fn record_rows(&mut self) -> Vec<(String, String)> {
        let rows = self.table();
        self.menu.set_lines_below(rows.len());
        rows
    }

    fn table(&self) -> Vec<(String, String)> {
        records_table(
            &self.menu,
            self.title,
            &self.records,
            &self.strings,
            &self.circuits,
        )
    }

    /// The MENU BACK row's values in the 3DS's button names ([`crate::buttons`]).
    #[must_use]
    pub fn in_3ds_buttons(mut self) -> Self {
        crate::buttons::relabel(&mut self.menu);
        self
    }

    /// The names the next name or tag prompt words itself with.
    pub fn set_button_names(&mut self, names: ButtonNames) {
        self.naming.set_button_names(names);
    }

    /// The name and tag prompts' state, for the host's presses and its next menu.
    #[must_use]
    pub fn naming(&self) -> &Naming {
        &self.naming
    }

    /// The name and tag to write, once after an answer changed them.
    pub fn take_player(&mut self) -> Option<Player> {
        self.naming.take_changed()
    }

    /// The options holding a LANGUAGE pick the host has to load, once.
    pub fn take_language(&mut self) -> Option<Options> {
        std::mem::take(&mut self.relanguage).then(|| self.options.clone())
    }

    /// The options to write, once after the page of a changed row is left.
    pub fn take_options(&mut self) -> Option<Options> {
        self.unwritten
            .left(&self.menu.page().id)
            .then(|| self.options.clone())
    }

    /// The options to write as a race starts or the program is left, wherever the menu stands.
    pub fn flush_options(&mut self) -> Option<Options> {
        self.unwritten.take().then(|| self.options.clone())
    }

    /// The page as it stands, for a port that draws it over the disc's own frame.
    pub fn menu_mut(&mut self) -> &mut Menu {
        &mut self.menu
    }

    /// The licence text on the screen, where one is open.
    #[must_use]
    pub fn reading(&self) -> Option<Vec<Draw>> {
        self.reading.as_ref().map(|reader| reader.draw())
    }

    /// One frame's presses; `Some` when START is taken. `face` is the face a licence text is
    /// drawn in ([`licences::face`]).
    pub fn update(&mut self, input: &mut Input, face: &Atlas) -> Option<Pick> {
        self.skin.tick_pulse(1.0 / 60.0);
        if let Some(reader) = &mut self.reading {
            if reader.update(input) == Outcome::Cancelled {
                self.reading = None;
            }
            return None;
        }
        if self.naming.is_open() {
            self.naming.update(input, self.title, &self.strings);
            return None;
        }
        for event in self.menu.update(input) {
            match event {
                MenuEvent::Changed {
                    setting,
                    value: Value::Text(value),
                } => {
                    if self.options.change(&setting, &value) {
                        self.unwritten.changed(&self.menu.page().id);
                        self.relanguage |= setting == "language";
                    } else {
                        if setting == "race.class"
                            && let Some(gated) = &self.gated
                        {
                            self.circuits = gated.0.offer(&gated.1, &gated.2, &value).circuits;
                        }
                        self.pick.change(
                            &mut self.menu,
                            self.title,
                            (&self.circuits, &self.strings),
                            &setting,
                            value,
                        );
                        if setting == "race.team" {
                            self.offer_variants();
                        }
                    }
                }
                MenuEvent::Fired(Action::OpenCampaign) => self.campaign = true,
                MenuEvent::Fired(Action::EditPlayerName) => {
                    self.naming.edit(Field::Name, self.title, &self.strings);
                }
                MenuEvent::Fired(Action::EditPlayerTag) => {
                    self.naming.edit(Field::Tag, self.title, &self.strings);
                }
                // START on a locked circuit does nothing: its row says why.
                MenuEvent::Fired(_) | MenuEvent::Launch(_)
                    if self.circuits.lock(&self.pick.circuit).is_none() =>
                {
                    return Some(self.pick.clone());
                }
                MenuEvent::OpenItem(id) if licences::is_list(&self.menu.page().id) => {
                    self.reading =
                        licences::open(&id, &self.labels, &self.skin, face).map(Box::new);
                }
                _ => {}
            }
        }
        None
    }

    /// The page over the race behind it; `measure` is the rows' face's.
    #[must_use]
    pub fn overlay(&self, measure: &dyn Fn(&str) -> f32) -> Overlay {
        if let Some(rows) = self.reading() {
            return Overlay {
                rows,
                large: Vec::new(),
            };
        }
        let layers = draw_list(
            &self.menu,
            &self.skin,
            &|_| Vec::new(),
            measure,
            None,
            &Frame::default(),
            true,
        );
        let mut rows = vec![Draw::Fill {
            rect: [0.0, -12.0, 480.0, 296.0],
            color: [0.0, 0.0, 0.0, 0.75],
        }];
        rows.extend(layers.body);
        // The page's title is dark, for the frame's white tab: without the tab it is white.
        let mut large = layers.chrome;
        for draw in &mut large {
            if let Draw::Text { color, .. } | Draw::FacedText { color, .. } = draw {
                *color = [1.0, 1.0, 1.0, color[3]];
            }
        }
        rows.extend(records::lines(&self.menu, &self.skin, None, &self.table()));
        rows.extend(self.naming.draw(&self.skin));
        Overlay { rows, large }
    }

    /// The open name or tag prompt on the disc's own `skin`, over the page; empty with none.
    #[must_use]
    pub fn prompt(&self, skin: &Skin) -> Vec<Draw> {
        self.naming.draw(skin)
    }
}
