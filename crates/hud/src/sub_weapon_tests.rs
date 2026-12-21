//! The `SubWeapon` line: what a readout puts in it and which titles draw it.
//!
//! The widget is `Arcade_HUD.xml`'s own, copied off the USA PSP disc with
//! `just wad cat --expand`.

use super::draw::*;
use super::tests::{context, strings};
use super::*;

const SUB_WEAPON: &str = r#"
<Screen>
<Screen name="HUD">
<Text name="SubWeapon">
<Values scale="0.6" font="HUD" align="centre" x="240" y="45" CalcBlur="1" BorderColor="FEConst->HudBGColour"/>
</Text>
</Screen>
</Screen>
"#;

/// Every `HUD`-font string the frame draws, in order.
fn drawn(
    layout: &Layout,
    art: &'static oag_title::HudArt,
    sub_weapon: Option<SubWeapon>,
) -> Vec<String> {
    let strings = strings();
    let cx = Context {
        art,
        ..context(layout, &strings)
    };
    let readout = Readout {
        sub_weapon,
        ..Readout::blank()
    };
    draw_list(&cx, &readout)
        .hud_text
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The Cannon's count is printed `%d` and the Autopilot's time `%1.2f`, and both reach the
/// draw list through the layout's own widget. Dropping the `"SubWeapon"` arm of `text_for`,
/// or the readout field, empties all three.
#[test]
fn the_cannons_rounds_and_the_autopilots_seconds_reach_the_sub_weapon_widget() {
    let layout = Layout::from_xml(SUB_WEAPON);
    let art = oag_pulse::hud::ART;
    assert_eq!(drawn(&layout, art, Some(SubWeapon::Rounds(30))), ["30"]);
    assert_eq!(drawn(&layout, art, Some(SubWeapon::Rounds(1))), ["1"]);
    assert_eq!(
        drawn(&layout, art, Some(SubWeapon::Autopilot(5.0))),
        ["5.00"]
    );
    assert_eq!(
        drawn(&layout, art, Some(SubWeapon::Autopilot(0.424))),
        ["0.42"]
    );
}

/// With nothing to say the original writes an empty string, which draws nothing.
#[test]
fn an_empty_sub_weapon_line_draws_nothing() {
    let layout = Layout::from_xml(SUB_WEAPON);
    assert!(drawn(&layout, oag_pulse::hud::ART, None).is_empty());
}

/// 2048's `PickupParent` cluster and its slot frame, at the offsets of the disc's
/// `HUD_pickups.xml` and `HUD_damage_indicator.xml`, with the line authored top-centre.
const SUB_WEAPON_2048: &str = r#"
<Screen>
<Screen name="HUD">
<Text name="PickupParent" OffsetX="480" OffsetY="60">
<Image name="PickupIcon">
<Values x="0" y="0" Centred="true" width="85" height="86" src="Data\XML\2048_hud\Texture\hud_2048.gxt"/>
</Image>
<Image name="GiftCannon">
<Values x="0" y="0" Centred="true" width="154" height="134" src="Data\XML\2048_hud\Texture\proto_HUD.gxt"/>
</Image>
<Text name="SubWeapon">
<Values scale="0.6" font="2048HUD" align="centre" vertalign="middle" x="0" y="63"/>
</Text>
</Text>
<Text name="DamageBarParent" OffsetX="51" OffsetY="427">
<Image name="PickupBgFrame">
<Values x="36" y="-27" Centred="false" width="110" height="95" src="Data\XML\2048_hud\Texture\hud_2048.gxt"/>
</Image>
</Text>
</Screen>
</Screen>
"#;

/// Where the line is drawn and how big, for `readout`.
fn line_of(art: &'static oag_title::HudArt, readout: &Readout) -> (f32, f32, f32, String) {
    let layout = Layout::from_xml(SUB_WEAPON_2048);
    let strings = strings();
    let cx = Context {
        art,
        ..context(&layout, &strings)
    };
    let found: Vec<_> = draw_list(&cx, readout)
        .hud_text
        .into_iter()
        .filter_map(|draw| match draw {
            Draw::Text {
                x, y, scale, text, ..
            } => Some((x, y, scale, text)),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found[0].clone()
}

/// `SubWeapon` rides `PickupParent`: at its authored top-centre rect during the grant
/// announcement, part way during the fly, and under the slot's frame once settled or for a
/// gifted craft. Dropping the placement leaves it at the authored rect every time.
#[test]
fn the_2048_line_rides_the_pickup_parent() {
    let announcing = Readout {
        sub_weapon: Some(SubWeapon::Rounds(30)),
        pickup_announcing: true,
        ..Readout::blank()
    };
    let settled = Readout {
        pickup_announcing: false,
        ..announcing.clone()
    };
    let flying = Readout {
        pickup_fly: Some(100.0),
        ..settled.clone()
    };
    let gifted = Readout {
        sub_weapon: Some(SubWeapon::Rounds(10)),
        gift_cannon: Some(GiftBar {
            rounds: 10,
            full: 30,
            held_for: Some(2.0),
        }),
        // A gifted craft announces nothing, and the parent is at the slot regardless.
        pickup_announcing: true,
        ..Readout::blank()
    };
    for art in [oag_2048::hud::ART, oag_omega::hud::ART_2048] {
        let authored = line_of(art, &announcing);
        let slot = line_of(art, &settled);
        // The frame's centre is (142, 447.5); the parent sits 2 px right of it, from (480, 60).
        assert_eq!((slot.0 - authored.0, slot.1 - authored.1), (-336.0, 387.5));
        let mid = line_of(art, &flying);
        assert_eq!(mid.1 - authored.1, 100.0);
        assert!(mid.0 < authored.0 && mid.0 > slot.0, "{mid:?}");
        let gifted = line_of(art, &gifted);
        assert_eq!(
            (gifted.0, gifted.1, gifted.3.as_str()),
            (slot.0, slot.1, "10")
        );
        assert_eq!(gifted.2, 0.6);
    }
}
