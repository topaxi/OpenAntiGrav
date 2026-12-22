//! Which other title a title's network races take in, and by whose rules
//! (`docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md`).
//!
//! The pair is data on both titles: each names the family, what must be mounted for it to
//! belong, and where it keeps the circuits the family shares. Nothing compares title names.

/// One title's half of a family of titles that race each other over the network.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossPlay {
    /// The family. Two titles that carry the same one may meet in a mixed room.
    pub family: &'static str,
    /// The add-on archives ([`crate::AddOn::archive`]) without which this title has none of the
    /// family's content. Empty for the title whose own disc carries it.
    pub needs: &'static [&'static str],
    /// This title as it races in a mixed room: its own files, the family's rules. `None` where
    /// the family's rules are this title's own.
    pub rules: Option<&'static crate::Title>,
    /// The shared circuits: the family's name for each, and the directory this title keeps it
    /// in.
    pub circuits: &'static [(&'static str, &'static str)],
    /// The race modes a mixed room runs, by their wire names.
    pub modes: &'static [&'static str],
}

impl CrossPlay {
    /// The family's name for the circuit `entry` addresses, direction included, or `None` for a
    /// circuit the family does not share.
    #[must_use]
    pub fn shared_name(&self, entry: &str) -> Option<String> {
        let entry = fold(entry);
        let (directory, file) = entry.rsplit_once('/')?;
        let (shared, _) = self.circuits.iter().find(|(_, at)| fold(at) == directory)?;
        Some(format!("{shared}/{file}"))
    }

    /// Where this title keeps the circuit the family calls `shared`: [`Self::shared_name`]
    /// undone.
    #[must_use]
    pub fn entry(&self, shared: &str) -> Option<String> {
        let (name, file) = shared.rsplit_once('/')?;
        let (_, at) = self.circuits.iter().find(|(known, _)| *known == name)?;
        ["track.vex", "track_reversed.vex"]
            .contains(&file)
            .then(|| format!(r"{at}\{file}"))
    }

    /// Whether a mixed room runs `mode`.
    #[must_use]
    pub fn races(&self, mode: &str) -> bool {
        self.modes.contains(&mode)
    }

    /// Whether a source with the add-ons `mounted` holds the family's content.
    pub fn complete<'a>(&self, mounted: impl IntoIterator<Item = &'a str> + Clone) -> bool {
        self.needs
            .iter()
            .all(|needed| mounted.clone().into_iter().any(|held| held == *needed))
    }
}

/// A title that holds its family's content now, so its network races may take the family in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Half {
    title: &'static crate::Title,
    play: &'static CrossPlay,
}

impl Half {
    /// `title`'s half, or `None` for a title with no family or whose source lacks an add-on
    /// the family needs. `mounted` are the archives of the add-ons its source has.
    pub fn of<'a>(
        title: &'static crate::Title,
        mounted: impl IntoIterator<Item = &'a str> + Clone,
    ) -> Option<Self> {
        let play = title.cross_play?;
        play.complete(mounted).then_some(Self { title, play })
    }

    /// The title's own name.
    #[must_use]
    pub fn title(&self) -> &'static str {
        self.title.name
    }

    /// The family's data on this title.
    #[must_use]
    pub fn play(&self) -> &'static CrossPlay {
        self.play
    }

    /// Whether a mixed room leaves out craft and circuits this title has: it races by another
    /// title's rules there.
    #[must_use]
    pub fn is_guest(&self) -> bool {
        self.play.rules.is_some()
    }

    /// The race this title runs in a mixed room: the family's craft, circuits and laws.
    #[must_use]
    pub fn race(&self) -> &'static crate::RaceDefaults {
        self.play.rules.unwrap_or(self.title).race
    }

    /// Whether the family races `team`: 2048's own craft are not HD's.
    #[must_use]
    pub fn flies(&self, team: &str) -> bool {
        self.race()
            .team_variants
            .is_some_and(|roster| roster.split_ignore_case(team).is_some())
    }

    /// The family's name for the circuit of a race on `entry` in `mode` and `class`, or `None`
    /// for a race a mixed room cannot run.
    #[must_use]
    pub fn shares(&self, entry: &str, mode: &str, class: &str) -> Option<String> {
        let classed = self.race().speed_classes.is_some_and(|ladder| {
            ladder
                .names
                .iter()
                .any(|rung| rung.eq_ignore_ascii_case(class))
        });
        (classed && self.play.races(mode))
            .then(|| self.play.shared_name(entry))
            .flatten()
    }
}

/// An entry name with its leading separators, separator style and case aside.
fn fold(name: &str) -> String {
    name.trim_start_matches(['/', '\\'])
        .replace('\\', "/")
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: CrossPlay = CrossPlay {
        family: "f",
        needs: &["one", "two"],
        rules: None,
        circuits: &[
            ("a", r"Data\Environments\01_A"),
            ("b", r"Data\Environments\B"),
        ],
        modes: &["single_race"],
    };

    #[test]
    fn a_circuit_goes_to_the_family_and_back_in_either_direction_and_spelling() {
        let shared = HALF.shared_name("/data/environments/01_a/track_reversed.vex");
        assert_eq!(shared.as_deref(), Some("a/track_reversed.vex"));
        assert_eq!(
            HALF.entry("a/track_reversed.vex").as_deref(),
            Some(r"Data\Environments\01_A\track_reversed.vex")
        );
        assert_eq!(HALF.shared_name(r"Data\Environments\C\track.vex"), None);
        // A stranger's name reaches no other file.
        for name in ["", "a", "c/track.vex", "a/../b/track.vex", "a/other.vex"] {
            assert_eq!(HALF.entry(name), None, "{name}");
        }
    }

    #[test]
    fn every_needed_add_on_must_be_mounted() {
        assert!(HALF.complete(["two", "one"]));
        assert!(!HALF.complete(["one"]));
        assert!(!HALF.complete([]));
    }
}
