//! A skin's optional info: `<name>.toml` beside the picture, or the same text in the picture's
//! own `iTXt` chunk (`docs/gameplay/player-skins.md`, "The info file").
//!
//! The text is a stranger's: every string is short and free of control characters, and a field
//! that is not accepted is left out, never the picture.

use oag_race::Mode;

/// The keyword of the PNG chunk that carries the info.
pub const KEYWORD: &str = "OpenAntiGrav skin";

/// The longest info read, from a file or out of a picture after decompression.
pub const LIMIT: usize = 16 * 1024;

/// The longest name, author and team.
const SHORT: usize = 32;

/// The longest description.
const LONG: usize = 256;

/// The schema kind and major this build reads.
const KIND: &str = "skin";

/// The games `game` may name: the titles' folders under the skins folder.
pub const GAMES: &[&str] = &["wipeout-pulse", "wipeout-pure"];

/// What a skin says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    /// Shown in place of the file name.
    pub name: Option<String>,
    /// Who made it.
    pub author: Option<String>,
    /// A line or two about it.
    pub description: Option<String>,
    /// Whose ship it is, for a skin that no team folder holds.
    pub team: Option<String>,
    /// The game it was painted for, one of [`GAMES`].
    pub game: Option<String>,
    /// Offered in a race that does not set the paint itself.
    pub normal: bool,
    /// Offered in an Eliminator race, on the plain hull.
    pub eliminator: bool,
}

impl Default for Info {
    fn default() -> Self {
        Self {
            name: None,
            author: None,
            description: None,
            team: None,
            game: None,
            normal: true,
            eliminator: false,
        }
    }
}

impl Info {
    /// The modes that offer the skin, as the file spells them.
    #[must_use]
    pub fn modes(&self) -> Vec<&'static str> {
        [(self.normal, "normal"), (self.eliminator, "eliminator")]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect()
    }

    /// Whether a `mode` race offers the skin, where `painted` is whether the title paints every
    /// craft itself in an Eliminator.
    #[must_use]
    pub fn fits(&self, mode: Mode, painted: bool) -> bool {
        match mode {
            Mode::Eliminator if painted => self.eliminator,
            Mode::Zone | Mode::Detonator => false,
            _ => self.normal,
        }
    }
}

/// The info file written beside a new picture called `name` for `team`, to be filled in.
#[must_use]
pub fn example(name: &str, team: &str, game: &str) -> String {
    let quoted = |text: &str| toml::Value::String(text.to_string()).to_string();
    format!(
        "# What Ship Select shows of this skin, beside the picture of the same name.\n\
         {}\n\
         name = {}\n\
         author = \"\"\n\
         description = \"\"\n\
         team = {}\n\
         game = {}\n\
         # \"normal\", \"eliminator\" or \"all\"\n\
         modes = [\"normal\"]\n",
        oag_schema::inline(KIND, 1),
        quoted(name),
        quoted(team),
        quoted(game)
    )
}

/// The info in `text`, and what was not accepted of it, each naming its field.
#[must_use]
pub fn parse(text: &str) -> (Info, Vec<String>) {
    let mut info = Info::default();
    let mut problems = Vec::new();
    let mut table = match text.parse::<toml::Table>() {
        Ok(table) => table,
        Err(error) => {
            let why = error.message().to_string();
            return (info, vec![format!("not TOML ({why})")]);
        }
    };
    let header = table.remove(oag_schema::TABLE).and_then(|value| {
        value
            .try_into::<oag_schema::Header>()
            .map_err(|_| problems.push("[toml-schema]: not a header".to_string()))
            .ok()
    });
    if let Err(error) = oag_schema::check(header.as_ref(), KIND, 1) {
        problems.push(error.to_string());
    }
    for (key, value) in table {
        let limit = match key.as_str() {
            "name" | "author" | "team" | "game" => SHORT,
            "description" => LONG,
            "modes" => {
                modes(&value, &mut info, &mut problems);
                continue;
            }
            _ => {
                problems.push(format!("{}: unknown field", shown(&key)));
                continue;
            }
        };
        let accepted = value.as_str().filter(|text| {
            !text.is_empty() && text.chars().count() <= limit && !text.chars().any(char::is_control)
        });
        let Some(accepted) = accepted else {
            // An author left empty is one not given.
            if value.as_str() != Some("") {
                problems.push(format!(
                    "{key}: want up to {limit} characters of text with no control characters"
                ));
            }
            continue;
        };
        let accepted = Some(accepted.to_string());
        match key.as_str() {
            "name" => info.name = accepted,
            "author" => info.author = accepted,
            "team" => info.team = accepted,
            "game"
                if accepted
                    .as_deref()
                    .is_some_and(|game| GAMES.contains(&game)) =>
            {
                info.game = accepted;
            }
            "game" => problems.push(format!("game: want one of {}", GAMES.join(", "))),
            _ => info.description = accepted,
        }
    }
    (info, problems)
}

/// A key as a log line may carry it.
fn shown(key: &str) -> String {
    key.chars()
        .filter(|c| !c.is_control())
        .take(SHORT)
        .collect()
}

fn modes(value: &toml::Value, info: &mut Info, problems: &mut Vec<String>) {
    let Some(list) = value.as_array() else {
        problems.push("modes: want a list".to_string());
        return;
    };
    let (mut normal, mut eliminator) = (false, false);
    for mode in list {
        match mode.as_str() {
            Some("normal") => normal = true,
            Some("eliminator") => eliminator = true,
            Some("all") => (normal, eliminator) = (true, true),
            Some("zone") => problems.push(
                "modes: \"zone\" is not supported, a Zone ship carries its own paint".to_string(),
            ),
            _ => problems.push("modes: want \"normal\", \"eliminator\" or \"all\"".to_string()),
        }
    }
    if normal || eliminator {
        (info.normal, info.eliminator) = (normal, eliminator);
    }
}

#[cfg(test)]
mod tests;
