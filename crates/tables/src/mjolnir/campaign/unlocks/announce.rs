//! What a finished race announces: the cards the post-race unlock screen queues.
//!
//! `GameModeBase_OnRaceEnd` (`0x812b4872`) queues them after banking the race's XP: the
//! first pass of one event unlocks the chrome skins, then one card per kind of rank-bound
//! event that has just become unlockable, then (`ShipModelData_AnnounceUnlocks`,
//! `0x812d244e`) one card per craft newly opened. The queue is a difference between the
//! profile before the race and after it, so this takes both
//! (`docs/ghidra/functions/vita-2048-eu-v104/unlock-presentation.md`, "The cards").
//! The per-event card (`m_pUnlockData`) is empty on every event of the shipped file.

use super::{Document, Event, chain_members, events, ship_unlocks};

/// The profile at one side of a race.
#[derive(Clone, Copy)]
pub struct Standing<'a> {
    /// Whether an event of the campaign has been passed.
    pub passed: &'a dyn Fn(&str) -> bool,
    /// The player rank (`Profile_GetXPRank`).
    pub rank: u32,
}

impl std::fmt::Debug for Standing<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Standing")
            .field("rank", &self.rank)
            .finish_non_exhaustive()
    }
}

/// The title's card rules: which event unlocks the chrome skins and which button shapes
/// share a card.
#[derive(Debug, Clone, Copy)]
pub struct CardRules<'a> {
    /// The event whose first pass unlocks the chrome skins.
    pub chrome_event: &'a str,
    /// One entry per kind card, in queue order: the `M_BUTTONSHAPE` values that make it.
    pub kinds: &'a [&'a [i64]],
}

/// One card to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Announcement {
    /// The chrome liveries.
    Chrome,
    /// [`CardRules::kinds`] by index.
    Kind(usize),
    /// A newly opened craft, by its `M_TEAM` and `M_LIVERY`.
    Craft {
        /// `M_TEAM`.
        team: String,
        /// `M_LIVERY`.
        livery: String,
    },
}

/// The cards a race that moved the profile from `before` to `after` queues, in the
/// original's order.
#[must_use]
pub fn announcements(
    document: &Document,
    rules: &CardRules<'_>,
    before: &Standing<'_>,
    after: &Standing<'_>,
) -> Vec<Announcement> {
    let mut cards = Vec::new();
    if !(before.passed)(rules.chrome_event) && (after.passed)(rules.chrome_event) {
        cards.push(Announcement::Chrome);
    }
    // `Campaign_AnyKindUnlockable` looks at events still at progress 0, which a chain member
    // leaves through its predecessor's pass, never through the rank.
    let chain = chain_members(document);
    let all = events(document);
    for (index, shapes) in rules.kinds.iter().enumerate() {
        let newly = all.iter().any(|event| {
            !chain.contains(&event.instance_id)
                && shape_of(document, event).is_some_and(|shape| shapes.contains(&shape))
                && !unlockable(document, event, before)
                && unlockable(document, event, after)
        });
        if newly {
            cards.push(Announcement::Kind(index));
        }
    }
    for craft in ship_unlocks(document) {
        if !craft.is_open(before.passed, before.rank) && craft.is_open(after.passed, after.rank) {
            cards.push(Announcement::Craft {
                team: craft.team,
                livery: craft.livery,
            });
        }
    }
    cards
}

fn shape_of(document: &Document, event: &Event) -> Option<i64> {
    document
        .instance(event.instance_id)?
        .field("M_BUTTONSHAPE")
        .and_then(crate::mjolnir::Field::int)
}

/// `GameModeBase_IsUnlockable` (`0x812b3a76`): forced, or the rank reached and the required
/// event passed.
fn unlockable(document: &Document, event: &Event, standing: &Standing<'_>) -> bool {
    if event.force_always_unlocked == Some(true) {
        return true;
    }
    let ranked = event
        .rank_required
        .is_none_or(|rank| u32::try_from(rank).map_or(true, |rank| standing.rank >= rank));
    let required = event.required_event.as_ref().is_none_or(|reference| {
        document
            .instance(reference.instance_id)
            .is_some_and(|required| (standing.passed)(&required.name))
    });
    ranked && required
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rank-15 speed lap that also needs `Final` passed, a prototype challenge at rank 10,
    /// a chain member of the same shape, and a craft opened by `Final`.
    fn document() -> Document {
        crate::mjolnir::parse(
            r#"<mjolnir>
<instance instanceid="1" typedefid="-1915183557" name="Final"><DATA>
<M_PNEXTEVENT name="m_pNextEvent" type="GameModeBase" length="1" typedefid="-1915183557"><ARRAY value="4" typedefid="-1915183557"/></M_PNEXTEVENT>
</DATA></instance>
<instance instanceid="2" typedefid="-1915183557" name="Lap"><DATA>
<M_BUTTONSHAPE name="m_buttonShape" type="CanvasButtonShape" length="1" typedefid="1"><ARRAY value="5"/></M_BUTTONSHAPE>
<M_RankRequired name="m_RankRequired" type="s32" length="1" typedefid="1"><ARRAY value="15"/></M_RankRequired>
<M_PEVENTREQUIRED name="m_pEventRequired" type="GameModeBase" length="1" typedefid="-1915183557"><ARRAY value="1" typedefid="-1915183557"/></M_PEVENTREQUIRED>
</DATA></instance>
<instance instanceid="3" typedefid="-1915183557" name="Proto"><DATA>
<M_BUTTONSHAPE name="m_buttonShape" type="CanvasButtonShape" length="1" typedefid="1"><ARRAY value="4"/></M_BUTTONSHAPE>
<M_RankRequired name="m_RankRequired" type="s32" length="1" typedefid="1"><ARRAY value="10"/></M_RankRequired>
</DATA></instance>
<instance instanceid="4" typedefid="-1915183557" name="Chained"><DATA>
<M_BUTTONSHAPE name="m_buttonShape" type="CanvasButtonShape" length="1" typedefid="1"><ARRAY value="4"/></M_BUTTONSHAPE>
<M_RankRequired name="m_RankRequired" type="s32" length="1" typedefid="1"><ARRAY value="12"/></M_RankRequired>
</DATA></instance>
<instance instanceid="10" typedefid="520725191" name="Qirex_Combat"><DATA>
<M_TEAM name="m_team" type="char" length="1" typedefid="1"><ARRAY value="Qirex2048"/></M_TEAM>
<M_LIVERY name="m_livery" type="char" length="1" typedefid="1"><ARRAY value="combat"/></M_LIVERY>
<M_PCAMPAIGNUNLOCK name="m_pCampaignUnlock" type="GameModeBase" length="1" typedefid="-1915183557"><ARRAY value="1" typedefid="-1915183557"/></M_PCAMPAIGNUNLOCK>
</DATA></instance>
</mjolnir>"#,
        )
    }

    const RULES: CardRules<'static> = CardRules {
        chrome_event: "Final",
        kinds: &[&[5, 6], &[4]],
    };

    fn cards(before: (&[&str], u32), after: (&[&str], u32)) -> Vec<Announcement> {
        let passed_before = |name: &str| before.0.contains(&name);
        let passed_after = |name: &str| after.0.contains(&name);
        announcements(
            &document(),
            &RULES,
            &Standing {
                passed: &passed_before,
                rank: before.1,
            },
            &Standing {
                passed: &passed_after,
                rank: after.1,
            },
        )
    }

    #[test]
    fn the_cards_come_chrome_first_then_kinds_then_craft() {
        assert_eq!(
            cards((&[], 9), (&["Final"], 15)),
            vec![
                Announcement::Chrome,
                Announcement::Kind(0),
                Announcement::Kind(1),
                Announcement::Craft {
                    team: "Qirex2048".to_string(),
                    livery: "combat".to_string(),
                },
            ]
        );
    }

    #[test]
    fn a_card_shows_once_and_a_chain_member_never() {
        assert!(cards((&["Final"], 15), (&["Final"], 16)).is_empty());
        // Rank 12 reaches only the chain member.
        assert!(cards((&["Final"], 10), (&["Final"], 12)).is_empty());
    }

    #[test]
    fn a_rank_card_needs_its_required_event_too() {
        assert_eq!(cards((&[], 14), (&[], 15)), vec![]);
        assert_eq!(
            cards((&["Final"], 14), (&["Final"], 15)),
            vec![Announcement::Kind(0)]
        );
    }
}
