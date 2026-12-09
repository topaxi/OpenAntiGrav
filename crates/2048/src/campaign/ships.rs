//! Which of 2048's twenty craft a profile may fly: `SP.xml`'s `WOShipModelData` rows.
//!
//! Each row names its team and livery and, at most once each, the event whose pass opens it
//! (`m_pCampaignUnlock`) and the player rank that opens it (`m_rankUnlock`). A row with
//! neither is open from the start (Feisar Speed on the EU v1.04 package). The law is
//! `ShipModelData_IsUnlocked` (`0x812d16f6`) and `ShipModelData_PostLoad` (`0x812d1808`):
//! `docs/ghidra/functions/vita-2048-eu-v104/campaign-unlocks.md`, "Which craft are open".

use oag_tables::mjolnir::campaign::{ShipModel, typedef};

use super::Document;

/// One craft's unlock terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipUnlock {
    /// `M_TEAM`, as `crate::race::NATIVE_TEAMS` spells it.
    pub team: String,
    /// `M_LIVERY`'s [`super::craft::variant_index`].
    pub variant: usize,
    /// `m_pCampaignUnlock`'s event name: passing it opens the craft.
    pub campaign_event: Option<String>,
    /// `m_rankUnlock`: reaching this player rank opens the craft; `0` is no rank term.
    /// `m_rankARUnlock` carries the same number on every row and has no reader in this law.
    pub rank: u32,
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
}

/// Every craft row of `document` with a team and a known livery, in document order.
#[must_use]
pub fn ship_unlocks(document: &Document) -> Vec<ShipUnlock> {
    document
        .by_typedef(typedef::SHIP_MODEL_DATA)
        .filter_map(|instance| {
            let model = ShipModel::from_instance(instance)?;
            if model.team.is_empty() {
                return None;
            }
            let variant = super::craft::variant_index(&model.livery)?;
            let campaign_event = instance
                .field("M_PCAMPAIGNUNLOCK")
                .and_then(oag_tables::mjolnir::Field::reference)
                .and_then(|reference| document.instance(reference.instance_id))
                .map(|event| event.name.clone());
            let rank = instance
                .field("M_RANKUNLOCK")
                .and_then(oag_tables::mjolnir::Field::int)
                .and_then(|rank| u32::try_from(rank).ok())
                .unwrap_or(0);
            Some(ShipUnlock {
                team: model.team,
                variant,
                campaign_event,
                rank,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unlock(event: Option<&str>, rank: u32) -> ShipUnlock {
        ShipUnlock {
            team: "Qirex2048".to_string(),
            variant: 0,
            campaign_event: event.map(str::to_string),
            rank,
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
    fn the_rows_read_team_variant_event_and_rank() {
        let doc = super::super::parse(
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
                    variant: 0,
                    campaign_event: Some("2048 - Event 4-2".to_string()),
                    rank: 0,
                },
                ShipUnlock {
                    team: "Qirex2048".to_string(),
                    variant: 2,
                    campaign_event: None,
                    rank: 24,
                },
            ]
        );
    }
}
