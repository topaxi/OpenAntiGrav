//! The enabled mods' effects that take over disc triggers: what each mod offers, and which
//! of them a race plays on each trigger (`docs/tools/mods.md`, "Effects that take over a
//! trigger").

use std::sync::Arc;

use oag_disc::Platform;
use oag_title::takeover::Takeover;
use oag_title::{Title, Trigger};

use super::{Layering, slug};

/// A reader of a mod's files by their path in the mod.
pub type Reader = dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync;

/// Reads a file of a mod by its path in the mod.
#[derive(Clone)]
pub struct ModFiles(pub Arc<Reader>);

impl std::fmt::Debug for ModFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ModFiles")
    }
}

impl PartialEq for ModFiles {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// An `[effects]` entry of an enabled mod with an `as`.
#[derive(Debug, Clone, PartialEq)]
pub struct TakenEffect {
    /// Its key in the mod's `[effects]`.
    pub name: String,
    /// The effect's `.toml`, as a path in the mod.
    pub file: String,
    /// The triggers it claims.
    pub takes: Vec<Takeover>,
    /// Reads the mod's files.
    pub files: ModFiles,
}

/// The effect a race plays on one trigger.
#[derive(Debug)]
pub struct Claim<'a> {
    /// The trigger.
    pub trigger: Trigger,
    /// The mod whose effect plays.
    pub mod_id: &'a str,
    /// The effect.
    pub effect: &'a TakenEffect,
    /// Later mods that claim the trigger too, and so are left out.
    pub also: Vec<&'a str>,
}

impl Layering {
    /// What a race of `title` on a source of `platform` plays in place of the disc's
    /// effects, in [`Trigger::ALL`] order. Of the enabled mods for it, the first in load
    /// order with a claim on a trigger wins; within a mod its most specific claim does.
    #[must_use]
    pub fn effect_claims(&self, title: &Title, platform: Platform) -> Vec<Claim<'_>> {
        let slug = slug(title);
        let mods: Vec<_> = self
            .enabled
            .iter()
            .filter(|m| m.is_for(&[title], platform))
            .collect();
        Trigger::ALL
            .into_iter()
            .filter_map(|trigger| {
                let mut claims = mods.iter().filter_map(|m| {
                    m.effects
                        .iter()
                        .filter_map(|effect| {
                            effect
                                .takes
                                .iter()
                                .filter(|take| take.trigger == trigger)
                                .filter_map(|take| take.rank(&slug, platform))
                                .max()
                                .map(|rank| (rank, effect))
                        })
                        .max_by_key(|&(rank, _)| rank)
                        .map(|(_, effect)| (m.id.as_str(), effect))
                });
                let (mod_id, effect) = claims.next()?;
                Some(Claim {
                    trigger,
                    mod_id,
                    effect,
                    also: claims.map(|(id, _)| id).collect(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::EnabledMod;

    fn effect(name: &str, takes: Vec<Takeover>) -> TakenEffect {
        TakenEffect {
            name: name.into(),
            file: format!("fx/{name}.toml"),
            takes,
            files: ModFiles(Arc::new(|_| Err("not read here".into()))),
        }
    }

    fn take(trigger: Trigger, title: Option<&str>, platform: Option<Platform>) -> Takeover {
        Takeover {
            trigger,
            title: title.map(String::from),
            platform,
        }
    }

    fn enabled(id: &str, effects: Vec<TakenEffect>) -> EnabledMod {
        EnabledMod {
            id: id.into(),
            version: "1.0.0".into(),
            titles: Vec::new(),
            only_platform: None,
            network: true,
            weapon_stats: Vec::new(),
            ai_aim: Vec::new(),
            effects,
        }
    }

    /// The pressings a manifest may name are keyed by slug: every title's, as it is spelt.
    #[test]
    fn each_titles_slug_has_the_pressings_it_was_released_on() {
        use oag_title::takeover::has_pressing;
        for (title, psp, ps2) in [
            (oag_pulse::TITLE, true, true),
            (oag_pure::TITLE, true, false),
            (oag_hd::TITLE, false, false),
            (oag_2048::TITLE, false, false),
            (oag_omega::TITLE, false, false),
        ] {
            let slug = slug(title);
            assert_eq!(has_pressing(&slug, Platform::Psp), psp, "{slug}");
            assert_eq!(has_pressing(&slug, Platform::Ps2), ps2, "{slug}");
        }
    }

    #[test]
    fn the_most_specific_claim_of_the_first_mod_wins_per_trigger() {
        use Trigger::{CraftBlast, RocketFlare};
        let first = enabled(
            "a.first",
            vec![
                effect("any", vec![take(RocketFlare, None, None)]),
                effect(
                    "ps2",
                    vec![take(
                        RocketFlare,
                        Some("wipeout-pulse"),
                        Some(Platform::Ps2),
                    )],
                ),
                effect(
                    "pulse",
                    vec![take(RocketFlare, Some("wipeout-pulse"), None)],
                ),
            ],
        );
        let second = enabled(
            "b.second",
            vec![effect(
                "other",
                vec![
                    take(RocketFlare, Some("wipeout-pulse"), Some(Platform::Psp)),
                    take(CraftBlast, None, None),
                ],
            )],
        );
        let layering = Layering {
            enabled: vec![first, second],
            ..Layering::none()
        };
        let on = |title: &Title, platform| {
            layering
                .effect_claims(title, platform)
                .iter()
                .map(|c| (c.trigger, c.effect.name.clone(), c.also.len()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            on(oag_pulse::TITLE, Platform::Psp),
            [
                (RocketFlare, "pulse".to_string(), 1),
                (CraftBlast, "other".to_string(), 0)
            ]
        );
        assert_eq!(on(oag_pulse::TITLE, Platform::Ps2)[0].1, "ps2");
        assert_eq!(on(oag_pure::TITLE, Platform::Psp)[0].1, "any");
    }
}
