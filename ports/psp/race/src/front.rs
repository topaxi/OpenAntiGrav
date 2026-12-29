//! The disc's main and RACE pages, off the ISO through `oag_ui_screens::shell` and drawn from
//! `oag_ui::menu`'s own list, as the desktop draws them
//! (`crates/ui-screens/tests/shell_menu_ground_truth.rs`). The pages stay loaded through a race,
//! for its pause screen.

mod chain;
mod craft;
mod racebox;
mod reveal;
mod team;

use alloc::rc::Rc;
use alloc::vec::Vec;
use std::format;
use std::string::String;

use crate::gu;
use crate::pages::{self, Band, glyph_bands, sheet_bands};
use crate::power::{self, Power};
use crate::records::Keeper;
use crate::saver;
use crate::settings::Settings;
use n3ds_drive::campaign::{self, Campaign};
use n3ds_drive::field::{Choice, Field};
use n3ds_drive::licences;
use n3ds_drive::locks::{Locks, fitted};
use n3ds_drive::menu::records_table;
use n3ds_drive::naming::Naming;
use n3ds_drive::pause::{Asked, Pause, ViewPick};
use n3ds_drive::pure_results;
use n3ds_drive::results;
use n3ds_drive::saving;
use n3ds_drive::shell::{self, BODY, ROWS, Shell, TITLE};
use n3ds_drive::ui::Screen;
use n3ds_drive::variants::Variants;
use n3ds_drive::warning::BootWarning;
use oag_core::buttons::{Button, Input};
use oag_raceplay::front::options::{Options, Unwritten};
use oag_raceplay::front::tuning::{self, Tuning};
use oag_raceplay::front::{Offer, Pick};
use oag_records::Store;
use oag_tables::race_campaign::{Cell, Difficulty};
use oag_ui::font::Atlas;
use oag_ui::frontend::{Align, Draw, Placed};
use oag_ui::language::{Language, StringTable};
use oag_ui::menu::{
    Action, Choice as MenuChoice, Definition, Frame, Menu, MenuEvent, Skin, Value, ValueSource,
};
use oag_ui::prompt::Substitution;
use oag_ui::quads::{Faces, HudStretch};
use oag_ui::storage_warning;
use oag_ui_screens::campaign::footer::NavigationLegend;
use oag_ui_screens::licences::Reader;
use oag_ui_screens::player::entry::Field as Named;
use oag_ui_screens::prompt::Outcome;
use oag_ui_screens::shell::pause::PauseScreens;
use psp::sys::CtrlButtons;

/// A line over the page, until the next press.
fn note_draw(note: &str) -> Draw {
    Draw::Text {
        x: 240.0,
        y: 222.0,
        scale: 1.0,
        color: [1.0; 4],
        border: None,
        wrap_width: None,
        align: Align::Centre,
        text: note.into(),
    }
}

/// The first page of the menu with the picks on their rows.
fn front_menu(
    definition: &Definition,
    offer: &Offer,
    pick: &Pick,
    settings: &Settings,
    strings: &StringTable,
    (languages, language): (&[MenuChoice], &str),
) -> Menu {
    let mut menu = Menu::new(definition.clone());
    pick.supply(&mut menu, offer, strings);
    menu.supply(ValueSource::Languages, languages);
    menu.seed("language", &Value::Text(language.into()));
    let power = settings.power().short();
    menu.seed("power.mode", &Value::Text(power.into()));
    n3ds_drive::menu::supply_screen(&mut menu, offer.title(), strings);
    settings.options.seed(&mut menu, offer.title());
    menu.settle();
    menu
}

/// What the card's records hold, the loader's lines added to `lines`.
#[inline(never)]
fn card_records(lines: &mut Vec<String>) -> oag_records::Store {
    let (card, said) = Keeper::open();
    lines.extend(said);
    card.records().store().clone()
}

/// A finished race's screen: the disc's results table and end menu, or Pure's pages.
pub enum Finished {
    Table(results::Board),
    Pure(Box<pure_results::Pages>),
}

/// `RACE CAMPAIGN`'s screens while they are up, with their own sheet's pages: the menu's and
/// the hex grid's.
struct CampaignPages {
    _chip: gu::Waits,
    campaign: Campaign,
    sheet: Vec<Band>,
    placed: Vec<(String, Placed)>,
    card: Keeper,
    /// `Team Selection`, while a confirmed cell waits on its team.
    team: Option<Box<team::TeamPages>>,
}

/// The faces in the order their pages are kept: rows, body, title.

pub struct Front {
    /// The footer of the page drawn last, which the save line keeps off.
    footer: Vec<[f32; 4]>,
    _chip: gu::Waits,
    sheet: Vec<Band>,
    atlases: [Option<Atlas>; 3],
    faces: [Vec<Band>; 3],
    body_role: Option<&'static str>,
    title_role: &'static str,
    frame: Frame,
    skin: Skin,
    pens: oag_ui::font::Pens,
    /// The text rules of every page but the results ([`Shell::rules`]).
    rules: HudStretch,
    menu: Menu,
    unwritten: Unwritten,
    /// The licence text over the list, where one is open.
    reading: Option<Reader>,
    definition: Definition,
    strings: StringTable,
    languages: Vec<MenuChoice>,
    language: String,
    /// Every language of the source, which a change of language is worded from.
    plugins: Vec<Language>,
    support: String,
    pause_trees: shell::PauseTrees,
    /// Where each picture sits on the sheet, for the widgets that name one.
    placed: Vec<(String, Placed)>,
    /// The end-of-race screens, where the disc's read.
    board: Option<results::Screens>,
    /// The menu film's offset and length in the image, where the title's menus sit on one.
    film_at: Option<(u64, u32)>,
    /// Where Pure's pages are read from, after a race.
    pure_pages: Option<pure_results::Source>,
    /// Those pages, once read.
    pure_loaded: Option<Rc<pure_results::Loaded>>,
    /// The ISO the menu came from.
    source: String,
    /// Everything the disc holds: what a campaign cell is raced from.
    offer: Offer,
    /// What the profile has opened of it: what the RACE page offers.
    shown: Offer,
    locks: Locks,
    /// The card's records, as the locks, the VARIANT row and the RECORDS page read them.
    records: oag_records::Store,
    pick: Pick,
    settings: Settings,
    /// Why the last race did not start, drawn over the page.
    note: Option<String>,
    /// The VARIANT row's source; the row is not shown without it.
    variants: Option<Variants>,
    /// The footer's `Confirm` and `Back`, off the front-end root.
    legend: Option<NavigationLegend>,
    /// The name and tag, and the prompt open for one of them.
    naming: Naming,
    /// The boot notice about saving, up before the first menu until answered.
    warning: Option<BootWarning>,
    /// Whether START was down on the last frame a prompt was open.
    start_held: bool,
    screen: Screen,
    campaign: Option<Box<CampaignPages>>,
    /// Pure's `SINGLE PLAYER` chain, while it is up.
    chain: Option<Box<chain::ChainPages>>,
    /// The ship turning on `Team Selection`.
    craft: Option<Box<craft::CraftPages>>,
    cup: Option<Box<craft::Cup>>,
    /// The campaign opens on the next frame, its wait on the page already.
    opening: bool,
    /// A confirmed cell whose `Team Selection` opens on the next frame, its wait on the page.
    choosing: Option<(Box<Cell>, Difficulty)>,
    /// Track Select or Team Selection, on the way from the RACE page to a race.
    racebox: Option<racebox::RaceBox>,
    /// Which of them opens on the next frame, its wait on the page.
    entering: Option<racebox::Open>,
    /// The campaign cell the race about to run, or just run, was launched from.
    resume_campaign: Option<String>,
    reveal: reveal::Reveal,
    /// What the campaign's loads found, for the report.
    lines: Vec<String>,
    layout: shell::Layout,
    pause_screens: PauseScreens,
}

impl Front {
    /// The menu of the ISO at `source`, the loader's lines added to `report`.
    #[inline(never)]
    pub fn load(
        source: &str,
        support: &str,
        title: &'static oag_title::Title,
        settings: Settings,
        report: &mut Vec<String>,
    ) -> Result<Self, String> {
        let Shell {
            mut archives,
            title: _,
            glyph_swap: _,
            plugins,
            sheet,
            placed,
            mut atlases,
            body_role,
            title_role,
            frame,
            skin,
            pens,
            rules,
            mut definition,
            strings,
            languages,
            language,
            end_race,
            pure_pages,
            legend,
            layout,
            // The disc draws this console's own buttons.
            prompts: _,
            names,
            pause_screens,
            warning,
        } = shell::load(
            source,
            support,
            title,
            settings.options.language.as_deref(),
            report,
        )?;
        let mut faces: [Vec<Band>; 3] = Default::default();
        for (into, atlas) in faces.iter_mut().zip(&atlases) {
            if let Some(atlas) = atlas {
                *into = glyph_bands(atlas)?;
            }
        }
        // The bands hold the pixels now; the layout only reads the glyphs' sizes.
        for atlas in atlases.iter_mut().flatten() {
            atlas.coverage = Default::default();
            atlas.luma = Default::default();
        }
        let sheet = sheet_bands(&sheet)?;
        let mut offer = Offer::parse(&n3ds_drive::disc_offer::choices_from(
            &mut archives,
            title,
            &strings,
        )?)?;
        let film_at = title
            .front_end
            .and_then(|front_end| front_end.boot.menu_backdrop)
            .and_then(|name| archives.stored_in_image(name))
            .and_then(|(offset, len)| Some((offset, u32::try_from(len).ok()?)));
        drop(archives);
        offer.language = Some(language.clone());
        // The official mods' weapon values, as the converter writes them for this folder. It
        // converts a Pulse disc, so they are that disc's mods and no other's.
        let own = core::ptr::eq(title, oag_pulse::TITLE);
        match std::fs::read_to_string(tuning::FILE) {
            Ok(mods) if own => offer.tuning = Tuning::parse(&mods)?,
            _ => report.push("the disc's own weapon numbers".into()),
        }
        report.push(format!(
            "weapon values from the mods: {}",
            offer.tuning.0.len()
        ));
        // Our driver learns a speed plan first, minutes of work here, so a settings file
        // that names it still races the original's and keeps its own word.
        let (locks, unread) = Locks::read(source, title);
        report.extend(unread);
        let records = card_records(report);
        let kept = Pick::kept(&offer, &settings.race, &settings.ai);
        let shown = locks.offer(&offer, &records, &kept.class);
        if n3ds_drive::locks::nothing_to_race(&shown) {
            report.push(n3ds_drive::locks::NOTHING_TO_RACE.to_owned());
        }
        let pick = Pick {
            driver: String::new(),
            ..fitted(&kept, &shown)
        };
        n3ds_drive::menu::hide_racebox(&mut definition, title, support, &shown)?;
        n3ds_drive::menu::drop_picked_rows(&mut definition, title, support)?;
        let menu = front_menu(
            &definition,
            &shown,
            &pick,
            &settings,
            &strings,
            (&languages, &language),
        );
        let mut naming = Naming::new(settings.player.cleaned(), names);
        let buttons = settings
            .options
            .menu_buttons(title, oag_title::Platform::Psp);
        if buttons.back == oag_title::prompts::Prompt::Triangle {
            naming.set_back(Button::Triangle);
        }
        naming.ask(title, &strings, crate::script::attended());
        let mut legend = legend;
        if let Some(legend) = &mut legend {
            legend.set_tag(naming.player().footer_tag(&title.profile));
        }
        let dismissed = settings
            .notices
            .dismissed
            .contains(&storage_warning::dismiss_key(title.name));
        let mut front = Self {
            footer: Vec::new(),
            _chip: gu::Waits,
            sheet,
            atlases,
            faces,
            body_role,
            title_role,
            frame,
            skin,
            pens,
            rules,
            menu,
            unwritten: Unwritten::default(),
            reading: None,
            definition,
            strings,
            languages,
            language,
            plugins,
            support: support.into(),
            pause_trees: Default::default(),
            placed,
            pause_screens,
            board: end_race,
            pure_pages,
            film_at,
            pure_loaded: None,
            source: source.into(),
            offer,
            shown,
            locks,
            records,
            pick,
            settings,
            note: None,
            variants: Variants::read(
                source,
                title,
                std::boxed::Box::new(|_, _| true),
                std::boxed::Box::new(|_, _| true),
            )
            .ok(),
            legend,
            naming,
            // A `quick.txt` run is unattended unless it asks for the notice.
            warning: BootWarning::new(
                warning.as_ref(),
                crate::script::attended() || crate::has_word("notice"),
                dismissed,
            ),
            start_held: false,
            screen: Screen::default(),
            campaign: None,
            chain: None,
            craft: None,
            cup: None,
            opening: false,
            resume_campaign: None,
            reveal: Default::default(),
            choosing: None,
            racebox: None,
            entering: None,
            lines: Vec::new(),
            layout,
        };
        front.offer_variants();
        Ok(front)
    }

    /// What the records file holds now.
    pub fn film_at(&self) -> Option<(u64, u32)> {
        self.film_at
    }

    /// Whether the pages sit on the film's picture or on the still.
    pub fn set_film(&mut self, playing: bool) {
        let (wide, high) = self.skin.space().size;
        self.frame.film = playing.then_some(oag_ui::menu::Backdrop {
            rect: [0.0, 0.0, wide, high],
            frame: 0,
            position: 0,
        });
    }

    pub fn set_records(&mut self, records: Store) {
        self.records = records;
        self.offer_variants();
    }

    fn offer_variants(&mut self) {
        if let Some(variants) = &self.variants {
            variants.supply(&mut self.pick, &self.records);
        }
    }

    /// Back on the first page, the picks as they were left, as the desktop returns from a race.
    pub fn home(&mut self, class: &str) {
        self.note = None;
        self.reading = None;
        self.racebox = None;
        self.entering = None;
        // The race just run may have opened something.
        let before = core::mem::replace(&mut self.records, card_records(&mut self.lines));
        if before.campaign_rows() != self.records.campaign_rows() {
            self.reveal.unread = Some((before, class.into()));
            self.say_loading();
        }
        self.shown = self
            .locks
            .offer(&self.offer, &self.records, &self.pick.class);
        self.pick = fitted(&self.pick, &self.shown);
        self.menu = front_menu(
            &self.definition,
            &self.shown,
            &self.pick,
            &self.settings,
            &self.strings,
            (&self.languages, &self.language),
        );
        self.offer_variants();
        if self.resume_campaign.is_some() {
            self.say_loading();
            self.opening = true;
        }
    }

    /// What the campaign's loads found since it was last asked.
    pub fn take_lines(&mut self) -> Vec<String> {
        core::mem::take(&mut self.lines)
    }

    /// Opens the title's campaign screens, on the cell just raced where they are a grid's.
    #[inline(never)]
    fn open_screens(&mut self) {
        let cell = self.resume_campaign.take();
        if self.offer.title().campaign.list_entry.is_some() {
            self.open_chain();
            return;
        }
        self.open_campaign();
        if let (Some(cell), Some(pages)) = (cell, &mut self.campaign) {
            pages.campaign.land_on(&cell);
        }
    }

    #[inline(never)]
    fn update_screens(&mut self, input: &mut Input) -> Option<(Choice, Power)> {
        if input.pressed_mask() != 0 {
            self.note = None;
        }
        if self.chain.is_some() {
            return self.update_chain(input);
        }
        self.update_campaign(input)
    }

    #[inline(never)]
    fn open_campaign(&mut self) {
        let (card, lines) = Keeper::open();
        self.lines.extend(lines);
        let started = crate::now();
        let free = crate::free().1;
        let opened = Campaign::open(
            &self.source,
            self.offer.title(),
            &self.layout,
            &self.strings,
            card.records().store().clone(),
        )
        .and_then(|(campaign, lines)| {
            let sheet = sheet_bands(campaign.sheet())?;
            Ok((campaign, lines, sheet))
        });
        match opened {
            Ok((campaign, lines, sheet)) => {
                self.lines.extend(lines);
                let placed = campaign.sheet().entries().to_vec();
                self.lines.push(format!(
                    "campaign read in {} ms; heap grew by {} B",
                    crate::now().wrapping_sub(started) / 1000,
                    free.saturating_sub(crate::free().1)
                ));
                self.note = None;
                self.campaign = Some(Box::new(CampaignPages {
                    _chip: gu::Waits,
                    campaign,
                    sheet,
                    placed,
                    card,
                    team: None,
                }));
            }
            Err(error) => self.say(error),
        }
    }

    /// The rung and cursor the screens leave, written to the card.
    fn keep_campaign(&mut self) {
        if let Some(pages) = &mut self.campaign {
            let campaign = &mut pages.campaign;
            pages.card.change(|store| campaign.keep(store));
        }
    }

    /// Builds the pause pages' tree of a race in `mode` as the race loads, so that no pause
    /// has to; a failure is told at the pause.
    pub fn ready_pause(&mut self, mode: &str) {
        let _ = self.pause_trees.ready(
            &self.support,
            &self.strings,
            self.offer.title(),
            mode,
            &self.language,
        );
    }

    /// The disc's pause pages for a race in `mode`, on the options as kept, the view the race
    /// is on `now` taken over first ([`Pause::open`]).
    pub fn pause_menu(
        &mut self,
        mode: &str,
        view: &mut ViewPick,
        now: oag_display::display::CameraView,
    ) -> Result<Pause, String> {
        let menu = self.pause_trees.menu(
            &self.support,
            &self.strings,
            self.offer.title(),
            mode,
            &self.language,
        )?;
        let screens = self
            .offer
            .title()
            .pause_menu
            .and_then(|table| self.pause_screens.for_mode(table, mode));
        let (pause, taken) = Pause::open(
            menu,
            &mut self.settings.options,
            view,
            now,
            self.offer.title(),
        );
        if taken {
            self.keep_view_row();
        }
        Ok(pause.with_screens(screens))
    }

    /// One tick on the pause pages: what was changed stands in the settings, and on the card once
    /// its page is left.
    pub fn pause_update(&mut self, pause: &mut Pause, input: &mut Input, start: bool) -> Asked {
        let asked = pause.update(
            input,
            start,
            &mut self.naming,
            &mut self.settings.options,
            self.offer.title(),
            &self.strings,
        );
        if asked.write {
            self.keep();
        }
        self.keep_name();
        asked
    }

    /// Writes what the pause pages changed and did not write, as they close.
    pub fn pause_close(&mut self, pause: &mut Pause) {
        if pause.take_unwritten() {
            self.keep();
        }
    }

    /// The word the desktop's loading screen shows, over the page until the next press.
    pub fn say_loading(&mut self) {
        let word = self.strings.get("OAG_LOADING_GENERIC").unwrap_or("LOADING");
        self.say(word.into());
    }

    /// Whether the next [`Front::update`] stops to load, drawing nothing meanwhile.
    pub fn opening(&self) -> bool {
        self.reveal.unread.is_some()
            || self.opening
            || self.choosing.is_some()
            || self.entering.is_some()
            || self.chain_waits()
    }

    /// A line drawn over the page until the next press.
    pub fn say(&mut self, note: String) {
        self.note = Some(note);
    }

    /// One frame's presses; `Some` when START is taken, the picks kept on the card.
    pub fn update(&mut self, input: &mut Input) -> Option<(Choice, Power)> {
        let back = if self.triangle_leaves() {
            Button::Triangle
        } else {
            Button::Circle
        };
        self.naming.set_back(back);
        self.skin.tick_pulse(1.0 / 60.0);
        if let Some(warning) = &mut self.warning {
            if let Some(answer) = warning.update(input) {
                self.warning = None;
                let title = self.offer.title().name;
                if let Some(key) = n3ds_drive::warning::to_remember(answer, title) {
                    self.settings.notices.dismissed.insert(key);
                    self.settings.keep();
                }
            }
            return None;
        }
        let free = !self.naming.is_open() && self.reading.is_none() && !self.opening();
        let roles = oag_ui::roles::Roles {
            back,
            help: if back == Button::Circle {
                Button::Triangle
            } else {
                Button::Circle
            },
        };
        if saver::ask(free, roles, &self.strings, input) {
            return None;
        }
        if let Some(reader) = &mut self.reading {
            if reader.update(input) == Outcome::Cancelled {
                self.reading = None;
            }
            return None;
        }
        if self.naming.is_open() {
            // The menu's input carries no START, which the prompt accepts on.
            let held = crate::pad().buttons.contains(CtrlButtons::START);
            let pressed = held && !core::mem::replace(&mut self.start_held, held);
            self.start_held = held;
            let mut start = Input::default();
            start.begin_frame(Button::Start.bit());
            let presses = if pressed { &mut start } else { input };
            self.naming
                .update(presses, self.offer.title(), &self.strings);
            self.keep_name();
            return None;
        }
        if self.update_reveal(input) {
            return None;
        }
        if core::mem::take(&mut self.opening) {
            self.open_screens();
            return None;
        }
        if let Some((cell, difficulty)) = self.choosing.take() {
            return self.open_team(cell, difficulty);
        }
        if let Some(open) = self.entering.take() {
            return self.open_racebox(open);
        }
        if self.racebox.is_some() {
            return self.update_racebox(input);
        }
        if self.campaign.is_some() || self.chain.is_some() {
            return self.update_screens(input);
        }
        let mut relanguage = false;
        for event in self.menu.update(input) {
            self.note = None;
            match event {
                MenuEvent::Changed {
                    setting,
                    value: Value::Text(value),
                } => {
                    if setting == "power.mode" {
                        self.settings.set_power(if value == Power::Battery.short() {
                            Power::Battery
                        } else {
                            Power::Performance
                        });
                    } else if self.settings.options.change(&setting, &value) {
                        self.unwritten.changed(&self.menu.page().id);
                        // HOME waits for what the card does not hold yet.
                        power::unsaved(true);
                        relanguage |= setting == "language";
                    } else {
                        if setting == "race.class" {
                            self.shown = self.locks.offer(&self.offer, &self.records, &value);
                        }
                        self.pick.change(
                            &mut self.menu,
                            self.offer.title(),
                            (&self.shown.circuits, &self.strings),
                            &setting,
                            value,
                        );
                        if setting == "race.team" {
                            self.offer_variants();
                        }
                    }
                }
                MenuEvent::OpenItem(id) if licences::is_list(&self.menu.page().id) => {
                    self.open_licence(&id);
                }
                MenuEvent::Fired(Action::OpenCampaign) => {
                    self.keep();
                    self.say_loading();
                    self.opening = true;
                }
                MenuEvent::Fired(Action::EditPlayerName) => {
                    self.naming
                        .edit(Named::Name, self.offer.title(), &self.strings);
                }
                MenuEvent::Fired(Action::EditPlayerTag) => {
                    self.naming
                        .edit(Named::Tag, self.offer.title(), &self.strings);
                }
                // START on a locked circuit does nothing: its row says why.
                MenuEvent::Fired(_) | MenuEvent::Launch(_)
                    if self.shown.circuits.lock(&self.pick.circuit).is_none() =>
                {
                    return self.start_racebox();
                }
                _ => {}
            }
        }
        if relanguage {
            self.relanguage();
        }
        if self.unwritten.left(&self.menu.page().id) {
            self.keep();
        }
        None
    }

    /// Words the pages in the LANGUAGE row's pick, the player left standing on it: the text
    /// alone where the faces stay, and the whole front end otherwise. A language that does not
    /// load is said on the page, and the old one stays.
    #[inline(never)]
    fn relanguage(&mut self) {
        let trail = self.menu.trail();
        self.pick.store(
            self.offer.title(),
            &mut self.settings.race,
            &mut self.settings.ai,
        );
        match self.reword() {
            Ok(true) => {
                self.menu.restore_trail(&trail);
                return;
            }
            Ok(false) => {}
            Err(error) => return self.say(error),
        }
        let settings = core::mem::take(&mut self.settings);
        let kept = settings.clone();
        let mut report = Vec::new();
        match Self::load(
            &self.source,
            &self.support,
            self.offer.title(),
            settings,
            &mut report,
        ) {
            Ok(mut next) => {
                next.menu.restore_trail(&trail);
                next.unwritten = core::mem::take(&mut self.unwritten);
                next.naming = core::mem::take(&mut self.naming);
                next.records = core::mem::take(&mut self.records);
                *self = next;
            }
            Err(error) => {
                self.settings = kept;
                self.say(error);
            }
        }
    }

    /// Rewords the loaded front end in the LANGUAGE row's pick; `false` where its faces differ
    /// and it has to be loaded again.
    #[inline(never)]
    fn reword(&mut self) -> Result<bool, String> {
        let title = self.offer.title();
        let mut archives = oag_assets::Archives::open(&self.source, title)
            .map_err(|e| format!("the disc: {e}"))?;
        let mut report = Vec::new();
        let from = shell::Worded {
            plugins: &self.plugins,
            language: &self.language,
            layout: &self.layout,
        };
        let Some(words) = shell::reword(
            &mut archives,
            &self.support,
            title,
            &from,
            self.settings.options.language.as_deref(),
            &mut report,
        )?
        else {
            return Ok(false);
        };
        let mut offer = Offer::parse(&n3ds_drive::disc_offer::choices_from(
            &mut archives,
            title,
            &words.strings,
        )?)?;
        offer.language = Some(words.language.clone());
        offer.tuning = core::mem::take(&mut self.offer.tuning);
        let kept = Pick::kept(&offer, &self.settings.race, &self.settings.ai);
        let shown = self.locks.offer(&offer, &self.records, &kept.class);
        let pick = Pick {
            driver: String::new(),
            ..fitted(&kept, &shown)
        };
        let mut definition = words.definition;
        n3ds_drive::menu::hide_racebox(&mut definition, title, &self.support, &shown)?;
        n3ds_drive::menu::drop_picked_rows(&mut definition, title, &self.support)?;
        self.menu = front_menu(
            &definition,
            &shown,
            &pick,
            &self.settings,
            &words.strings,
            (&self.languages, &words.language),
        );
        self.definition = definition;
        self.strings = words.strings;
        self.language = words.language;
        self.board = words.end_race;
        self.pause_screens = words.pause_screens;
        self.legend = words.legend;
        if let Some(legend) = &mut self.legend {
            legend.set_tag(self.naming.player().footer_tag(&title.profile));
        }
        self.offer = offer;
        self.shown = shown;
        self.pick = pick;
        self.pure_loaded = None;
        self.reading = None;
        self.note = None;
        self.resume_campaign = None;
        Ok(true)
    }

    /// Writes an answered name or tag to the card and puts the tag on the footer.
    #[inline(never)]
    fn keep_name(&mut self) {
        if let Some(player) = self.naming.take_changed() {
            if let Some(legend) = &mut self.legend {
                legend.set_tag(player.footer_tag(&self.offer.title().profile));
            }
            self.settings.player = player;
            self.keep();
        }
    }

    /// What the OPTIONS rows hold, for the race about to start: not read back from the card.
    pub fn options(&self) -> Options {
        self.settings.options.clone()
    }

    /// The buttons of the menus under the MENU BACK row.
    fn menu_buttons(&self) -> oag_title::prompts::MenuButtons {
        let title = self.offer.title();
        let platform = oag_title::Platform::Psp;
        self.settings.options.menu_buttons(title, platform)
    }

    /// Whether the triangle leaves a page, and the circle helps.
    pub fn triangle_leaves(&self) -> bool {
        self.menu_buttons().back == oag_title::prompts::Prompt::Triangle
    }

    /// Takes the view SELECT left a race on, and writes it.
    #[inline(never)]
    pub fn keep_camera_view(&mut self, view: oag_display::display::CameraView) {
        if self.settings.options.graphics.camera_view != view {
            self.settings.options.graphics.camera_view = view;
            self.keep_view_row();
        }
    }

    #[inline(never)]
    fn keep_view_row(&mut self) {
        let view = self.settings.options.graphics.camera_view;
        self.menu.seed(
            "graphics.camera_view",
            &oag_ui::menu::Value::Text(view.to_string()),
        );
        self.keep();
    }

    /// Writes a row changed on the page in view, as the program is left.
    pub fn flush(&mut self) {
        self.keep_campaign();
        if self.unwritten.take() {
            self.keep();
        }
        saver::flush();
        power::unsaved(false);
    }

    #[inline(never)]
    fn open_licence(&mut self, id: &str) {
        if let Some(face) = licences::face(&self.atlases, self.body_role) {
            let labels = licences::labels(&self.strings);
            self.reading = licences::open(id, &labels, &self.skin, face);
        }
    }

    fn keep(&mut self) {
        self.pick.store(
            self.offer.title(),
            &mut self.settings.race,
            &mut self.settings.ai,
        );
        let power = self.settings.power();
        self.settings.set_power(power);
        self.settings.keep();
        self.unwritten.take();
        power::unsaved(false);
    }

    /// The save notice over the page just drawn.
    pub fn paint_notice(&self) {
        saver::paint(false, &self.footer, &self.strings);
    }

    pub fn title(&self) -> &'static oag_title::Title {
        self.offer.title()
    }

    /// The pages' bytes on the GE's side.
    pub fn bytes(&self) -> usize {
        self.sheet
            .iter()
            .chain(self.faces.iter().flatten())
            .map(Band::bytes)
            .sum()
    }

    /// Draws the page into the frame being built.
    #[inline(never)]
    pub fn draw(&mut self) {
        if self.warning.is_some() {
            self.draw_warning();
            return;
        }
        if self.draw_reveal() {
            return;
        }
        if let Some(reader) = &self.reading {
            let list = reader.draw();
            self.paint(&list);
            return;
        }
        if self.racebox.is_some() {
            self.draw_racebox();
            return;
        }
        if self.chain.is_some() {
            self.draw_chain();
            return;
        }
        let records = self.record_rows();
        let Some(rows) = self.atlases[ROWS].as_ref() else {
            return;
        };
        if let Some(pages) = &self.campaign {
            let pictures = pages
                .team
                .as_ref()
                .map_or(&pages.placed, |team| &team.placed);
            let look = campaign::Look {
                skin: &self.skin,
                frame: &self.frame,
                strings: &self.strings,
            };
            let placed = |src: &str| {
                pictures
                    .iter()
                    .find(|(name, _)| name == src)
                    .map(|(_, placed)| *placed)
            };
            let mut list = match &pages.team {
                Some(team) => team.list(
                    &look,
                    &placed,
                    rows,
                    self.atlases[TITLE].as_ref(),
                    self.pens,
                ),
                None => {
                    let footer = pages.campaign.footer();
                    pages.campaign.draw(&look, &placed, (rows, None), &footer)
                }
            };
            if let Some(note) = &self.note {
                list.push(note_draw(note));
            }
            self.paint(&list);
            return;
        }
        let mut list = shell::list(
            &mut self.menu,
            &self.skin,
            &self.frame,
            self.legend.as_ref(),
            rows,
            self.pens,
            false,
        );
        if let Some(note) = &self.note {
            list.push(note_draw(note));
        }
        self.record_lines(&records, &mut list);
        list.extend(self.naming.draw(&self.skin));
        self.paint(&list);
    }

    #[inline(never)]
    fn draw_racebox(&mut self) {
        let Some(rows) = self.atlases[ROWS].as_ref() else {
            return;
        };
        let look = campaign::Look {
            skin: &self.skin,
            frame: &self.frame,
            strings: &self.strings,
        };
        let mut list = match &self.racebox {
            Some(racebox::RaceBox::Track(track)) => {
                track.list(&look, rows, self.atlases[TITLE].as_ref(), self.pens)
            }
            Some(racebox::RaceBox::Team(team)) => {
                let placed = |src: &str| {
                    team.placed
                        .iter()
                        .find(|(name, _)| name == src)
                        .map(|(_, placed)| *placed)
                };
                team.list(
                    &look,
                    &placed,
                    rows,
                    self.atlases[TITLE].as_ref(),
                    self.pens,
                )
            }
            None => return,
        };
        if let Some(note) = &self.note {
            list.push(note_draw(note));
        }
        self.paint(&list);
    }

    /// The RECORDS page's rows, which the list makes room for. Apart from [`Front::draw`]:
    /// with it inline that function is too long for the CPU's branches.
    #[inline(never)]
    fn record_rows(&mut self) -> Vec<(String, String)> {
        let rows = records_table(
            &self.menu,
            self.offer.title(),
            &self.records,
            &self.strings,
            &self.offer.circuits,
        );
        self.menu.set_lines_below(rows.len());
        rows
    }

    #[inline(never)]
    fn record_lines(&self, rows: &[(String, String)], list: &mut Vec<Draw>) {
        list.extend(oag_ui_screens::records::lines(
            &self.menu,
            &self.skin,
            self.frame.ink,
            rows,
        ));
    }

    /// Draws `menu`, a pause screen, over the race in the frame being built.
    #[inline(never)]
    pub fn draw_pause(&mut self, pause: &mut Pause) {
        self.skin.tick_pulse(1.0 / 60.0);
        let Some(rows) = self.atlases[ROWS].as_ref() else {
            return;
        };
        let (menu, screens) = pause.drawn();
        let mut list = shell::pause_list(
            menu,
            shell::PauseArt {
                title: self.offer.title(),
                skin: &self.skin,
                frame: &self.frame,
                legend: self.legend.as_ref(),
                rows,
                pens: self.pens,
                placed: &self.placed,
                screens,
                target: (480, 272),
            },
        );
        list.extend(self.naming.draw(&self.skin));
        self.paint(&list);
    }

    pub fn has_results(&self) -> bool {
        self.board.is_some() || self.pure_loaded.is_some()
    }

    /// Reads Pure's pages off the disc as a race loads, once: they are small and kept, so the
    /// finish reads nothing. A disc they do not read off is not asked again.
    #[inline(never)]
    pub fn read_pages(&mut self, note: &mut dyn FnMut(String)) {
        if self.pure_loaded.is_some() {
            return;
        }
        let Some(source) = &self.pure_pages else {
            return;
        };
        let before = (crate::now(), crate::free().1);
        match source.read(&self.source, self.offer.title(), &self.strings) {
            Ok(loaded) => {
                self.pure_loaded = Some(Rc::new(loaded));
                note(format!(
                    "results pages read in {} ms, the heap grew by {} B",
                    crate::now().wrapping_sub(before.0) / 1000,
                    before.1.saturating_sub(crate::free().1)
                ));
            }
            Err(error) => {
                self.pure_pages = None;
                note(format!("no results pages: {error}"));
            }
        }
    }

    /// The screen of the race `field` has finished.
    #[inline(never)]
    pub fn finished(&mut self, field: &Field) -> Option<Finished> {
        if let Some(loaded) = &self.pure_loaded {
            return Some(Finished::Pure(Box::new(pure_results::Pages::of(
                field,
                loaded.clone(),
                &self.strings,
            ))));
        }
        self.board
            .is_some()
            .then(|| Finished::Table(results::Board::of(field)))
    }

    /// Takes a newer board into the pages: a craft that crossed after the person.
    pub fn refresh(&self, pages: &mut pure_results::Pages, field: &Field) {
        pages.refresh(field, &self.strings);
    }

    /// The circuit `Next Race` runs after `current`, a row of the CIRCUIT list's entry.
    #[must_use]
    pub fn next_circuit(&self, current: &str, mode: oag_race::Mode) -> Option<String> {
        let circuits: Vec<String> = self
            .shown
            .circuits
            .open(mode)
            .map(|c| c.entry.clone())
            .collect();
        oag_ui_screens::endrace::pure::next_circuit(&circuits, Some(current)).cloned()
    }

    /// Draws `board`, a finished race's screen, over the race in the frame being built.
    #[inline(never)]
    pub fn draw_board(&mut self, finished: &Finished) {
        let board = match finished {
            Finished::Table(board) => board,
            Finished::Pure(pages) => {
                let list = pages.list(&self.strings);
                self.paint_results(&list);
                return;
            }
        };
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
        self.paint_results(&list);
    }

    /// The boot notice, which SCREEN SIZE leaves alone as on the desktop.
    #[inline(never)]
    fn draw_warning(&mut self) {
        let Some(warning) = &self.warning else {
            return;
        };
        let list = warning.list(&self.strings, self.skin.space().size, self.offer.title());
        let (icon, ticks) = (warning.icon(), warning.ticks());
        self.paint_scaled(&list, 1.0, self.rules);
        saver::paint_boot_icon(icon, ticks);
    }

    /// A page of the menu, drawn by the title's own text rules.
    fn paint(&mut self, list: &[Draw]) {
        let scale = self.settings.options.screen_scale(self.offer.title());
        self.paint_scaled(list, scale, self.rules);
    }

    /// A results page, which takes no pen rule, as in the desktop's window.
    fn paint_results(&mut self, list: &[Draw]) {
        let scale = self.settings.options.screen_scale(self.offer.title());
        self.paint_scaled(list, scale, HudStretch::default());
    }

    fn paint_scaled(&mut self, list: &[Draw], scale: f32, rules: HudStretch) {
        let Some(rows) = self.atlases[ROWS].as_ref() else {
            return;
        };
        let title = self.offer.title();
        let substitution = if self.menu_buttons().glyph_swap {
            use oag_title::prompts::Prompt;
            Substitution::exchanging(title.prompts, Prompt::Circle, Prompt::Triangle)
        } else {
            Substitution::none()
        };
        let space = self.skin.space();
        let mut list = list.to_vec();
        list.extend(saver::question(&self.skin));
        self.footer = saving::footer_of(&list);
        let list = oag_hud::safe_area::inset_list(&list, scale, space);
        let list = crate::film::paint(&list);
        let faces = Faces {
            atlas: rows,
            face_atlas: self.atlases[BODY].as_ref(),
            face_role: self.body_role,
            buttons_atlas: self.atlases[TITLE].as_ref(),
            buttons_role: self.title_role,
            substitution: &substitution,
            hud: rules,
        };
        self.screen.clear();
        self.screen.set(list, &faces, 0);
        let sheet = match &self.racebox {
            _ if self.reveal.pages.is_some() => self
                .reveal
                .pages
                .as_ref()
                .map_or(&self.sheet, |(_, sheet)| sheet),
            Some(racebox::RaceBox::Track(track)) => &track.sheet,
            Some(racebox::RaceBox::Team(team)) => &team.sheet,
            None => match &self.chain {
                Some(chain) => chain.sheet(),
                None => self.campaign.as_ref().map_or(&self.sheet, |campaign| {
                    campaign
                        .team
                        .as_ref()
                        .map_or(&campaign.sheet, |team| &team.sheet)
                }),
            },
        };
        pages::submit(
            &self.screen,
            self.skin.space().size,
            [
                sheet,
                &self.faces[ROWS],
                &self.faces[BODY],
                &self.faces[TITLE],
            ],
        );
    }
}
