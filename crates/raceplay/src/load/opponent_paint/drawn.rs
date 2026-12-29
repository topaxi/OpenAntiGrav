//! Each opponent's hull model and paint.

use oag_display::display::OpponentPaint;
use oag_title::player_skin::OpponentPaintRule;

use super::{field_hull, is_opponent, mode_paints};
use crate::catalogue::Team;

/// What one opponent wears.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::load) struct Chosen {
    /// The hull stem it flies, where not its team's own.
    hull_variant: Option<String>,
    /// The paint over it, as [`oag_livery::ship_skin::apply`] takes it.
    skin: Option<String>,
}

impl Chosen {
    /// The archive entry of the paint over the hull.
    pub(in crate::load) fn skin(&self) -> Option<&str> {
        self.skin.as_deref()
    }

    /// The hull and paint the livery is given.
    #[cfg(feature = "view")]
    pub(in crate::load) fn worn(&self) -> crate::load::looks::Worn<'_> {
        crate::load::looks::Worn {
            hull_variant: self.hull_variant.as_deref(),
            skin: self.skin.as_deref(),
        }
    }
}

/// The player's picks and the row's choice, for [`choose`].
struct Picks<'a> {
    choice: OpponentPaint,
    skin: Option<&'a str>,
    hull: Option<&'a str>,
    seed: u64,
    /// The mode paints every craft: only the player's pictures for it are drawn.
    forced: bool,
}

/// Every slot's [`Chosen`], `None` where a person flies or the craft wears its own.
pub(in crate::load) fn field(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    options: &crate::Options,
    slot_teams: &[String],
    (hull_variant, circuit_hull): (Option<&str>, Option<&'static str>),
    report: &mut Vec<String>,
) -> Vec<Option<Chosen>> {
    let Some(rule) = title.race.opponent_paint else {
        return Vec::new();
    };
    // An Eliminator paints every craft itself, save for the pictures that say they are for it.
    let forced = crate::load::looks::mode_forces_skin(title.race, options.mode);
    if options.network
        || (mode_paints(title, options.mode)
            && !(forced && options.opponent_paint == OpponentPaint::Random))
    {
        return Vec::new();
    }
    let documents = crate::load::looks::documents(archives, title, "opponent paint", report);
    let declared = crate::catalogue::all_teams(&documents);
    let picks = Picks {
        choice: options.opponent_paint,
        skin: options.skin.as_deref(),
        hull: field_hull(title, options, hull_variant),
        seed: options.roster_seed(),
        forced,
    };
    // A replay names none of this machine's pictures, so it draws none, and a build with no view
    // has no skin folder.
    #[cfg(not(feature = "view"))]
    let own = {
        let _ = circuit_hull;
        std::collections::HashMap::<String, Vec<(String, String)>>::new()
    };
    #[cfg(not(feature = "view"))]
    let own = |team: &str| own.get(team).cloned().unwrap_or_default();
    #[cfg(feature = "view")]
    let scanned = match title.race.player_skins {
        Some(skins) if picks.choice == OpponentPaint::Random && options.recorded_mods.is_none() => {
            oag_livery::user_skin::scan_among(&oag_livery::user_skin::roots(), skins, slot_teams)
        }
        _ => Default::default(),
    };
    #[cfg(feature = "view")]
    let own = |team: &str| -> Vec<(String, String)> {
        scanned
            .get(team)
            .into_iter()
            .flatten()
            .filter(|skin| {
                skin.flies(
                    options.mode,
                    title.race.eliminator_skin.is_some(),
                    title
                        .race
                        .player_skins
                        .and_then(|skins| skins.own_hull(circuit_hull)),
                )
            })
            .map(|skin| (skin.id(), oag_livery::user_skin::entry(&skin.path)))
            .collect()
    };
    let chosen: Vec<Option<Chosen>> = slot_teams
        .iter()
        .enumerate()
        .map(|(slot, team)| {
            if !is_opponent(slot, options) {
                return None;
            }
            let declared = declared.iter().find(|d| d.id.eq_ignore_ascii_case(team));
            let own = own(team);
            let has_hull = picks.hull.is_some_and(|variant| {
                let ships = title.race.ships_for(team);
                let entry = ships.hull_entry_name(team, None, Some(variant));
                archives.read_name(&entry).is_ok()
            });
            choose(rule, &picks, slot, declared, &own, has_hull)
        })
        .collect();
    if chosen.iter().any(Option::is_some) {
        let worn: Vec<String> = chosen
            .iter()
            .enumerate()
            .filter_map(|(slot, chosen)| {
                let chosen = chosen.as_ref()?;
                Some(format!(
                    "slot {slot} {} {}",
                    chosen.hull_variant.as_deref().unwrap_or("ship"),
                    chosen.skin.as_deref().unwrap_or("normal paint")
                ))
            })
            .collect();
        report.push(format!(
            "opponent paint {}: {}",
            picks.choice,
            worn.join(", ")
        ));
    }
    chosen
}

/// What the opponent in `slot` wears, of a team declaring `declared` with the player's `own`
/// pictures `(id, entry)`.
///
/// `RANDOM` takes the paint whose draw off the seed, the slot and its own id is highest, so a
/// picture that is gone leaves every other opponent's draw as it was.
fn choose(
    rule: &OpponentPaintRule,
    picks: &Picks<'_>,
    slot: usize,
    declared: Option<&Team>,
    own: &[(String, String)],
    has_hull: bool,
) -> Option<Chosen> {
    let disc = |name: &str| {
        declared
            .and_then(|team| team.skin(name))
            .map(|skin| skin.location.clone())
    };
    match picks.choice {
        OpponentPaint::Original => {
            let chosen = Chosen {
                hull_variant: picks.hull.filter(|_| has_hull).map(str::to_string),
                skin: picks
                    .skin
                    .and_then(|skin| rule.follows(skin))
                    .and_then(disc),
            };
            (chosen != Chosen::default()).then_some(chosen)
        }
        OpponentPaint::Random => {
            let disc_paints = std::iter::once((String::new(), None))
                .chain(
                    [rule.alternative, rule.eliminator]
                        .into_iter()
                        .flatten()
                        .filter_map(|name| Some((name.to_string(), Some(disc(name)?)))),
                )
                .filter(|_| !picks.forced);
            let paints = disc_paints.chain(
                own.iter()
                    .map(|(id, entry)| (id.clone(), Some(entry.clone()))),
            );
            let (_, skin) = paints.max_by_key(|(id, _)| draw(picks.seed, slot, id))?;
            Some(Chosen {
                hull_variant: None,
                skin,
            })
        }
    }
}

/// One paint's draw, off a generator of its own.
fn draw(seed: u64, slot: usize, id: &str) -> u32 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let slot = (slot as u64).to_le_bytes();
    for byte in seed.to_le_bytes().into_iter().chain(slot).chain(id.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    oag_core::rng::Rng::new(hash).next_u32()
}

#[cfg(test)]
mod tests;
