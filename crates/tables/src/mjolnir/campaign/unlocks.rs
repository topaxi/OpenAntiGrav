//! Which craft a profile may fly, and which events the rank never decides: 2048's `SP.xml`.
//!
//! Each row names its team and livery and, at most once each, the event whose pass opens it
//! (`m_pCampaignUnlock`) and the player rank that opens it (`m_rankUnlock`). A row with
//! neither is open from the start (Feisar Speed on the EU v1.04 package). The law is
//! `ShipModelData_IsUnlocked` (`0x812d16f6`) and `ShipModelData_PostLoad` (`0x812d1808`):
//! `docs/ghidra/functions/vita-2048-eu-v104/campaign-unlocks.md`, "Which craft are open".

use super::{Document, Event, ShipModel, events, typedef};

mod announce;

pub use announce::{Announcement, CardRules, Standing, announcements};

/// One craft's unlock terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipUnlock {
    /// `M_TEAM`, e.g. `"Qirex2048"`.
    pub team: String,
    /// `M_LIVERY`, e.g. `"combat"`.
    pub livery: String,
    /// `m_pCampaignUnlock`'s event name: passing it opens the craft.
    pub campaign_event: Option<String>,
    /// `m_rankUnlock`: reaching this player rank opens the craft; `0` is no rank term.
    /// `m_rankARUnlock` carries the same number on every row and has no reader in this law.
    pub rank: u32,
    /// The campaign event's `M_RankRequired`, which the locked prototype's text names.
    pub event_rank: Option<u32>,
}

/// Why a locked craft is locked, as `ShipModelData`'s info text (`0x812d1a0a`) chooses it
/// (`docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`, "The locked craft").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockedBy {
    /// Reach this player rank.
    Rank(u32),
    /// The prototype's challenge opens at this player rank.
    PrototypeRank(u32),
    /// Pass the ship-unlock event of this campaign season (a year).
    Season(u32),
}

impl ShipUnlock {
    /// Whether the craft is open: no term at all, a pass on its event (`passed`), or a player
    /// rank (`rank`, `Profile_GetXPRank`) at or above its own.
    #[must_use]
    pub fn is_open(&self, passed: impl Fn(&str) -> bool, rank: u32) -> bool {
        let by_event = self.campaign_event.as_deref().is_some_and(&passed);
        let by_rank = self.rank != 0 && rank >= self.rank;
        (self.campaign_event.is_none() && self.rank == 0) || by_event || by_rank
    }

    /// What the locked craft's info panel says, or `None` where the original writes nothing.
    ///
    /// The original keys the season on the team (Qirex `2048`, AG Systems `2049`, Piranha
    /// `2050`); this reads the year off the event's own name, which gives the same three.
    #[must_use]
    pub fn locked_by(&self, prototype_livery: &str) -> Option<LockedBy> {
        if self.livery == prototype_livery {
            return self.event_rank.map(LockedBy::PrototypeRank);
        }
        if self.rank != 0 {
            return Some(LockedBy::Rank(self.rank));
        }
        let year = self.campaign_event.as_deref()?.split_whitespace().next()?;
        year.parse().ok().map(LockedBy::Season)
    }
}

/// Every craft row of `document` with a team, in document order.
#[must_use]
pub fn ship_unlocks(document: &Document) -> Vec<ShipUnlock> {
    document
        .by_typedef(typedef::SHIP_MODEL_DATA)
        .filter_map(|instance| {
            let model = ShipModel::from_instance(instance)?;
            if model.team.is_empty() {
                return None;
            }
            let event = instance
                .field("M_PCAMPAIGNUNLOCK")
                .and_then(crate::mjolnir::Field::reference)
                .and_then(|reference| document.instance(reference.instance_id));
            let campaign_event = event.map(|event| event.name.clone());
            let event_rank = event
                .and_then(|event| event.field("M_RankRequired"))
                .and_then(crate::mjolnir::Field::int)
                .and_then(|rank| u32::try_from(rank).ok())
                .filter(|rank| *rank != 0);
            let rank = instance
                .field("M_RANKUNLOCK")
                .and_then(crate::mjolnir::Field::int)
                .and_then(|rank| u32::try_from(rank).ok())
                .unwrap_or(0);
            Some(ShipUnlock {
                team: model.team,
                livery: model.livery,
                campaign_event,
                rank,
                event_rank,
            })
        })
        .collect()
}

/// The instance ids of every chain member: an event with an `M_PNEXTEVENT` or
/// `M_PBRANCHEVENT`, and every event reachable along those edges.
///
/// `GameModeBase_MarkChain` (`0x812b40ba`) sets the flag recursively from every event with a next
/// or branch, and `Campaign_UnlockEvents` (`0x812b5b6c`) promotes only events without it, so the
/// rank test (`M_RankRequired`) never decides a chain member: a pass opens one through
/// `GameModeBase_SetProgress`, whatever the rank
/// (`docs/ghidra/functions/vita-2048-eu-v104/campaign-unlocks.md`, "The rank gate").
#[must_use]
pub fn chain_members(document: &Document) -> Vec<i64> {
    let all = events(document);
    let mut members: Vec<i64> = Vec::new();
    for event in &all {
        let edges = [event.next_event, event.branch_event];
        if edges.iter().any(Option::is_some) && !members.contains(&event.instance_id) {
            members.push(event.instance_id);
        }
        for target in edges.into_iter().flatten() {
            if !members.contains(&target.instance_id) {
                members.push(target.instance_id);
            }
        }
    }
    members
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unlock(event: Option<&str>, rank: u32) -> ShipUnlock {
        ShipUnlock {
            team: "Qirex2048".to_string(),
            livery: "combat".to_string(),
            campaign_event: event.map(str::to_string),
            rank,
            event_rank: None,
        }
    }

    #[test]
    fn a_craft_with_no_term_is_open_from_the_start() {
        assert!(unlock(None, 0).is_open(|_| false, 0));
    }

    #[test]
    fn a_campaign_craft_opens_on_its_events_pass_only() {
        let craft = unlock(Some("2048 - Event 4-2"), 0);
        assert!(!craft.is_open(|_| false, 50));
        assert!(!craft.is_open(|name| name == "2048 - Event 4-1", 0));
        assert!(craft.is_open(|name| name == "2048 - Event 4-2", 0));
    }

    #[test]
    fn a_rank_craft_opens_at_its_rank() {
        let craft = unlock(None, 24);
        assert!(!craft.is_open(|_| true, 23));
        assert!(craft.is_open(|_| false, 24));
    }

    #[test]
    fn the_rows_read_team_livery_event_and_rank() {
        let doc = crate::mjolnir::parse(
            r#"<mjolnir>
<instance instanceid="1" typedefid="-1915183557" name="2048 - Event 4-2"><DATA></DATA></instance>
<instance instanceid="10" typedefid="520725191" name="Qirex_Combat"><DATA>
<M_TEAM name="m_team" type="char" length="1" typedefid="1"><ARRAY value="Qirex2048"/></M_TEAM>
<M_LIVERY name="m_livery" type="char" length="1" typedefid="1"><ARRAY value="combat"/></M_LIVERY>
<M_PCAMPAIGNUNLOCK name="m_pCampaignUnlock" type="GameModeBase" length="1" typedefid="-1915183557"><ARRAY value="1" typedefid="-1915183557"/></M_PCAMPAIGNUNLOCK>
</DATA></instance>
<instance instanceid="11" typedefid="520725191" name="Qirex_Speed"><DATA>
<M_TEAM name="m_team" type="char" length="1" typedefid="1"><ARRAY value="Qirex2048"/></M_TEAM>
<M_LIVERY name="m_livery" type="char" length="1" typedefid="1"><ARRAY value="speed"/></M_LIVERY>
<M_RANKUNLOCK name="m_rankUnlock" type="u32" length="1" typedefid="2"><ARRAY value="24"/></M_RANKUNLOCK>
</DATA></instance>
<instance instanceid="12" typedefid="520725191" name="WINGMAN"><DATA></DATA></instance>
</mjolnir>"#,
        );
        assert_eq!(
            ship_unlocks(&doc),
            vec![
                ShipUnlock {
                    team: "Qirex2048".to_string(),
                    livery: "combat".to_string(),
                    campaign_event: Some("2048 - Event 4-2".to_string()),
                    rank: 0,
                    event_rank: None,
                },
                ShipUnlock {
                    team: "Qirex2048".to_string(),
                    livery: "speed".to_string(),
                    campaign_event: None,
                    rank: 24,
                    event_rank: None,
                },
            ]
        );
    }
}
