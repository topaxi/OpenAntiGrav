//! Which teams the grid draws from, and which of their craft each opponent
//! flies.
//!
//! Two title rules, both data. [`oag_title::GuestRoster::grid_split`] keeps a
//! grid on the player's side of a title's two rosters (2048 and Omega: a
//! 2048-era pick meets 2048-era craft, an HD-derived pick HD-derived ones,
//! `docs/gameplay/2048-grid-field.md`).
//! [`oag_title::TeamVariants::opponents_match_player_variant`] puts every
//! opponent on the player's variant (HD/Fury's player on `_c1` faces `_c1`
//! hulls). Each slot's own handling loads on every title, whatever the rules.

use super::handling;

/// The variant table of the roster `player` is picked from: the guest roster's
/// where the grid splits and the pick is a guest, else the title's own.
fn own_table(
    race: &oag_title::RaceDefaults,
    player: &str,
) -> Option<&'static oag_title::TeamVariants> {
    match race.guest_roster.filter(|guest| guest.grid_split.is_some()) {
        Some(guest) if on_guest_side(guest, player) => Some(guest.variants),
        _ => race.team_variants,
    }
}

/// Whether `id`, bare or combined, in any case, is one of `guest`'s teams.
fn on_guest_side(guest: &oag_title::GuestRoster, id: &str) -> bool {
    let bare = guest
        .variants
        .teams
        .iter()
        .any(|team| team.eq_ignore_ascii_case(id));
    bare || guest.variants.split_ignore_case(id).is_some()
}

/// The pick's own roster table when it declares the variant rule, else `None`.
fn table(race: &oag_title::RaceDefaults, player: &str) -> Option<&'static oag_title::TeamVariants> {
    own_table(race, player).filter(|variants| variants.opponents_match_player_variant)
}

/// `id` split by `variants`. A title whose grid splits takes the id in any
/// case: 2048's default team is `feisar2048\3` where its table spells
/// `Feisar2048`.
fn split(
    race: &oag_title::RaceDefaults,
    variants: &oag_title::TeamVariants,
    id: &str,
) -> Option<(&'static str, &'static str)> {
    if race
        .guest_roster
        .is_some_and(|guest| guest.grid_split.is_some())
    {
        variants.split_ignore_case(id)
    } else {
        variants.split(id)
    }
}

/// What the roster draw picks opponents from.
pub(super) enum Pool {
    /// One id per team: Pulse's draw.
    Teams(Vec<String>),
    /// Each team's craft ids, with the player's team among them: every other
    /// team once before any team repeats.
    Craft {
        teams: Vec<Vec<String>>,
        own: Option<usize>,
    },
}

impl Pool {
    /// The id each grid slot flies, the player first. `authored` is the
    /// event's own grid ([`crate::Options::grid_teams`]), which a draw of craft
    /// works round.
    pub(super) fn draw(
        &self,
        player: &str,
        authored: &[Option<String>],
        slots: usize,
        seed: u64,
    ) -> Vec<String> {
        match self {
            Self::Teams(ids) => oag_race::roster::teams_for_slots(player, ids, slots, seed),
            Self::Craft { teams, own } => {
                oag_race::roster::craft_for_slots(player, *own, teams, authored, slots, seed)
            }
        }
    }
}

/// The ids the roster draw picks opponents from.
///
/// A title whose grid splits narrows `available` to the player's side of it.
/// Otherwise `available` without the
/// player's own team in any of its variants, so a player on `Feisar_c1` never
/// faces `Feisar`, and unchanged for a title with no families (its own
/// exact-id filter in `oag_race::roster::teams_for_slots` stands).
pub(super) fn pool(
    race: &oag_title::RaceDefaults,
    player: &str,
    available: &[String],
    report: &mut Vec<String>,
) -> Pool {
    if let Some(guest) = race.guest_roster
        && let Some(grid) = guest.grid_split
    {
        return split_pool(race, guest, grid, player, available, report);
    }
    let Some(variants) = table(race, player) else {
        return Pool::Teams(available.to_vec());
    };
    let Some((base, _)) = variants.split(player) else {
        return Pool::Teams(available.to_vec());
    };
    Pool::Teams(
        available
            .iter()
            .filter(|team| variants.split(team).is_none_or(|(b, _)| b != base))
            .cloned()
            .collect(),
    )
}

/// [`pool`] on a title whose grid splits.
///
/// A numbered roster (every variant suffixed) is drawn from its table, not
/// from `available`: a bare id names no craft, and the front end leaves those
/// out of the list it passes. Each of its teams flies
/// [`oag_title::GridSplit::numbered_craft`], **the player's team included**
/// (the original's 2048-era grids field it), and a team `available` names that
/// belongs to neither roster (a mod's) joins as a team of one craft. A
/// suffixed roster is drawn without the player's team in any variant.
fn split_pool(
    race: &oag_title::RaceDefaults,
    guest: &oag_title::GuestRoster,
    grid: oag_title::GridSplit,
    player: &str,
    available: &[String],
    report: &mut Vec<String>,
) -> Pool {
    let guest_side = on_guest_side(guest, player);
    let own = own_table(race, player);
    let player_base = own
        .and_then(|variants| variants.split_ignore_case(player))
        .map_or(player, |(base, _)| base);
    let is_players = |team: &str| {
        let base = own
            .and_then(|variants| variants.split_ignore_case(team))
            .map_or(team, |(base, _)| base);
        base.eq_ignore_ascii_case(player_base)
    };
    let numbered = own.filter(|variants| {
        variants
            .variants
            .iter()
            .all(|variant| !variant.suffix.is_empty())
    });
    let others = available
        .iter()
        .filter(|team| on_guest_side(guest, team) == guest_side && !is_players(team))
        .filter(|team| {
            numbered.is_none_or(|variants| {
                !variants.teams.iter().any(|t| t.eq_ignore_ascii_case(team))
                    && variants.split_ignore_case(team).is_none()
            })
        })
        .cloned();
    let pool = match numbered {
        Some(variants) => {
            let mut teams: Vec<Vec<String>> = variants
                .teams
                .iter()
                .map(|team| {
                    grid.numbered_craft
                        .iter()
                        .map(|suffix| variants.join.combine(team, suffix))
                        .collect()
                })
                .collect();
            let own = variants
                .teams
                .iter()
                .position(|team| team.eq_ignore_ascii_case(player_base));
            teams.extend(others.map(|team| vec![team]));
            Pool::Craft { teams, own }
        }
        None => Pool::Teams(others.collect()),
    };
    let ids = match &pool {
        Pool::Teams(ids) => ids.len(),
        Pool::Craft { teams, .. } => teams.iter().map(Vec::len).sum(),
    };
    report.push(format!(
        "grid pool: {ids} id(s) from the roster {player} is picked from; the other roster's \
         hulls never join it (docs/gameplay/2048-grid-field.md)"
    ));
    pool
}

/// Moves every AI slot onto the player's exact variant: its base team kept, the
/// player's suffix applied. A slot the table does not recognise is left alone,
/// and so is a seated person's (`seated` slots after the first): they picked
/// their own variant.
pub(super) fn follow_player(
    race: &oag_title::RaceDefaults,
    slot_teams: &mut [String],
    seated: usize,
    report: &mut Vec<String>,
) {
    let Some(player) = slot_teams.first() else {
        return;
    };
    let Some(variants) = table(race, player) else {
        return;
    };
    let Some((_, suffix)) = split(race, variants, player) else {
        return;
    };
    for team in slot_teams.iter_mut().skip(1 + seated) {
        if let Some((base, _)) = split(race, variants, team) {
            *team = variants.join.combine(base, suffix);
        }
    }
    report.push(format!(
        "opponents fly the player's variant {suffix:?} in their own team's directory: {}",
        slot_teams.join(", ")
    ));
}

/// Moves every slot, the player's and a seated person's included, onto its team's `suffix`
/// variant, where the roster it is from ships one.
pub(super) fn fly_variant(
    race: &oag_title::RaceDefaults,
    slot_teams: &mut [String],
    suffix: &str,
    report: &mut Vec<String>,
) {
    for team in slot_teams.iter_mut() {
        let Some(variants) = own_table(race, team) else {
            continue;
        };
        // Any case: a title's default team id is lowercase where its table is not.
        if let Some((base, _)) = variants.split_ignore_case(team)
            && variants.variants.iter().any(|v| v.suffix == suffix)
        {
            *team = variants.join.combine(base, suffix);
        }
    }
    report.push(format!(
        "every craft flies the {suffix:?} variant of its team: {}",
        slot_teams.join(", ")
    ));
}

/// The shield slot every craft of the race starts on: [`Options::skill_level`] where the title
/// reads the difficulty into the slot (`CraftLaws::shield_by_skill`), else the Medium slot, said
/// in the report when the difficulty would have moved it.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(super) fn skill_level(
    options: &super::Options,
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> u8 {
    if title
        .race
        .craft_laws
        .is_none_or(|laws| laws.shield_by_skill.value)
    {
        return options.skill_level();
    }
    if options.skill_level() != oag_gameplay::handling::DEFAULT_SKILL_LEVEL {
        report.push(format!(
            "shield: {} has not measured which difficulty picks the shield slot; every craft \
             starts on the Medium slot",
            title.name
        ));
    }
    oag_gameplay::handling::DEFAULT_SKILL_LEVEL
}

/// What the race fixes for every craft's handling whatever its team: the class, the pad
/// tunables, `<Special>` and the shield slot of the difficulty.
pub(super) struct Shared<'a> {
    pub class: &'a str,
    pub pad_tunables: handling::SpeedupPads,
    pub special: handling::Special,
    pub skill_level: u8,
}

/// What each slot reads off its own team's file; `None` where it flies the player's.
pub(super) struct OpponentTuning {
    pub(super) handling: Vec<Option<oag_physics::Handling>>,
    pub(super) armament: Vec<Option<oag_weapons::armament::CraftArmament>>,
    pub(super) shake_scales: Vec<Option<f32>>,
}

/// Each AI slot's own handling and weapon counts on every title, `None` where it flies the
/// player's (the slot's team is the player's, or its file would not load - said
/// in the report, never invented). The class, pad tunables, `<Special>` and shield slot are the
/// race's, as they are for the player.
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(super) fn opponent_handling(
    archives: &mut oag_assets::Archives,
    race: &oag_title::RaceDefaults,
    slot_teams: &[String],
    shared: &Shared,
    report: &mut Vec<String>,
) -> OpponentTuning {
    let Shared {
        class,
        pad_tunables,
        special,
        skill_level,
    } = *shared;
    let mut out = vec![None; slot_teams.len()];
    let mut counts = vec![None; slot_teams.len()];
    let mut shakes = vec![None; slot_teams.len()];
    let Some(player) = slot_teams.first() else {
        return OpponentTuning {
            handling: out,
            armament: counts,
            shake_scales: shakes,
        };
    };
    for (slot, team) in slot_teams.iter().enumerate().skip(1) {
        if team == player {
            continue;
        }
        let name = handling::entry_name_in(race.handling_dir_for(team), team);
        let loaded = archives
            .read_name(&name)
            .map_err(|e| e.to_string())
            .and_then(|blob| handling::from_blob(&blob).map_err(|e| e.to_string()))
            .and_then(|stats| {
                let mut handling =
                    oag_gameplay::handling_for(&stats, class, pad_tunables, special, skill_level)
                        .ok_or_else(|| format!("authors no <Class name=\"{class}\">"))?;
                super::code_laws::apply(&mut handling, &stats, class, race.craft_laws);
                Ok((
                    handling,
                    oag_weapons::armament::CraftArmament::from_stats(&stats),
                    stats.camera_shake_multiplier.unwrap_or(1.0),
                ))
            });
        match loaded {
            Ok((handling, armament, shake)) => {
                shakes[slot] = Some(shake);
                out[slot] = Some(handling);
                counts[slot] = Some(armament);
            }
            Err(error) => report.push(format!(
                "{name}: {error} - slot {slot} flies the player's tuning instead"
            )),
        }
    }
    OpponentTuning {
        handling: out,
        armament: counts,
        shake_scales: shakes,
    }
}

#[cfg(test)]
mod tests;

/// One race in [`PROTOTYPE_CHANCE`] fields a prototype. **Chosen, not measured.**
const PROTOTYPE_CHANCE: u32 = 3;

/// What separates the prototype draw's stream from the roster draw's, so a race that may not
/// field one consumes exactly the numbers it did.
const PROTOTYPE_STREAM: u64 = 0x50_52_4F_54_4F;

/// The roster `team` (bare or with its craft) is picked from, where that roster has prototype
/// ships, and their craft suffix. Only 2048 declares one.
#[must_use]
pub fn prototype_roster(
    race: &oag_title::RaceDefaults,
    team: &str,
) -> Option<(&'static oag_title::TeamVariants, &'static str)> {
    let suffix = race.guest_roster?.grid_split?.prototype_craft?;
    let roster = own_table(race, team)?;
    let base = roster
        .split_ignore_case(team)
        .map_or(team, |(base, _)| base);
    let numbered = roster
        .variants
        .iter()
        .any(|variant| variant.suffix == suffix);
    let listed = roster
        .teams
        .iter()
        .any(|own| own.eq_ignore_ascii_case(base));
    (numbered && listed).then_some((roster, suffix))
}

/// In one race in [`PROTOTYPE_CHANCE`], turns one opponent's craft into its own team's
/// prototype: an opponent slot the draw, not an event or a person, filled. Which race, which
/// slot, and so which team's prototype, come from `seed`.
pub(super) fn field_prototype(
    race: &oag_title::RaceDefaults,
    slot_teams: &mut [String],
    authored: &[Option<String>],
    seated: usize,
    seed: u64,
    report: &mut Vec<String>,
) {
    // The player's roster only: a pick from the other one races the other one.
    let Some((roster, suffix)) = slot_teams
        .first()
        .and_then(|player| prototype_roster(race, player))
    else {
        return;
    };
    let open: Vec<(usize, &'static str)> = slot_teams
        .iter()
        .enumerate()
        .skip(1 + seated)
        .filter(|&(slot, _)| authored.get(slot - 1).is_none_or(Option::is_none))
        .filter_map(|(slot, id)| roster.split_ignore_case(id).map(|(team, _)| (slot, team)))
        .collect();
    let mut rng = oag_core::rng::Rng::new(seed ^ PROTOTYPE_STREAM);
    if open.is_empty() || rng.below(PROTOTYPE_CHANCE) != 0 {
        return;
    }
    let (slot, team) = open[rng.below(open.len() as u32) as usize];
    slot_teams[slot] = roster.join.combine(team, suffix);
    report.push(format!(
        "grid: slot {slot} flies {team}'s prototype ({}), drawn from the race seed",
        slot_teams[slot]
    ));
}
