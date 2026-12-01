//! Wipeout Pure's SINGLE PLAYER chain as a state machine: which screen the
//! player is on, what it lists, and what a choice does.
//!
//! The order of the screens is the disc's (`oag_tables::pure_flow`, read off the
//! screens' own redirects); what each lists is the campaign data
//! (`oag_game::campaign::pure_list`) against the profile's medals. The last
//! screen before `Team Selection` names an event, and that event is the same
//! [`oag_tables::race_campaign::Cell`] a Pulse grid is made of, so it launches
//! and records through the campaign's own path.
//!
//! **Free Play** is the one mode that is not a medal event: the disc names it
//! and its results screen ("Free play session results"), and no medal law
//! reaches it. It races the chosen circuit and class as a single race whose
//! cell cannot award a medal and is not recorded (chosen, not measured).

use oag_tables::pure_ai_stats::PureClass;
use oag_tables::pure_campaign::{self, Event, EventKind, Progress};
use oag_tables::pure_flow::{Flow, Step};
use oag_tables::race_campaign::Medal;
use oag_ui_screens::pure_chain::{Row, Status};

use super::pure_list::{Names, PureCampaign};

/// The screen the live main page replaces and a compare still draws.
const MAIN_MENU: &str = "Main Menu";

/// What `Single Player`'s mode names do. Literal disc idstrings: the ground
/// truth holds the five authored modes to this table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeKind {
    /// `Arcade`: a single race.
    Arcade,
    /// `Tournament`.
    Tournament,
    /// `Time Trial`.
    TimeTrial,
    /// `Zone`.
    Zone,
    /// `Free Play`.
    FreePlay,
}

impl ModeKind {
    /// The mode a `Single Player` entry names.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "Arcade" => Some(Self::Arcade),
            "Tournament" => Some(Self::Tournament),
            "Time Trial" => Some(Self::TimeTrial),
            "Zone" => Some(Self::Zone),
            "Free Play" => Some(Self::FreePlay),
            _ => None,
        }
    }

    /// The kind of event this mode's last screen picks. Free Play picks a
    /// circuit off the same list a single race does, for its gate alone.
    fn event_kind(self) -> EventKind {
        match self {
            Self::Arcade | Self::FreePlay => EventKind::Race,
            Self::Tournament => EventKind::Tournament,
            Self::TimeTrial => EventKind::TimeTrial,
            Self::Zone => EventKind::Zone,
        }
    }
}

/// What a confirm did.
#[derive(Debug, Clone, PartialEq)]
pub enum Chosen {
    /// The chain is on its next screen.
    Advanced,
    /// The row is locked (or names nothing): nothing happened.
    Refused,
    /// The chain is done and `Team Selection` follows: this event's cell
    /// launches. A Free Play race is an event whose targets cannot be met
    /// ([`pure_campaign::is_free_play`]).
    Start(Box<Event>),
}

/// One screen's worth of rows, already worded.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// The screen's title, from the string table under the screen's authored name.
    pub title: String,
    /// What has been chosen so far, in the player's words.
    pub context: String,
    /// The distance between two rows ([`oag_title::FlowFiles::row_pitch`]).
    pub pitch: f32,
    /// The strip the rows are shown in, from the screen's `<Viewport>`.
    pub rows_height: Option<u16>,
    /// The rows.
    pub rows: Vec<Row>,
}

/// What the profile holds, as the rows read it.
#[expect(
    missing_debug_implementations,
    reason = "holds a lookup closure, which has no Debug"
)]
pub struct Profile<'a> {
    /// The best medal a named event holds.
    pub medal_of: &'a dyn Fn(&str) -> Option<Medal>,
    /// `--unlock-all`: every gate open, every class offered.
    pub unlock_all: bool,
    /// The classes a fresh profile offers (`Campaign::classes_at_start`).
    pub classes_at_start: Option<&'a [&'a str]>,
}

/// The chain, between `Single Player` and `Team Selection`.
#[derive(Debug, Clone)]
pub struct Chain {
    campaign: PureCampaign,
    flow: Flow,
    at: Step,
    trail: Vec<Step>,
    mode: usize,
    class: PureClass,
    league: usize,
}

impl Chain {
    /// A chain on `Single Player`, with `class` as the class it will offer
    /// first.
    #[must_use]
    pub fn new(campaign: PureCampaign, flow: Flow, class: PureClass) -> Self {
        Self {
            campaign,
            flow,
            at: Step::Mode,
            trail: Vec::new(),
            mode: 0,
            class,
            league: 0,
        }
    }

    /// The modes `Single Player` lists, by their disc idstrings.
    #[must_use]
    pub fn modes(&self) -> &[String] {
        &self.flow.modes
    }

    /// The screen the player is on.
    #[must_use]
    pub fn at(&self) -> Step {
        self.at
    }

    /// The class last chosen.
    #[must_use]
    pub fn class(&self) -> PureClass {
        self.class
    }

    /// The row tag of the class last chosen, on `Class Selection`.
    #[must_use]
    pub fn class_tag(&self) -> Option<usize> {
        self.flow
            .classes
            .iter()
            .position(|name| name == self.class.title())
    }

    /// The campaign data behind the rows.
    #[must_use]
    pub fn campaign(&self) -> &PureCampaign {
        &self.campaign
    }

    /// The mode chosen on `Single Player`, by its disc idstring.
    #[must_use]
    pub fn mode_name(&self) -> &str {
        self.flow.modes.get(self.mode).map_or("", String::as_str)
    }

    fn mode_kind(&self) -> Option<ModeKind> {
        self.flow.modes.get(self.mode).and_then(|m| ModeKind::of(m))
    }

    /// The classes the profile may choose: every class under `--unlock-all` or a
    /// title that gates none; else those a fresh profile offers, and each later
    /// class once the one before it holds a medal in any tournament.
    ///
    /// **The opening rule for the later three is chosen, not measured.** The
    /// original hides them in code (`Unlock Flash Class`, `Unlock Rapier
    /// Class`, `Unlock Phantom Class` are its reward names, `0x08a7c820`..);
    /// the trigger was not found. It follows the shape of the disc's own
    /// `Tournament="Alpha" class="asSelected" medal="Any"` rows.
    #[must_use]
    pub fn classes_offered(&self, profile: &Profile<'_>) -> Vec<PureClass> {
        let Some(open) = profile.classes_at_start.filter(|_| !profile.unlock_all) else {
            return PureClass::ALL.to_vec();
        };
        let mut offered: Vec<PureClass> = Vec::new();
        for class in PureClass::ALL {
            let starts = open.contains(&class.title());
            let earned = offered.last().is_some_and(|before| {
                self.campaign.definition.tournaments.iter().any(|t| {
                    (profile.medal_of)(&pure_campaign::tournament_event_name(
                        &t.name,
                        before.title(),
                    ))
                    .is_some()
                })
            });
            if starts || earned {
                offered.push(class);
            }
        }
        offered
    }

    fn progress<'a>(&self, profile: &'a Profile<'a>) -> Progress<'a> {
        Progress {
            class: self.class.title(),
            medal_count: self.campaign.medal_count(profile.medal_of),
            medal_of: profile.medal_of,
        }
    }

    fn events_of(&self, kind: EventKind) -> Vec<Event> {
        self.campaign
            .events(self.class)
            .into_iter()
            .filter(|event| event.kind == kind)
            .collect()
    }

    /// The row for an event the profile has opened, with its medal when
    /// `show_medal`; `None` for one it has not, which the original does not list
    /// (a fresh profile's `Tournament Selection` offers Alpha alone).
    fn event_row(
        &self,
        label: String,
        tag: usize,
        event: &Event,
        profile: &Profile<'_>,
        names: &Names<'_>,
        show_medal: bool,
    ) -> Option<Row> {
        let progress = self.progress(profile);
        if !(profile.unlock_all || pure_campaign::all_met(&event.unlocks, &progress)) {
            return None;
        }
        let held = (profile.medal_of)(&event.name).filter(|_| show_medal);
        Some(match held {
            Some(medal) => Row::event(
                label,
                tag,
                Status::Medal(medal),
                names.words.medal(medal).to_string(),
            ),
            None => Row::event(label, tag, Status::Open, String::new()),
        })
    }

    /// The disc's `Main Menu` screen as rows: its `Mode` entries in file order, each with the
    /// description the string table holds under `Text->Main Menu->Mode->ROW`. The chain never
    /// stands on it (the live main page is `menu.toml`'s, ADR-0066), so this is what a compare
    /// still of the original's screen draws.
    #[must_use]
    pub fn main_view(&self, names: &Names<'_>) -> View {
        let rows = self
            .flow
            .main_modes
            .iter()
            .enumerate()
            .map(|(tag, mode)| {
                Row::event((names.name_of)(mode), tag, Status::Open, String::new())
                    .described((names.describe)(MAIN_MENU, "Mode", mode))
            })
            .collect();
        View {
            title: (names.name_of)(MAIN_MENU),
            context: String::new(),
            pitch: 0.0,
            rows_height: None,
            rows,
        }
    }

    /// The screen the player is on, as rows.
    #[must_use]
    pub fn view(&self, profile: &Profile<'_>, names: &Names<'_>) -> View {
        let say = names.name_of;
        let screen = self.at.screen();
        let note = |item: &str, value: &str| (names.describe)(screen, item, value);
        let mode_name = self
            .flow
            .modes
            .get(self.mode)
            .map_or(String::new(), |m| say(m));
        let class_name = say(self.class.title());
        let mut context = Vec::new();
        let rows = match self.at {
            Step::Mode => self
                .flow
                .modes
                .iter()
                .enumerate()
                .map(|(tag, mode)| {
                    Row::event(say(mode), tag, Status::Open, String::new())
                        .described(note("Mode", mode))
                })
                .collect(),
            Step::Class => {
                context.push(mode_name);
                let offered = self.classes_offered(profile);
                self.flow
                    .classes
                    .iter()
                    .enumerate()
                    .filter(|(_, name)| offered.iter().any(|c| c.title() == name.as_str()))
                    .map(|(tag, name)| {
                        Row::event(say(name), tag, Status::Open, String::new())
                            .described(note("Class", name))
                    })
                    .collect()
            }
            Step::League => {
                context.extend([mode_name, class_name]);
                let progress = self.progress(profile);
                self.campaign
                    .definition
                    .leagues
                    .iter()
                    .enumerate()
                    .filter(|(_, league)| {
                        profile.unlock_all || pure_campaign::all_met(&league.unlocks, &progress)
                    })
                    .map(|(tag, league)| {
                        Row::event(say(&league.name), tag, Status::Open, String::new())
                            .described(note("League", &league.name))
                    })
                    .collect()
            }
            Step::Tournament => {
                context.extend([mode_name, class_name]);
                self.events_of(EventKind::Tournament)
                    .iter()
                    .enumerate()
                    .filter_map(|(tag, event)| {
                        let described = note("Tournament", &event.subject);
                        self.event_row(say(&event.subject), tag, event, profile, names, true)
                            .map(|row| row.described(described))
                    })
                    .collect()
            }
            Step::Track => {
                let league = self.campaign.definition.leagues.get(self.league);
                context.extend([mode_name, class_name]);
                if let Some(league) = league {
                    context.push(say(&league.name));
                }
                let kind = self
                    .mode_kind()
                    .map_or(EventKind::Race, ModeKind::event_kind);
                let events = self.events_of(kind);
                league
                    .map(|league| league.tracks.as_slice())
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .filter_map(|(tag, track)| {
                        // A Free Play row has no medal of its own; the race
                        // event only carries the circuit's gate.
                        let event = events.iter().find(|e| &e.subject == track)?;
                        let show = self.mode_kind() != Some(ModeKind::FreePlay);
                        let described = note("Track", track);
                        self.event_row(say(track), tag, event, profile, names, show)
                            .map(|row| row.described(described))
                    })
                    .collect()
            }
            Step::ZoneTrack => {
                context.push(mode_name);
                pure_campaign::zone_events(&self.campaign.definition, &self.campaign.stats)
                    .iter()
                    .enumerate()
                    .filter_map(|(tag, event)| {
                        let described = note("Track", &event.subject);
                        self.event_row(say(&event.subject), tag, event, profile, names, true)
                            .map(|row| row.described(described))
                    })
                    .collect()
            }
            Step::Team | Step::Launch => Vec::new(),
        };
        View {
            title: say(self.at.screen()),
            context: context.join("  -  "),
            pitch: 0.0,
            rows_height: None,
            rows,
        }
    }

    /// Chooses row `tag` on the current screen.
    pub fn choose(&mut self, tag: usize, profile: &Profile<'_>) -> Chosen {
        match self.at {
            Step::Mode => {
                if self.flow.modes.get(tag).is_none() {
                    return Chosen::Refused;
                }
                self.mode = tag;
                self.advance()
            }
            Step::Class => {
                let Some(class) = self
                    .flow
                    .classes
                    .get(tag)
                    .and_then(|name| PureClass::ALL.into_iter().find(|c| c.title() == name))
                else {
                    return Chosen::Refused;
                };
                if !self.classes_offered(profile).contains(&class) {
                    return Chosen::Refused;
                }
                self.class = class;
                self.advance()
            }
            Step::League => {
                let progress = self.progress(profile);
                let Some(league) = self.campaign.definition.leagues.get(tag) else {
                    return Chosen::Refused;
                };
                if !(profile.unlock_all || pure_campaign::all_met(&league.unlocks, &progress)) {
                    return Chosen::Refused;
                }
                self.league = tag;
                self.advance()
            }
            Step::Tournament | Step::Track | Step::ZoneTrack => self.choose_event(tag, profile),
            Step::Team | Step::Launch => Chosen::Refused,
        }
    }

    fn choose_event(&mut self, tag: usize, profile: &Profile<'_>) -> Chosen {
        let progress = self.progress(profile);
        let kind = self
            .mode_kind()
            .map_or(EventKind::Race, ModeKind::event_kind);
        let event = match self.at {
            Step::Tournament => self.events_of(EventKind::Tournament).get(tag).cloned(),
            Step::ZoneTrack => {
                pure_campaign::zone_events(&self.campaign.definition, &self.campaign.stats)
                    .get(tag)
                    .cloned()
            }
            _ => {
                let track = self
                    .campaign
                    .definition
                    .leagues
                    .get(self.league)
                    .and_then(|league| league.tracks.get(tag))
                    .cloned();
                track.and_then(|track| {
                    self.events_of(kind)
                        .into_iter()
                        .find(|e| e.subject == track)
                })
            }
        };
        let Some(event) = event else {
            return Chosen::Refused;
        };
        if !(profile.unlock_all || pure_campaign::all_met(&event.unlocks, &progress)) {
            return Chosen::Refused;
        }
        if self.mode_kind() == Some(ModeKind::FreePlay) {
            return Chosen::Start(Box::new(pure_campaign::free_play_event(
                &event.subject,
                self.class,
            )));
        }
        Chosen::Start(Box::new(event))
    }

    fn advance(&mut self) -> Chosen {
        let mode = self.flow.modes.get(self.mode).cloned().unwrap_or_default();
        match self.flow.next(self.at, &mode) {
            Ok(Some(next)) => {
                self.trail.push(self.at);
                self.at = next;
                Chosen::Advanced
            }
            _ => Chosen::Refused,
        }
    }

    /// Steps back one screen; `false` when the chain is on its first and
    /// should close.
    pub fn back(&mut self) -> bool {
        match self.trail.pop() {
            Some(previous) => {
                self.at = previous;
                true
            }
            None => false,
        }
    }

    /// Puts the chain on the screen that picked `event` (a race ended, or the
    /// team screen was backed out of), with the cursor to be put on it by the
    /// caller.
    pub fn return_to(&mut self, event: &Event) {
        let kind = match event.kind {
            EventKind::Tournament => Step::Tournament,
            EventKind::Zone => Step::ZoneTrack,
            EventKind::Race | EventKind::TimeTrial => Step::Track,
        };
        if let Some(class) = event.class {
            self.class = class;
        }
        if kind == Step::Track
            && let Some(index) = self
                .campaign
                .definition
                .leagues
                .iter()
                .position(|league| league.tracks.contains(&event.subject))
        {
            self.league = index;
        }
        let want = match event.kind {
            EventKind::Tournament => "Tournament",
            EventKind::Zone => "Zone",
            EventKind::Race if pure_campaign::is_free_play(&event.name) => "Free Play",
            EventKind::Race => "Arcade",
            EventKind::TimeTrial => "Time Trial",
        };
        if let Some(mode) = self.flow.modes.iter().position(|m| m == want) {
            self.mode = mode;
        }
        // Rebuild the trail by walking the route up to `kind`.
        self.at = Step::Mode;
        self.trail.clear();
        if let Some(mode) = self.flow.modes.get(self.mode).cloned()
            && let Ok(route) = self.flow.route(&mode)
        {
            for step in route {
                if step == kind {
                    self.trail.push(self.at);
                    self.at = step;
                    break;
                }
                self.trail.push(self.at);
                self.at = step;
            }
        }
    }

    /// The row tag on the current screen that `event` is, for the cursor.
    #[must_use]
    pub fn tag_of(&self, event: &Event) -> Option<usize> {
        match self.at {
            Step::Tournament => self
                .events_of(EventKind::Tournament)
                .iter()
                .position(|e| e.name == event.name),
            Step::ZoneTrack => {
                pure_campaign::zone_events(&self.campaign.definition, &self.campaign.stats)
                    .iter()
                    .position(|e| e.name == event.name)
            }
            Step::Track => self
                .campaign
                .definition
                .leagues
                .get(self.league)
                .and_then(|league| league.tracks.iter().position(|t| *t == event.subject)),
            _ => None,
        }
    }
}

impl Chain {
    /// What the right-hand side of the screen shows while row `tag` is under the
    /// cursor: `None` for a screen that authors nothing there (`Single Player`)
    /// or a row that names nothing.
    #[must_use]
    pub fn art_key(&self, tag: usize) -> Option<super::pure_art::Key> {
        use super::pure_art::Key;
        let definition = &self.campaign.definition;
        let entry = |location: &str, zone: bool, track: Option<&str>| {
            (!location.is_empty()).then(|| Key::Entry {
                location: location.to_string(),
                zone,
                track: track.map(str::to_string),
            })
        };
        let track_location = |name: &str| {
            definition
                .tracks
                .iter()
                .find(|track| track.name == name)
                .map(|track| track.location.as_str())
        };
        match self.at {
            Step::Class => self.flow.classes.get(tag).cloned().map(Key::Class),
            Step::League => entry(&definition.leagues.get(tag)?.location, false, None),
            Step::Tournament => {
                let event = self.events_of(EventKind::Tournament).into_iter().nth(tag)?;
                let series = definition
                    .tournaments
                    .iter()
                    .find(|series| series.name == event.subject)?;
                entry(&series.location, false, None)
            }
            Step::Track => {
                let track = definition.leagues.get(self.league)?.tracks.get(tag)?;
                entry(track_location(track)?, false, Some(track))
            }
            Step::ZoneTrack => {
                let events =
                    pure_campaign::zone_events(&self.campaign.definition, &self.campaign.stats);
                let track = &events.get(tag)?.subject;
                entry(track_location(track)?, true, Some(track))
            }
            Step::Mode | Step::Team | Step::Launch => None,
        }
    }
}

/// Chooses row `tag` on the screen the chain is on, against what `records`
/// hold.
pub fn choose(
    chain: &mut Chain,
    tag: usize,
    title: &oag_title::Title,
    records: &crate::records::Store,
) -> Chosen {
    let medal_of = crate::unlock::campaign_medal_of(
        records,
        title.name,
        oag_tables::race_campaign::MedalTiers::standard(),
    );
    chain.choose(
        tag,
        &Profile {
            medal_of: &medal_of,
            unlock_all: crate::unlock::unlock_all(),
            classes_at_start: title.campaign.classes_at_start,
        },
    )
}

/// The screen the chain is on as the player sees it: the disc's names
/// upper-cased as the menus' own rows are, the profile's medals read from
/// `records`.
#[must_use]
pub fn present(
    chain: &Chain,
    strings: &oag_ui::language::StringTable,
    title: &oag_title::Title,
    records: &crate::records::Store,
) -> View {
    present_with(strings, title, records, |profile, names| {
        chain.view(profile, names)
    })
}

/// The disc's `Main Menu` screen ([`Chain::main_view`]) worded the way [`present`] words the
/// chain's.
#[must_use]
pub fn present_main(
    chain: &Chain,
    strings: &oag_ui::language::StringTable,
    title: &oag_title::Title,
    records: &crate::records::Store,
) -> View {
    present_with(strings, title, records, |_, names| chain.main_view(names))
}

fn present_with(
    strings: &oag_ui::language::StringTable,
    title: &oag_title::Title,
    records: &crate::records::Store,
    build: impl FnOnce(&Profile<'_>, &Names<'_>) -> View,
) -> View {
    let say = |name: &str| strings.get(name).unwrap_or(name).to_uppercase();
    let describe = |screen: &str, item: &str, value: &str| {
        strings
            .get(&format!("Text->{screen}->{item}->{value}"))
            .unwrap_or_default()
            .to_string()
    };
    let words = super::pure_list::wording(strings);
    let medal_of = crate::unlock::campaign_medal_of(
        records,
        title.name,
        oag_tables::race_campaign::MedalTiers::standard(),
    );
    let profile = Profile {
        medal_of: &medal_of,
        unlock_all: crate::unlock::unlock_all(),
        classes_at_start: title.campaign.classes_at_start,
    };
    let mut view = build(
        &profile,
        &Names {
            name_of: &say,
            words: &words,
            describe: &describe,
        },
    );
    view.pitch = title
        .campaign
        .flow
        .map_or(0.0, |flow| f32::from(flow.row_pitch));
    view
}

#[cfg(test)]
mod tests;
