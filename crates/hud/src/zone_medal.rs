//! The badge a Zone race raises as the zone passes a campaign cell's medal targets.
//!
//! The layout authors one `<Image>` for it, disabled, and the executable swaps the picture by
//! tier and difficulty. [`add_variants`] gives each pairing its own copy of the widget, so the
//! sheet holds every picture; [`sprite`] draws the one the run has reached.
//! `docs/rendering/2048-zone-frame.md`, "The Zone medal badge is the cell's zone targets".

use oag_tables::race_campaign::{Difficulty, Medal, evaluate_targets};
use oag_title::ZoneMedalBadge;
use oag_ui::frontend::Draw;

use crate::draw::{Context, sprite_draw};
use crate::{Layout, Readout};

const TIERS: [Medal; 3] = [Medal::Gold, Medal::Silver, Medal::Bronze];
const RUNGS: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];

fn variant(widget: &str, tier: usize, rung: usize) -> String {
    format!("{widget}.{tier}.{rung}")
}

/// Adds one widget per tier and difficulty, each a copy of the layout's `widget` with that
/// pairing's picture. Nothing where the layout authors no such widget.
pub fn add_variants(layout: &mut Layout, badge: &ZoneMedalBadge) {
    let Some(authored) = layout.sprite(badge.widget).cloned() else {
        return;
    };
    for (tier, row) in badge.textures.iter().enumerate() {
        for (rung, src) in row.iter().enumerate() {
            let mut copy = authored.clone();
            copy.name = variant(badge.widget, tier, rung);
            copy.src = (*src).to_string();
            layout.sprites.push(copy);
        }
    }
}

/// The badge to draw: the best tier the zone has reached, in the cell's difficulty.
pub(super) fn sprite(cx: &Context<'_>, readout: &Readout) -> Option<Draw> {
    let badge = cx.art.zone_medal_badge?;
    let (targets, rung) = readout.cell_medals?;
    if readout.mode != oag_race::Mode::Zone || readout.zone == 0 {
        return None;
    }
    let medal = evaluate_targets(
        &[targets.gold, targets.silver, targets.bronze],
        i64::from(readout.zone),
        true,
    )?;
    let tier = TIERS.iter().position(|&t| t == medal)?;
    let rung = RUNGS.iter().position(|&r| r == rung)?;
    sprite_draw(
        cx.layout.sprite(&variant(badge.widget, tier, rung))?,
        cx.sheet,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tier_and_difficulty_gets_its_own_picture() {
        let mut layout = Layout::from_xml(
            r#"<Screen><Image name="RaceMedalImage" StartEnabled="false"><Values x="0" y="0" width="96" height="96" src="a.gtf"/></Image></Screen>"#,
        );
        add_variants(&mut layout, oag_2048::hud::ZONE_MEDAL_BADGE);
        for tier in 0..3 {
            for rung in 0..3 {
                let name = variant("RaceMedalImage", tier, rung);
                let got = &layout.sprite(&name).expect("a copy").src;
                assert_eq!(got, oag_2048::hud::ZONE_MEDAL_BADGE.textures[tier][rung]);
            }
        }
    }
}
