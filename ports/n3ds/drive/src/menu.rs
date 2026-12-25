//! The console's menus: the shared `assets/ui/menu.toml`, less what `menu-support.txt` lists as
//! not served, through `oag_ui::menu`. What the rows offer is what the data folder holds
//! (`choices.txt`, written by the converter).
//!
//! The disc's own menu frame, backdrop and menu face are loaded by `oag-game`, which a port
//! does not link: the page is drawn in the HUD's faces over a dimmed grid until that loader
//! moves (ADR-0133).

use oag_core::buttons::Input;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::{
    Choice as Row, Definition, For, Frame, Menu, MenuEvent, Skin, Support, Value, ValueSource,
    draw_list,
};

use crate::field::Choice;
use crate::screens::Overlay;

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
    let support = parsed(support)?;
    let target = For {
        title,
        platform: oag_assets::Platform::Psp,
        updated: false,
    };
    let mut definition =
        Definition::built_in_for(strings, Some(target)).map_err(|e| e.to_string())?;
    definition.adapt_to_host(title, &support);
    Ok(definition)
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
    let mut definition = tree(support, strings, title)?;
    definition.open_on_pause_screen(pause, mode, strings);
    definition.adapt_to_host(title, &parsed(support)?);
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

/// One entry of `choices.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub label: String,
    /// A circuit's `.vex` entry; empty for the rest.
    pub entry: String,
}

/// What the data folder can race.
#[derive(Debug, Default)]
pub struct Offer {
    /// Whose disc the folder was made from; [`Offer::parse`] refuses one without it.
    title: Option<&'static oag_title::Title>,
    /// The MODE row's, as the desktop offers them for this disc.
    pub modes: Vec<oag_race::Mode>,
    /// The disc's `Eliminations` list, the KILLS row's.
    pub kills: Vec<Item>,
    pub circuits: Vec<Item>,
    pub teams: Vec<Item>,
    pub classes: Vec<Item>,
    /// The disc's own values of the `Weapons` list, `On` and `Off`.
    pub weapons: Vec<Item>,
    /// The folder's `weapon-mods.txt`, set by the host after [`Offer::parse`].
    pub tuning: crate::tuning::Tuning,
}

impl Offer {
    /// # Errors
    ///
    /// A line that is not `kind`, id, name (and a circuit's entry), tab-separated, or a kind
    /// with no line.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut offer = Self::default();
        for line in text.lines().filter(|line| !line.is_empty()) {
            let mut parts = line.split('\t');
            let (Some(kind), Some(id), Some(label)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(format!("choices.txt: {line}"));
            };
            let item = Item {
                id: id.to_string(),
                label: label.to_string(),
                entry: parts.next().unwrap_or_default().to_string(),
            };
            match kind {
                "mode" => offer.modes.push(
                    oag_race::Mode::from_name(&item.id)
                        .ok_or_else(|| format!("choices.txt: {line}"))?,
                ),
                "title" => {
                    offer.title = Some(
                        oag_source::title::ALL
                            .into_iter()
                            .find(|title| title.name == item.id)
                            .ok_or_else(|| format!("choices.txt: {line}"))?,
                    );
                }
                "kills" => offer.kills.push(item),
                "circuit" => offer.circuits.push(item),
                "team" => offer.teams.push(item),
                "class" => offer.classes.push(item),
                "weapons" => offer.weapons.push(item),
                _ => return Err(format!("choices.txt: {line}")),
            }
        }
        if offer.title.is_none()
            || offer.circuits.is_empty()
            || offer.modes.is_empty()
            || offer.kills.is_empty()
            || offer.teams.is_empty()
            || offer.classes.is_empty()
            || offer.weapons.is_empty()
        {
            return Err("choices.txt offers no race".to_string());
        }
        Ok(offer)
    }

    /// Whose disc the folder was made from.
    #[must_use]
    pub fn title(&self) -> &'static oag_title::Title {
        self.title
            .expect("`parse` refuses a folder without a title")
    }

    /// The circuit, team and class the menu opens on.
    #[must_use]
    pub fn first(&self) -> Pick {
        Pick {
            mode: self.modes[0].name().to_string(),
            kills: self.kills[0].id.clone(),
            circuit: self.circuits[0].id.clone(),
            team: self.teams[0].id.clone(),
            class: self.classes[0].id.clone(),
            weapons: self.weapons[0].id.clone(),
            driver: "original".to_string(),
            difficulty: oag_ai::Difficulty::default().name().to_string(),
        }
    }
}

/// What is picked, by the ids the data folder's files are named after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    /// The MODE row's token.
    pub mode: String,
    /// The KILLS row's value.
    pub kills: String,
    pub circuit: String,
    pub team: String,
    pub class: String,
    /// `On` or `Off`.
    pub weapons: String,
    /// The AI DRIVER row's token.
    pub driver: String,
    /// The AI DIFFICULTY row's token.
    pub difficulty: String,
}

impl Pick {
    #[must_use]
    pub fn choice(&self, offer: &Offer) -> Choice {
        let entry = offer
            .circuits
            .iter()
            .find(|c| c.id == self.circuit)
            .map_or_else(String::new, |c| c.entry.clone());
        let mode = self.mode();
        Choice {
            mode,
            track: entry,
            team: self.team.clone(),
            class: mode
                .fixed_class()
                .map_or_else(|| self.class.clone(), |class| class.as_str().to_uppercase()),
            kill_target: self.kills.parse().ok(),
            weapons: self.weapons != "Off",
            ai_ours: oag_raceplay::ai_driver::setting_is_ours(&self.driver),
            difficulty: oag_ai::Difficulty::from_name(&self.difficulty).unwrap_or_default(),
            tuning: offer.tuning.clone(),
        }
    }

    #[must_use]
    pub fn mode(&self) -> oag_race::Mode {
        oag_race::Mode::from_name(&self.mode).unwrap_or_default()
    }

    /// What names this race's speed plans ([`crate::plans::parts`]).
    #[must_use]
    pub fn plans_parts(&self) -> [&str; 5] {
        crate::plans::parts(
            &self.circuit,
            &self.class,
            &self.team,
            self.mode(),
            &self.weapons,
        )
    }

    #[must_use]
    pub fn plans_file(&self) -> String {
        format!("plans/{}.bin", self.plans_parts().join("-"))
    }
}

/// The AI DRIVER row's values for a race of `class`.
fn drivers(title: &'static oag_title::Title, mode: oag_race::Mode, class: &str) -> Vec<Row> {
    oag_raceplay::ai_driver::driver_choices(title, mode, class)
}

pub struct Front {
    menu: Menu,
    skin: Skin,
    pick: Pick,
    title: &'static oag_title::Title,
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
        let mut menu = Menu::new(tree(SUPPORT, strings, offer.title())?);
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
        menu.supply(
            ValueSource::AiDrivers,
            &drivers(offer.title(), pick.mode(), &pick.class),
        );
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
        menu.settle();
        let skin = Skin::new(
            oag_pulse::frontend::MENU_SKIN,
            oag_display::space::Space::PSP,
            line_height,
        );
        Ok(Self {
            menu,
            skin,
            pick: pick.clone(),
            title: offer.title(),
        })
    }

    fn supply_drivers(&mut self) {
        let drivers = drivers(self.title, self.pick.mode(), &self.pick.class);
        self.menu.supply(ValueSource::AiDrivers, &drivers);
    }

    /// The page as it stands, for a port that draws it over the disc's own frame.
    pub fn menu_mut(&mut self) -> &mut Menu {
        &mut self.menu
    }

    /// One frame's presses; `Some` when START is taken.
    pub fn update(&mut self, input: &mut Input) -> Option<Pick> {
        self.skin.tick_pulse(1.0 / 60.0);
        for event in self.menu.update(input) {
            match event {
                MenuEvent::Changed {
                    setting,
                    value: Value::Text(value),
                } => match setting.as_str() {
                    "race.mode" => {
                        self.pick.mode = value;
                        self.supply_drivers();
                    }
                    "race.class" => {
                        self.pick.class = value;
                        self.supply_drivers();
                    }
                    "race.kill_target" => self.pick.kills = value,
                    "ai.driver" => self.pick.driver = value,
                    "ai.difficulty" => self.pick.difficulty = value,
                    "race.team" => self.pick.team = value,
                    "race.weapons" => self.pick.weapons = value,
                    "race.track" => self.pick.circuit = value,
                    _ => {}
                },
                MenuEvent::Fired(_) | MenuEvent::Launch(_) => return Some(self.pick.clone()),
                _ => {}
            }
        }
        None
    }

    /// The page over the race behind it; `measure` is the rows' face's.
    #[must_use]
    pub fn overlay(&self, measure: &dyn Fn(&str) -> f32) -> Overlay {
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
        Overlay { rows, large }
    }
}
