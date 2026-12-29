//! The front menu a port runs before a race: what the data on the machine offers, what is
//! picked, how a row's change moves the picks, and what a settings file keeps of them.
//!
//! No drawing, input device or file is here: a port reads and writes the files and draws the
//! page (ADR-0133). The desktop supplies the same rows from its own catalogue in
//! `oag_game`, which adds unlocks, rooms and variants.

pub mod options;
pub mod tuning;

use oag_ui::language::StringTable;
use oag_ui::menu::{Choice as Row, Menu, Value, ValueSource};
use serde::{Deserialize, Serialize};

use crate::campaign::lock_line::lock_line;
use crate::campaign::unlock::Lock;
use crate::settings::{Ai, Race};
use crate::ship_select::livery_row::{hull_of, pick_on_skin_row, stored_on_skin_row};
use options::Options;
use tuning::Tuning;

/// One entry of `choices.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub label: String,
    /// A circuit's `.vex` entry; empty for the rest.
    pub entry: String,
}

/// The CIRCUIT row's lists: every race circuit, and the ones Zone is flown on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Circuits {
    pub race: Vec<Item>,
    /// Empty for a folder converted before it named them, which flies Zone from `race`.
    pub zone: Vec<Item>,
    /// Those of the two lists the profile has not opened, by id, each with what it still
    /// needs: listed, never raced.
    pub locked: Vec<(String, Lock)>,
}

impl Circuits {
    /// The list the row shows for `mode`.
    #[must_use]
    pub fn of(&self, mode: oag_race::Mode) -> &[Item] {
        if mode == oag_race::Mode::Zone && !self.zone.is_empty() {
            &self.zone
        } else {
            &self.race
        }
    }

    /// What circuit `id` still needs, where the profile has not opened it.
    #[must_use]
    pub fn lock(&self, id: &str) -> Option<&Lock> {
        self.locked
            .iter()
            .find(|(locked, _)| locked.eq_ignore_ascii_case(id))
            .map(|(_, lock)| lock)
    }

    /// The circuits of `mode`'s list a race may start on.
    pub fn open(&self, mode: oag_race::Mode) -> impl Iterator<Item = &Item> {
        self.of(mode)
            .iter()
            .filter(|item| self.lock(&item.id).is_none())
    }

    /// The CIRCUIT row's values for `mode`, a locked circuit unusable and saying why.
    fn rows(&self, mode: oag_race::Mode, strings: &StringTable) -> Vec<Row> {
        rows(self.of(mode))
            .into_iter()
            .map(|row| match self.lock(&row.value) {
                Some(lock) => row.unusable(lock_line(lock, strings)),
                None => row,
            })
            .collect()
    }
}

/// What the data folder can race.
#[derive(Debug, Clone, Default)]
pub struct Offer {
    /// Whose disc the folder was made from; [`Offer::parse`] refuses one without it.
    title: Option<&'static oag_title::Title>,
    /// The MODE row's, as the desktop offers them for this disc.
    pub modes: Vec<oag_race::Mode>,
    /// The disc's `Eliminations` list, the KILLS row's.
    pub kills: Vec<Item>,
    pub circuits: Circuits,
    /// The LANGUAGE row's pick, for the strings a race reads; the source's default when `None`.
    pub language: Option<String>,
    pub teams: Vec<Item>,
    pub classes: Vec<Item>,
    /// The disc's own values of the `Weapons` list, `On` and `Off`.
    pub weapons: Vec<Item>,
    /// The folder's `weapon-mods.txt`, set by the host after [`Offer::parse`].
    pub tuning: Tuning,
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
                            .find(|title| item.id == title.name)
                            .ok_or_else(|| format!("choices.txt: {line}"))?,
                    );
                }
                "kills" => offer.kills.push(item),
                "circuit" => offer.circuits.race.push(item),
                "zone" => offer.circuits.zone.push(item),
                "team" => offer.teams.push(item),
                "class" => offer.classes.push(item),
                "weapons" => offer.weapons.push(item),
                _ => return Err(format!("choices.txt: {line}")),
            }
        }
        // A title whose front end reads no race setup has no KILLS or WEAPONS list.
        let lacks_lists = offer
            .title
            .and_then(|title| title.front_end)
            .is_some_and(|front_end| front_end.race_setup.is_none());
        if offer.title.is_none()
            || offer.circuits.race.is_empty()
            || offer.modes.is_empty()
            || offer.teams.is_empty()
            || offer.classes.is_empty()
            || (!lacks_lists && (offer.kills.is_empty() || offer.weapons.is_empty()))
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

    /// The circuit, team and class the menu opens on with nothing kept.
    #[must_use]
    pub fn first(&self) -> Pick {
        Pick {
            mode: self.modes[0].name().to_string(),
            kills: first_id(&self.kills),
            circuit: self.circuits.of(self.modes[0])[0].id.clone(),
            team: self.teams[0].id.clone(),
            variant: String::new(),
            hull: String::new(),
            skin: String::new(),
            worn: String::new(),
            class: self.classes[0].id.clone(),
            weapons: first_id(&self.weapons),
            driver: Ai::default().driver,
            difficulty: oag_ai::Difficulty::default().name().to_string(),
        }
    }
}

fn mode_of(token: &str) -> oag_race::Mode {
    oag_race::Mode::from_name(token).unwrap_or_default()
}

fn rows(items: &[Item]) -> Vec<Row> {
    items
        .iter()
        .map(|item| Row::labelled(&item.id, item.label.clone()))
        .collect()
}

fn first_id(items: &[Item]) -> String {
    items
        .first()
        .map_or_else(String::new, |item| item.id.clone())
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
    /// The hull stem picked on `Team Selection`, kept in `race.variant`; empty for the
    /// ordinary hull.
    pub variant: String,
    /// The stem the race flies: [`Self::variant`] where the team has it open, set by the
    /// host. Empty for the team's ordinary hull.
    pub hull: String,
    /// The paint picked on `Team Selection` (a `PI_ModelSkin` name), kept in `race.skin`;
    /// empty for `Classic`.
    pub skin: String,
    /// The paint the race flies: [`Self::skin`] where the team has it open, set by the host.
    /// Empty for `Classic`.
    pub worn: String,
    pub class: String,
    /// `On` or `Off`.
    pub weapons: String,
    /// The AI DRIVER row's token; empty on a port that serves no such row.
    pub driver: String,
    /// The AI DIFFICULTY row's token.
    pub difficulty: String,
}

impl Pick {
    /// What the settings say was picked last, where the data still offers it.
    #[must_use]
    pub fn kept(offer: &Offer, race: &Race, ai: &Ai) -> Self {
        let kept = |items: &[Item], wanted: &str, or: String| {
            // A list the title does not have keeps the file's own word for another.
            if items.is_empty() {
                return wanted.to_string();
            }
            items
                .iter()
                .find(|item| item.id.eq_ignore_ascii_case(wanted))
                .map_or(or, |item| item.id.clone())
        };
        let first = offer.first();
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
        let stored = stored_on_skin_row(offer.title(), race);
        let hull = hull_of(offer.title(), stored);
        let circuits = offer.circuits.of(mode_of(&mode));
        let circuit = kept(circuits, &race.track, circuits[0].id.clone());
        Self {
            mode,
            kills: kept(&offer.kills, &race.kill_target, first.kills),
            circuit,
            team: kept(&offer.teams, &race.team, first.team),
            variant: hull.unwrap_or_default().to_string(),
            hull: String::new(),
            skin: if hull.is_none() { stored } else { "" }.to_string(),
            worn: String::new(),
            class: kept(&offer.classes, &race.class, first.class),
            weapons: kept(&offer.weapons, weapons, first.weapons),
            driver: ai.driver.clone(),
            difficulty: ai.difficulty.clone(),
        }
    }

    /// What `Team Selection`'s livery row opens on: the picked hull, else the picked paint.
    #[must_use]
    pub fn livery(&self) -> &str {
        if self.variant.is_empty() {
            &self.skin
        } else {
            &self.variant
        }
    }

    /// Puts `value`, what `Team Selection`'s livery row holds, on the pick.
    pub fn choose_livery(&mut self, title: &oag_title::Title, value: &str) {
        let hull = hull_of(title, value);
        self.variant = hull.unwrap_or_default().to_string();
        self.skin = if hull.is_none() { value } else { "" }.to_string();
    }

    /// Puts the picks into the settings' sections. An empty driver leaves the file's own word.
    /// A title with no alternate hulls has no livery row on a port and leaves the file's.
    pub fn store(&self, title: &oag_title::Title, race: &mut Race, ai: &mut Ai) {
        if title.race.hull_variants.is_some() {
            let row = if self.variant.is_empty() {
                &self.skin
            } else {
                &self.variant
            };
            pick_on_skin_row(title, race, row);
        }
        race.mode.clone_from(&self.mode);
        race.class = self.class.to_lowercase();
        race.team.clone_from(&self.team);
        race.track.clone_from(&self.circuit);
        race.kill_target.clone_from(&self.kills);
        race.weapons.clone_from(&self.weapons);
        ai.difficulty.clone_from(&self.difficulty);
        if !self.driver.is_empty() {
            ai.driver.clone_from(&self.driver);
        }
    }

    #[must_use]
    pub fn mode(&self) -> oag_race::Mode {
        mode_of(&self.mode)
    }

    /// Whether the race picked flies this project's driver: the AI DRIVER row, where the mode
    /// and class leave a choice.
    #[must_use]
    pub fn ai_ours(&self, title: &oag_title::Title) -> bool {
        crate::ai_driver::drivers_to_choose(title, self.mode(), &self.class)
            && crate::ai_driver::setting_is_ours(&self.driver)
    }

    /// Takes a row's new `value` for `setting`. `false` for a setting this menu does not hold,
    /// which is a port's own. A mode or class moves the AI DRIVER row's values, and a mode
    /// the CIRCUIT row's list, supplied to `menu` again.
    pub fn change(
        &mut self,
        menu: &mut Menu,
        title: &'static oag_title::Title,
        (circuits, strings): (&Circuits, &StringTable),
        setting: &str,
        value: String,
    ) -> bool {
        match setting {
            "race.mode" => {
                self.mode = value;
                self.supply_circuits(menu, circuits, strings);
            }
            // A gated list moves with the class, so the host passes this class's own.
            "race.class" => {
                self.class = value;
                self.supply_circuits(menu, circuits, strings);
            }
            "race.kill_target" => self.kills = value,
            "ai.driver" => self.driver = value,
            "ai.difficulty" => self.difficulty = value,
            "race.team" => self.team = value,
            "race.weapons" => self.weapons = value,
            "race.track" => self.circuit = value,
            _ => return false,
        }
        if matches!(setting, "race.mode" | "race.class") {
            self.supply_drivers(menu, title);
        }
        true
    }

    /// The CIRCUIT row's list for the mode picked: the pick stays where the list holds it,
    /// else it is the list's first open one.
    fn supply_circuits(&mut self, menu: &mut Menu, circuits: &Circuits, strings: &StringTable) {
        if !circuits
            .open(self.mode())
            .any(|item| item.id == self.circuit)
            && let Some(first) = circuits.open(self.mode()).next()
        {
            self.circuit.clone_from(&first.id);
        }
        menu.supply(ValueSource::Tracks, &circuits.rows(self.mode(), strings));
        menu.seed("race.track", &Value::Text(self.circuit.clone()));
    }

    fn supply_drivers(&self, menu: &mut Menu, title: &'static oag_title::Title) {
        menu.supply(
            ValueSource::AiDrivers,
            &crate::ai_driver::driver_choices(title, self.mode(), &self.class),
        );
    }

    /// Supplies the rows' values from `offer`, puts the picks on their rows and settles.
    pub fn supply(&self, menu: &mut Menu, offer: &Offer, strings: &StringTable) {
        menu.supply(
            ValueSource::RaceModes,
            &oag_ui::menu::mode_choices(strings, &offer.modes),
        );
        menu.supply(ValueSource::KillTargets, &rows(&offer.kills));
        menu.supply(ValueSource::SpeedClasses, &rows(&offer.classes));
        menu.supply(ValueSource::Weapons, &rows(&offer.weapons));
        menu.supply(ValueSource::Teams, &rows(&offer.teams));
        // Hidden until the host supplies the values the picked team has open.
        menu.supply(ValueSource::RaceVariant, &[]);
        menu.supply(
            ValueSource::Tracks,
            &offer.circuits.rows(self.mode(), strings),
        );
        self.supply_drivers(menu, offer.title());
        for (setting, value) in [
            ("race.mode", &self.mode),
            ("race.kill_target", &self.kills),
            ("race.class", &self.class),
            ("race.weapons", &self.weapons),
            ("race.team", &self.team),
            ("race.track", &self.circuit),
            ("ai.driver", &self.driver),
            ("ai.difficulty", &self.difficulty),
        ] {
            menu.seed(setting, &Value::Text(value.clone()));
        }
        menu.settle();
    }
}

/// The sections of a port's `settings.toml` the RACE and OPTIONS pages write.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Kept {
    #[serde(default)]
    pub race: Race,
    #[serde(default)]
    pub ai: Ai,
    #[serde(flatten)]
    pub options: Options,
}

impl Kept {
    /// What `text` holds; `None` for a file that does not read.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        toml::from_str(text).ok()
    }

    /// The text to write over a file that held `previous`, or `None` where it does not
    /// write. See [`merged`].
    #[must_use]
    pub fn text_over(&self, previous: &str) -> Option<String> {
        merged(previous, self)
    }
}

/// `previous` with `ours`' keys written into it: every key and table `ours` has no field for
/// stays, so a file never loses what another version wrote. A `previous` that does not read
/// is replaced.
#[must_use]
pub fn merged(previous: &str, ours: &impl Serialize) -> Option<String> {
    let ours: toml_edit::DocumentMut = toml::to_string(ours).ok()?.parse().ok()?;
    let mut file: toml_edit::DocumentMut = previous.parse().unwrap_or_default();
    merge(file.as_table_mut(), ours.as_table());
    Some(file.to_string())
}

fn merge(into: &mut toml_edit::Table, from: &toml_edit::Table) {
    for (key, value) in from {
        match (
            into.get_mut(key).and_then(|i| i.as_table_mut()),
            value.as_table(),
        ) {
            (Some(into), Some(from)) => merge(into, from),
            _ => {
                into.insert(key, value.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests;
