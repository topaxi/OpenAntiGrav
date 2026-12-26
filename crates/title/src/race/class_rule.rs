//! A circuit a title's race box opens in some speed classes only.
//!
//! The rule is the race box's: a campaign event names its own class and circuit and is raced as it
//! stands.

/// A circuit the race box refuses in some speed classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassRule {
    /// The circuit's environment folder (either slash, any case).
    pub circuit: &'static str,
    /// The speed classes it is refused in, as a setting stores them.
    pub refused: &'static [&'static str],
    /// The modes the rule holds in, by `oag_race::Mode::name`.
    pub modes: &'static [&'static str],
    /// The text widget Track Select shows on a refused circuit, by its authored name.
    pub hint: &'static str,
    /// The string id of the reason under the RACE page's TRACK row, on a title whose circuit is
    /// picked there. Empty where Track Select says it.
    pub row_reason: &'static str,
}

/// The rule of `rules` that keeps a `mode` race in `class` off `circuit`, its environment folder or
/// a file in it, or `None` where the race box takes it.
#[must_use]
pub fn class_refusal(
    rules: &'static [ClassRule],
    circuit: &str,
    mode: &str,
    class: &str,
) -> Option<&'static ClassRule> {
    let norm = |path: &str| {
        let path = path.replace('/', "\\").to_ascii_lowercase();
        format!("{}\\", path.trim_matches('\\'))
    };
    let circuit = norm(circuit);
    rules.iter().find(|rule| {
        circuit.starts_with(&norm(rule.circuit))
            && rule.modes.contains(&mode)
            && (rule.refused.iter()).any(|refused| refused.eq_ignore_ascii_case(class.trim()))
    })
}

impl super::RaceDefaults {
    /// [`class_refusal`] by this title's [`Self::class_rules`].
    #[must_use]
    pub fn class_refusal(
        &self,
        circuit: &str,
        mode: &str,
        class: &str,
    ) -> Option<&'static ClassRule> {
        class_refusal(self.class_rules, circuit, mode, class)
    }
}
