//! The race mods this machine lists, mounts for a network race and refuses a join over: the
//! composition root's half of `oag_net::race_mods`
//! (`docs/architecture/adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md`).
//!
//! A race mod is an installed mod that changes a network race, **on or off**: what a host lists
//! is the ones it has on, what a joiner may mount is any of them. Mounting one never writes the
//! switches and never touches the layers every other load uses.
//!
//! A replay records the same entries ([`Header::race_mods`], `docs/formats/replay-file.md`,
//! "Race mods") and is rebuilt the same way: [`mount_for_replay`]. A single-player recording
//! lists the mods that can change what a rebuild computes: those that change a load
//! (`network-races` or not) and those whose simulation module ran.

use std::sync::Arc;

use oag_net::race_mods::{Installed, overall_hash};
use oag_net::venue::Venue;
use oag_net::wire::RaceParams;
use oag_net::wire::online::Edition;
use oag_raceplay::race_mods::modules::{listed_picks, options_of};
use oag_raceplay::race_mods::mounting::{
    Identity, Missing, Modules, Mount, changes_a_load, changes_a_race, changes_a_sim, entry, found,
    has_rules_module, layering_of, race_candidates, race_mount, whole_hash,
};
use oag_replay::{ActiveMod, ContentHash, Header, RaceMod};
use oag_source::layers::{Layering, slug_of};

use super::Mods;
use crate::settings::{self, mod_settings::ModSettings};

/// What this machine says of one title's race mods.
#[derive(Debug, Clone, Default)]
pub struct RaceFacts {
    /// The race mods it has on, with their sim picks: what a race it hosts mounts.
    pub mods: Vec<RaceMod>,
    /// Every installed race mod, on or off.
    pub installed: Vec<Installed>,
    /// The whole-mod hashes of those in [`Self::mods`] that run code.
    pub runs_code: Vec<ContentHash>,
    /// The whole-mod hashes of the installed ones whose module this build cannot run.
    pub cannot_run: Vec<ContentHash>,
}

impl RaceFacts {
    /// The overall hash of [`Self::mods`].
    #[must_use]
    pub fn content(&self) -> u64 {
        overall_hash(&self.mods)
    }
}

/// A network race as [`Mods::race_mount`] is asked for it.
#[derive(Debug, Clone, Copy)]
pub struct NetMount<'a> {
    /// The title's name (`oag_title::Title::name`).
    pub title: &'a str,
    /// The mods the race lists.
    pub listed: &'a [RaceMod],
    /// The mods a LAN host sent for this race: further candidates.
    pub received: &'a [oag_mod::Mod],
    /// Whether the race runs their modules ([`Venue::modules`]).
    pub modules: Modules,
    /// This machine's own picks, for the rows only its picture reads.
    pub picks: &'a ModSettings,
}

/// `m`'s entry, with the sim picks of `picks` that are not the default.
fn entry_of(m: &oag_mod::Mod, picks: &ModSettings) -> RaceMod {
    entry(m, listed_picks(&options_of(m, picks)))
}

impl Mods {
    /// Every installed race mod for the title `slug`, on or off
    /// ([`mounting::race_candidates`]).
    fn race_candidates(&self, slug: &str) -> Vec<&oag_mod::Mod> {
        race_candidates(self.player.iter(), slug)
    }

    /// This machine's race mods for the title named `title` (`oag_title::Title::name`), with
    /// the sim picks of `picks` on those it has on.
    #[must_use]
    pub fn race_facts(&self, title: &str, picks: &ModSettings) -> RaceFacts {
        let mut facts = RaceFacts::default();
        for m in self.race_candidates(&slug_of(title)) {
            facts.installed.push(Installed {
                id: m.manifest.id.clone(),
                whole: whole_hash(m),
            });
            if has_rules_module(m) && !self.limits.extensions {
                facts.cannot_run.push(whole_hash(m));
            }
            if self.is_disabled(&m.manifest.id) {
                continue;
            }
            let entry = entry_of(m, picks);
            if m.manifest.extension.is_some() {
                facts.runs_code.push(entry.whole);
            }
            facts.mods.push(entry);
        }
        facts
    }

    /// [`Self::race_facts`] for a race hosted on the LAN, which runs its mods' modules: a mod
    /// whose module this build cannot run is not raced, so it is not listed.
    #[must_use]
    pub fn lan_facts(&self, title: &str, picks: &ModSettings) -> RaceFacts {
        let mut facts = self.race_facts(title, picks);
        facts.mods.retain(|m| !facts.cannot_run.contains(&m.whole));
        facts
    }

    /// This machine's [`Edition`] of `title` for an online lobby.
    #[must_use]
    pub fn edition(&self, title: &str, platform: String, picks: &ModSettings) -> Edition {
        let facts = self.race_facts(title, picks);
        Edition {
            flies: Vec::new(),
            family: String::new(),
            title: title.to_string(),
            platform,
            content: facts.content(),
            mods: facts.mods,
            installed: facts.installed,
            // Those a lobby is to leave out of a room, and tell its creator of.
            runs_code: match Venue::Online.modules() {
                Modules::Run => Vec::new(),
                Modules::LeaveOut => facts.runs_code,
            },
            build: oag_net::BUILD_VERSION.to_string(),
        }
    }

    /// The layers a network race of `title` that lists `listed` mounts: those mods, each found
    /// among the installed file for file, on or off, with the mods that are on and change no
    /// race. Every other race mod this machine has on is left out.
    ///
    /// # Errors
    ///
    /// [`Missing`], naming each listed mod that is not installed.
    pub fn race_layering(&self, title: &str, listed: &[RaceMod]) -> Result<Layering, Missing> {
        let mount = NetMount {
            title,
            listed,
            received: &[],
            modules: Modules::LeaveOut,
            picks: &ModSettings::new(),
        };
        self.race_mount(&mount).map(|mount| mount.layering)
    }

    /// What this machine mounts for a network race: the layers of [`Self::race_layering`] and
    /// the modules the race runs. The received mods are no part of this machine's own set:
    /// nothing else here ever sees them.
    ///
    /// # Errors
    ///
    /// [`Missing`], naming each listed mod that is neither installed nor received.
    pub fn race_mount(&self, race: &NetMount<'_>) -> Result<Mount, Missing> {
        let slug = slug_of(race.title);
        let mut candidates = self.race_candidates(&slug);
        candidates.extend(race_candidates(race.received.iter(), &slug));
        race_mount(
            &candidates,
            race.listed,
            self.player().filter(|m| !changes_a_race(m)),
            race.modules,
            race.picks,
        )
    }

    /// Refuses a race whose module this build cannot run: without it the race would be another
    /// one than the host's.
    ///
    /// # Errors
    ///
    /// The mods of `listed` that carry a module, by name, in a build with no module host.
    pub fn refuse_unrunnable(
        &self,
        title: &str,
        listed: &[RaceMod],
        received: &[oag_mod::Mod],
    ) -> anyhow::Result<()> {
        if self.limits.extensions {
            return Ok(());
        }
        let slug = slug_of(title);
        let coded: Vec<ContentHash> = self
            .race_candidates(&slug)
            .into_iter()
            .chain(race_candidates(received.iter(), &slug))
            .filter(|m| has_rules_module(m))
            .map(whole_hash)
            .collect();
        let names: Vec<String> = listed
            .iter()
            .filter(|m| coded.contains(&m.whole))
            .map(RaceMod::label)
            .collect();
        anyhow::ensure!(
            names.is_empty(),
            "this build cannot run mod code, which the race has: {}",
            names.join(", ")
        );
        Ok(())
    }

    /// The installed race mods for the title named `title`, on or off: what a LAN host packs
    /// from for a joiner that lacks one.
    #[must_use]
    pub fn installed_race_mods(&self, title: &str) -> Vec<oag_mod::Mod> {
        self.race_candidates(&slug_of(title))
            .into_iter()
            .cloned()
            .collect()
    }

    /// The entries a recording of a race lists: of the `mounted` mod ids, those that change a
    /// load or whose module is among the `ran` ones, in id order, with the sim picks of
    /// `picks`. A track or campaign the race did not use is not listed.
    #[must_use]
    pub fn replay_entries(
        &self,
        mounted: &[String],
        ran: &[String],
        picks: &ModSettings,
    ) -> Vec<RaceMod> {
        let mut found: Vec<&oag_mod::Mod> = self
            .player
            .iter()
            .filter(|m| {
                mounted.contains(&m.manifest.id)
                    && (changes_a_load(m) || ran.contains(&m.manifest.id))
            })
            .collect();
        found.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        found.into_iter().map(|m| entry_of(m, picks)).collect()
    }

    /// The mods a rebuild of a replay mounts: each of `listed`, found by content hash among
    /// every installed mod, on or off, with the mods that are on and change no load. A mod
    /// that is on, changes one and is not listed is left out, as the recorded race was
    /// without it.
    ///
    /// # Errors
    ///
    /// [`Missing`], naming each listed mod that is not installed.
    pub fn replay_set(&self, listed: &[RaceMod]) -> Result<Vec<&oag_mod::Mod>, Missing> {
        let installed: Vec<&oag_mod::Mod> =
            self.player.iter().filter(|m| changes_a_sim(m)).collect();
        found(
            &installed,
            Identity::Content,
            listed,
            self.player().filter(|m| !changes_a_load(m)),
        )
    }
}

impl Mods {
    /// The layers a rebuild of a replay listing `listed` mounts ([`Self::replay_set`]); a
    /// room's recording mounts them as the room did (`Layering::for_network`). They are mounted
    /// in the order of `recorded`, the recording's own load order
    /// ([`oag_replay::Header::active_mods`]): of two mods setting one value the first wins, so
    /// another order can be another race. A mod `recorded` does not name goes last, in id order.
    ///
    /// # Errors
    ///
    /// [`Missing`], naming each listed mod that is not installed.
    pub fn replay_layering(
        &self,
        listed: &[RaceMod],
        recorded: &[ActiveMod],
        network: bool,
    ) -> Result<Layering, Missing> {
        let mut mounted = self.replay_set(listed)?;
        mounted.sort_by_key(|m| {
            recorded
                .iter()
                .position(|on| on.id == m.manifest.id)
                .unwrap_or(recorded.len())
        });
        let layering = layering_of(&mounted);
        Ok(if network {
            layering.for_network()
        } else {
            layering
        })
    }
}

/// What this machine says it can race of `title`, made where the result is called: it reads
/// the mods and hashes their files, so call it on a worker. An edition with no mods where they
/// will not open.
pub fn edition_reader(
    title: String,
    platform: String,
    switches: settings::Mods,
    picks: ModSettings,
) -> impl FnOnce() -> Edition + Send + 'static {
    move || {
        Mods::load(&switches).map_or_else(
            |_| Edition {
                title: title.clone(),
                platform: platform.clone(),
                build: oag_net::BUILD_VERSION.to_string(),
                ..Edition::default()
            },
            |mods| mods.edition(&title, platform.clone(), &picks),
        )
    }
}

/// Sets `options.find_race_mods` for a race: the load thread hashes the mods mounted for it,
/// for a recording's header. Nothing is read here.
pub fn attach(options: &mut oag_raceplay::Options, switches: &settings::Mods, picks: &ModSettings) {
    let (switches, picks) = (switches.clone(), picks.clone());
    options.find_race_mods = Some(oag_raceplay::race_mods::Finder(Arc::new(
        move |mounted, ran| {
            Mods::load(&switches)
                .map(|mods| mods.replay_entries(mounted, ran, &picks))
                .map_err(|e| format!("{e:#}"))
        },
    )));
}

/// Makes `options`, already carrying `header`'s launch request ([`oag_raceplay::Options::apply_replay`]),
/// mount the race mods the header lists instead of the player's switches, and run the
/// simulation modules of those mods. A room's recording mounts them as the room did
/// (`Layering::for_network`).
///
/// # Errors
///
/// The mods will not open, or [`Missing`] for a listed mod that is not installed.
pub fn mount_for_replay(
    options: &mut oag_raceplay::Options,
    header: &Header,
    switches: &settings::Mods,
    picks: &ModSettings,
) -> anyhow::Result<()> {
    let mods = Mods::load(switches)?;
    options.race_layering =
        Some(mods.replay_layering(&header.race_mods, &header.active_mods, options.network)?);
    #[cfg(feature = "extensions")]
    crate::mod_extensions::attach_listed(options, switches, picks, &header.race_mods);
    #[cfg(not(feature = "extensions"))]
    let _ = picks;
    Ok(())
}

/// What a race this machine hosts for a lobby's room mounts, out of the mods `switches` see.
///
/// # Errors
///
/// The mods will not open, or [`Missing`].
pub fn hosted_mount(
    switches: &settings::Mods,
    params: &RaceParams,
    modules: Modules,
) -> anyhow::Result<Mount> {
    Ok(Mods::load(switches)?.race_mount(&NetMount {
        title: &params.title,
        listed: &params.mods,
        received: &[],
        modules,
        picks: &ModSettings::new(),
    })?)
}
