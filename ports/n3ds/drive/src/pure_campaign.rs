//! Wipeout Pure's `SINGLE PLAYER` chain on a console: the disc's screens as the desktop walks
//! them (`oag_raceplay::campaign::pure_chain`), filled off the card's records and drawn by
//! `oag_ui_screens::pure_chain`, with the art and the description of the row under the cursor.
//! The event the last screen names is the port's to race, after `Team Selection`.
//!
//! Only the row's own art is held, and it is read when the cursor has rested on the row for
//! [`ART_REST`] frames: a console reads its disc on the thread that draws.

use crate::track_select::{Card, cards_below};
use oag_assets::Archives;
use oag_core::buttons::Input;
use oag_hud::sprite::Sheet;
use oag_raceplay::campaign::pure_art::{self, Fills, Key, arrival_draws};
use oag_raceplay::campaign::pure_chain::{self, Chain, Chosen};
use oag_raceplay::campaign::pure_list;
use oag_records::Store;
use oag_tables::pure_ai_stats::PureClass;
use oag_tables::pure_campaign::Event;
use oag_tables::pure_flow::Step;
use oag_tables::race_campaign::Difficulty;
use oag_title::Title;
use oag_ui::font::{Atlas, Pens};
use oag_ui::frontend::{Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui::menu::{Frame, Skin};
use oag_ui_screens::campaign::footer::{
    NavigationLegend, Prompts, TickerLayout, description_draws,
};
use oag_ui_screens::picker::FaceScales;
use oag_ui_screens::picker::slideshow::Slideshow;
use oag_ui_screens::pure_chain::{self as screen, Choice};
use oag_ui_screens::shell::fonts::description_ink;
use oag_ui_screens::shell::screens::read_ticker;

/// Frames a row is rested on before its art is read, so that holding a direction reads
/// nothing. Chosen.
pub const ART_REST: u32 = 6;

/// The rung a Pure event is raced at: it authors none, and the medal of a race on no rung is
/// judged on this one (`docs/ghidra/functions/psp-pulse-usa/race-campaign.md`).
pub const RUNG: Difficulty = Difficulty::Medium;

/// What a frame's presses asked for.
pub enum Outcome {
    Stay,
    /// Back off `Single Player`: the menu again.
    Closed,
    /// The last screen named an event.
    Start(Box<Event>),
}

/// What the front end draws the chain with.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub skin: &'a Skin,
    pub frame: &'a Frame,
    pub legend: Option<&'a NavigationLegend>,
    pub rows: &'a Atlas,
    /// The description's face, where the title has one.
    pub small: Option<&'a Atlas>,
    pub pens: Pens,
}

pub struct Campaign {
    title: &'static Title,
    chain: Chain,
    choice: Choice,
    strings: StringTable,
    records: Store,
    archives: Archives,
    globals: Vec<(String, String)>,
    /// The menu's sheet, which the frame and the footer are cut from.
    base: Sheet,
    /// The stills of the art last read, each a texture of its own in rows below `base`.
    cards: Vec<(String, Card)>,
    /// Moves with every change of `cards`, which a port then uploads.
    art_revision: u32,
    ticker: Option<TickerLayout>,
    fills: Fills,
    /// The screen and row under the cursor.
    at: Option<(Step, usize)>,
    rested: u32,
    /// The row's art once read: `None` where the row has none.
    art: Option<Slideshow>,
    read: bool,
    since: f32,
    typed: f32,
    /// What the art reads had to say.
    report: Vec<String>,
}

impl Campaign {
    /// The chain of the source at `source`, on `Single Player`. `layout` is the loaded menu's,
    /// `records` what the card holds.
    ///
    /// # Errors
    ///
    /// The disc's campaign or screens do not read.
    pub fn open(
        source: &str,
        title: &'static Title,
        layout: &crate::shell::Layout,
        strings: &StringTable,
        records: Store,
    ) -> Result<(Self, Vec<String>), String> {
        let mut report = Vec::new();
        let base = crate::shell::menu_sheet(source, title, &mut report)?;
        let mut archives = Archives::open(source, title).map_err(|e| format!("the disc: {e}"))?;
        let campaign = pure_list::load(&mut archives, title)
            .map_err(|e| format!("the campaign's events: {e:#}"))?;
        let flow = pure_list::load_flow(&mut archives, title)
            .map_err(|e| format!("the campaign's screens: {e:#}"))?;
        let ticker = title.front_end.and_then(|front_end| {
            let blob = archives.read_name(front_end.root).ok()?;
            let xml = oag_tables::fexml::text(&blob).ok()?;
            let globals = layout.globals.iter().cloned().collect();
            read_ticker(Some(&xml), &globals)
        });
        let fills = Fills::of(&campaign, title.name, records.rows());
        // Every opening is the first screen on its first row, as the original's is.
        let chain = Chain::new(campaign, flow, PureClass::ALL[0]);
        let choice = Choice::new(String::new(), String::new(), 0.0, Vec::new());
        let mut open = Self {
            title,
            chain,
            choice,
            strings: strings.clone(),
            records,
            archives,
            globals: layout.globals.clone(),
            base,
            cards: Vec::new(),
            art_revision: 0,
            ticker,
            fills,
            at: None,
            rested: 0,
            art: None,
            read: false,
            since: 0.0,
            typed: 0.0,
            report: Vec::new(),
        };
        open.rebuild();
        Ok((open, report))
    }

    /// The screen the chain stands on, as the desktop names it.
    #[must_use]
    pub fn screen(&self) -> Step {
        self.chain.at()
    }

    /// The rows of the screen.
    #[must_use]
    pub fn rows(&self) -> &[screen::Row] {
        self.choice.rows()
    }

    /// Lands on the screen that picked the event named `name`, as `Team Selection`'s Back
    /// does, the cursor on the first row.
    pub fn return_to(&mut self, name: &str) {
        if let Some(event) = self.chain.campaign().event_named(name) {
            self.chain.return_to(&event);
            self.rebuild();
        }
    }

    fn rebuild(&mut self) {
        let view = pure_chain::present(&self.chain, &self.strings, self.title, &self.records);
        self.choice = Choice::new(view.title, view.context, view.pitch, view.rows)
            .with_strip(view.rows_height);
        self.at = None;
        self.follow();
    }

    /// Drops the art when the screen or row under the cursor is another one.
    fn follow(&mut self) {
        let at = self
            .choice
            .selected_row()
            .map(|row| (self.chain.at(), row.tag));
        if at == self.at {
            return;
        }
        self.at = at;
        self.rested = 0;
        self.read = false;
        self.typed = 0.0;
        // The old stills stay where they are, undrawn: a step uploads nothing.
        self.art = None;
    }

    /// One frame's presses, where Circle is the button that leaves: a port exchanges the
    /// buttons for its MENU BACK row before any page reads them.
    pub fn update(&mut self, input: &mut Input, skin: &Skin) -> Outcome {
        for event in self.choice.update(input) {
            match event {
                screen::Event::Moved => {}
                screen::Event::Back => {
                    if !self.chain.back() {
                        return Outcome::Closed;
                    }
                    self.rebuild();
                }
                screen::Event::Confirmed(tag) => {
                    match pure_chain::choose(&mut self.chain, tag, self.title, &self.records) {
                        Chosen::Refused => {}
                        Chosen::Advanced => self.rebuild(),
                        Chosen::Start(event) => return Outcome::Start(event),
                    }
                }
            }
        }
        self.choice.follow(skin, crate::TICK_SECONDS);
        self.follow();
        self.since += crate::TICK_SECONDS;
        self.typed += crate::TICK_SECONDS;
        self.rested += 1;
        if !self.read && self.rested >= ART_REST {
            self.read_art();
        }
        Outcome::Stay
    }

    /// Reads the art of every row of every screen the records open, so that a folder maker
    /// records what the console will read. Returns how many rows had art; the chain ends
    /// where it started.
    pub fn read_every_art(&mut self) -> usize {
        let mut read = 0;
        let tags: Vec<usize> = self.choice.rows().iter().map(|row| row.tag).collect();
        for tag in tags {
            self.at = Some((self.chain.at(), tag));
            self.art = None;
            self.read_art();
            read += usize::from(self.art.is_some());
            if let Chosen::Advanced =
                pure_chain::choose(&mut self.chain, tag, self.title, &self.records)
            {
                self.rebuild();
                read += self.read_every_art();
                self.chain.back();
                self.rebuild();
            }
        }
        self.at = None;
        self.art = None;
        self.cards.clear();
        self.art_revision += 1;
        read
    }

    /// The loader lines of the art read since the last call.
    pub fn take_report(&mut self) -> Vec<String> {
        std::mem::take(&mut self.report)
    }

    fn read_art(&mut self) {
        self.read = true;
        let Some(key) = self.at.and_then(|(_, tag)| self.chain.art_key(tag)) else {
            return;
        };
        let Some(selection) = self
            .title
            .campaign
            .flow
            .map(|files| (files.selection, Step::Class.screen()))
        else {
            return;
        };
        let globals: Vec<(&str, &str)> = self
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        match pure_art::load(
            &mut self.archives,
            &key,
            selection,
            &globals,
            &self.strings,
            &mut self.report,
        ) {
            Ok(mut art) => {
                if let Key::Entry {
                    track: Some(track), ..
                } = &key
                {
                    self.fills.apply(track, &mut art.show);
                }
                self.cards = cards_below(art.stills, self.base.height, &mut self.report);
                self.art_revision += 1;
                self.art = Some(art.show);
                self.since = 0.0;
            }
            Err(error) => self.report.push(format!("art for {key:?}: {error:#}")),
        }
    }

    /// The textures the page's frame and footer are drawn from.
    #[must_use]
    pub fn sheet(&self) -> &Sheet {
        &self.base
    }

    /// The row art's stills, and a number that moves when they are others.
    #[must_use]
    pub fn art(&self) -> (&[(String, Card)], u32) {
        (&self.cards, self.art_revision)
    }

    /// The page as it stands. `placed` finds a picture on [`Self::art`] or [`Self::sheet`]; `rows` is the rows'
    /// face and `small` the description's, where it has one.
    #[must_use]
    pub fn draw(&self, look: &Look<'_>, placed: &dyn Fn(&str) -> Option<Placed>) -> Vec<Draw> {
        let Look {
            skin,
            frame,
            legend,
            rows,
            small,
            pens,
        } = *look;
        let mut layers = screen::draw_list(&self.choice, skin, frame, None, false);
        if let Some(art) = &self.art {
            layers.body.extend(arrival_draws(art, self.since, placed));
        }
        let mut list = layers.flatten();
        if let Some(legend) = legend {
            let scales = FaceScales {
                small_role: skin.small_font(),
                ..FaceScales::default()
            };
            list.extend(legend.draw_prompts(&scales, Prompts::back(true)));
        }
        if let (Some(ticker), Some(row)) = (&self.ticker, self.choice.selected_row()) {
            let measure = description_ink(rows, small, pens);
            list.extend(description_draws(
                ticker,
                &row.description,
                Some(self.typed),
                &measure,
            ));
        }
        list
    }
}
