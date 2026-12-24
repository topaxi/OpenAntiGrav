//! The race page the console opens on, through `oag_ui::menu`: what it offers is what the
//! data folder holds (`choices.txt`, written by the converter).
//!
//! The disc's own menu frame, backdrop and menu face are loaded by `oag-game`, which a port
//! does not link: the page is drawn in the HUD's faces over a dimmed grid until that loader
//! moves (ADR-0133).

use oag_core::buttons::Input;
use oag_ui::frontend::Draw;
use oag_ui::language::StringTable;
use oag_ui::menu::{
    Choice as Row, Definition, Frame, Menu, MenuEvent, Skin, Value, ValueSource, draw_list,
};

use crate::field::Choice;
use crate::screens::Overlay;

const PAGE: &str = include_str!("../menu.toml");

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
    pub circuits: Vec<Item>,
    pub teams: Vec<Item>,
    pub classes: Vec<Item>,
    /// The disc's own values of the `Weapons` list, `On` and `Off`.
    pub weapons: Vec<Item>,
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
                "circuit" => offer.circuits.push(item),
                "team" => offer.teams.push(item),
                "class" => offer.classes.push(item),
                "weapons" => offer.weapons.push(item),
                _ => return Err(format!("choices.txt: {line}")),
            }
        }
        if offer.circuits.is_empty()
            || offer.teams.is_empty()
            || offer.classes.is_empty()
            || offer.weapons.is_empty()
        {
            return Err("choices.txt offers no race".to_string());
        }
        Ok(offer)
    }

    /// The circuit, team and class the menu opens on.
    #[must_use]
    pub fn first(&self) -> Pick {
        Pick {
            circuit: self.circuits[0].id.clone(),
            team: self.teams[0].id.clone(),
            class: self.classes[0].id.clone(),
            weapons: self.weapons[0].id.clone(),
        }
    }
}

/// What is picked, by the ids the data folder's files are named after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub circuit: String,
    pub team: String,
    pub class: String,
    /// `On` or `Off`.
    pub weapons: String,
}

impl Pick {
    #[must_use]
    pub fn choice(&self, offer: &Offer) -> Choice {
        let entry = offer
            .circuits
            .iter()
            .find(|c| c.id == self.circuit)
            .map_or_else(String::new, |c| c.entry.clone());
        Choice {
            track: entry,
            team: self.team.clone(),
            class: self.class.clone(),
            weapons: self.weapons != "Off",
        }
    }

    #[must_use]
    pub fn plans_file(&self) -> String {
        format!(
            "plans/{}-{}-{}-{}.bin",
            self.circuit, self.class, self.team, self.weapons
        )
    }
}

pub struct Front {
    menu: Menu,
    skin: Skin,
    pick: Pick,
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
        let definition = Definition::parse(PAGE, strings).map_err(|e| e.to_string())?;
        let mut menu = Menu::new(definition);
        let rows = |items: &[Item]| -> Vec<Row> {
            items
                .iter()
                .map(|item| Row::labelled(&item.id, item.label.clone()))
                .collect()
        };
        menu.supply(ValueSource::SpeedClasses, &rows(&offer.classes));
        menu.supply(ValueSource::Weapons, &rows(&offer.weapons));
        menu.supply(ValueSource::Teams, &rows(&offer.teams));
        menu.supply(ValueSource::Tracks, &rows(&offer.circuits));
        for (setting, value) in [
            ("race.class", &pick.class),
            ("race.weapons", &pick.weapons),
            ("race.team", &pick.team),
            ("race.track", &pick.circuit),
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
        })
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
                    "race.class" => self.pick.class = value,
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
