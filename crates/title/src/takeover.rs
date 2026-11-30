//! A mod effect taking over a disc trigger: the `as` of an `[effects]` entry
//! (`docs/tools/mods.md`, "Effects that take over a trigger").

use oag_disc::Platform;

use crate::Trigger;

/// The pressings an `as` may name, as it spells them.
pub const PLATFORMS: [(&str, Platform); 2] = [("psp", Platform::Psp), ("ps2", Platform::Ps2)];

/// The platform `name` spells, `psp` or `ps2`.
#[must_use]
pub fn platform_named(name: &str) -> Option<Platform> {
    PLATFORMS
        .iter()
        .find(|(spelt, _)| *spelt == name)
        .map(|&(_, platform)| platform)
}

/// Whether the title of manifest slug `title` has a pressing on `platform`.
#[must_use]
pub fn has_pressing(title: &str, platform: Platform) -> bool {
    match platform {
        Platform::Psp => ["wipeout-pulse", "wipeout-pure"].contains(&title),
        Platform::Ps2 => title == "wipeout-pulse",
        _ => false,
    }
}

impl Trigger {
    /// What a mod's `[effects]` `as` calls this trigger: the variant in kebab case.
    #[must_use]
    pub fn name(self) -> String {
        let mut out = String::new();
        for (at, c) in format!("{self:?}").char_indices() {
            if c.is_ascii_uppercase() && at != 0 {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
        }
        out
    }

    /// The trigger [`Self::name`] spells `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|trigger| trigger.name() == name)
    }
}

/// One claim of an effect on a trigger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Takeover {
    /// The trigger the effect plays on, in place of what the disc authors.
    pub trigger: Trigger,
    /// The title it is for, as a manifest slug; `None` is every title of the mod.
    pub title: Option<String>,
    /// The pressing it is for; `None` is every pressing.
    pub platform: Option<Platform>,
}

impl Takeover {
    /// How closely the claim fits a race of the title `title` (a manifest slug) on
    /// `platform`: title and platform 3, title 2, platform 1, neither 0, and `None` for a
    /// claim on another title or pressing.
    #[must_use]
    pub fn rank(&self, title: &str, platform: Platform) -> Option<u8> {
        let named_title = match &self.title {
            Some(wanted) if !wanted.eq_ignore_ascii_case(title) => return None,
            wanted => wanted.is_some(),
        };
        let named_platform = match self.platform {
            Some(wanted) if wanted != platform => return None,
            wanted => wanted.is_some(),
        };
        Some(u8::from(named_title) * 2 + u8::from(named_platform))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triggers_name_is_its_kebab_case_and_reads_back() {
        assert_eq!(Trigger::RocketFlare.name(), "rocket-flare");
        assert_eq!(Trigger::TrailHitship.name(), "trail-hitship");
        for trigger in Trigger::ALL {
            assert_eq!(Trigger::from_name(&trigger.name()), Some(trigger));
        }
        assert_eq!(Trigger::from_name("RocketFlare"), None);
    }

    #[test]
    fn a_claim_ranks_by_how_much_it_names_and_misses_another_title_or_pressing() {
        let claim = |title: Option<&str>, platform| Takeover {
            trigger: Trigger::RocketFlare,
            title: title.map(String::from),
            platform,
        };
        let on = |claim: Takeover| claim.rank("wipeout-pulse", Platform::Psp);
        assert_eq!(on(claim(None, None)), Some(0));
        assert_eq!(on(claim(None, Some(Platform::Psp))), Some(1));
        assert_eq!(on(claim(Some("wipeout-pulse"), None)), Some(2));
        assert_eq!(
            on(claim(Some("wipeout-pulse"), Some(Platform::Psp))),
            Some(3)
        );
        assert_eq!(on(claim(Some("wipeout-pure"), None)), None);
        assert_eq!(on(claim(None, Some(Platform::Ps2))), None);
    }
}
