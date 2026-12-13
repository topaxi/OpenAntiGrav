//! The gift Cannon's ammo cluster: [`super::sprites`].

use super::*;

fn image(name: &str, x: f32, y: f32, w: f32, h: f32) -> String {
    format!(
        r#"<Image name="{name}"><Values x="{x}" y="{y}" width="{w}" height="{h}" U="0" V="0"
           TxtrWidth="{w}" TxtrHeight="{h}" Color="0xFFFFFFFF"
           Src="Data\XML\2048_hud\Texture\proto_HUD.gxt"/></Image>"#
    )
}

/// The frame, the icon it replaces and the cluster, at the authored rects of 2048's
/// `HUD_pickups.xml` and `HUD_damage_indicator.xml`.
fn layout() -> Layout {
    let mut xml = String::from("<Screen>");
    xml += &image("PickupBgFrame", 87.0, 400.0, 110.0, 95.0);
    xml += &image("PickupIcon", 437.5, 17.0, 85.0, 86.0);
    xml += &image("GiftCannon", 403.0, -7.0, 154.0, 134.0);
    for i in 0..15 {
        xml += &image(
            &format!("GiftCannonBullet{i}"),
            506.0 + i as f32,
            111.0,
            20.0,
            18.0,
        );
    }
    xml += "</Screen>";
    Layout::from_xml(&xml)
}

fn gifted(rounds: u8, held_for: Option<f32>) -> Readout {
    Readout {
        gift_cannon: Some(GiftBar {
            rounds,
            full: 30,
            held_for,
        }),
        ..Readout::blank()
    }
}

fn names(readout: &Readout) -> Vec<String> {
    sprites(&layout(), readout)
        .expect("a gifted craft")
        .into_iter()
        .map(|s| s.name)
        .collect()
}

fn segments(rounds: u8) -> usize {
    names(&gifted(rounds, Some(5.0)))
        .iter()
        .filter(|n| n.starts_with("GiftCannonBullet"))
        .count()
}

#[test]
fn a_segment_is_two_rounds_of_a_thirty_round_magazine() {
    assert_eq!(segments(30), 15);
    assert_eq!(segments(29), 14);
    assert_eq!(segments(10), 5);
    assert_eq!(segments(2), 1);
    assert_eq!(segments(1), 0);
    assert_eq!(segments(0), 0);
}

#[test]
fn segments_light_from_the_first_one_up() {
    let lit = names(&gifted(4, Some(5.0)));
    assert_eq!(
        lit,
        [
            "PickupBgFrame",
            "GiftCannon",
            "GiftCannonBullet0",
            "GiftCannonBullet1"
        ]
    );
}

#[test]
fn an_empty_slot_shows_a_dim_cannon_and_no_rounds() {
    let drawn = sprites(&layout(), &gifted(0, None)).expect("a gifted craft");
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[1].name, "GiftCannon");
    assert_eq!(drawn[1].color[3], 100.0 / 255.0);
}

#[test]
fn a_grant_into_an_empty_slot_blinks_the_cannon_for_a_second() {
    let alpha = |held: f32| {
        sprites(&layout(), &gifted(10, Some(held))).expect("a gifted craft")[1].color[3]
    };
    assert_eq!(alpha(0.05), 1.0, "the first eighth is lit");
    assert_eq!(alpha(0.2), 100.0 / 255.0, "the second is dim");
    assert_eq!(alpha(0.3), 1.0);
    assert_eq!(alpha(1.2), 1.0, "no blink past a second");
}

#[test]
fn the_cluster_moves_with_pickup_parent_to_the_slot() {
    let drawn = sprites(&layout(), &gifted(30, Some(5.0))).expect("a gifted craft");
    // The frame stays; `PickupIcon`'s centre (480, 60) goes to (87 + 55 + 2, 400 + 47.5).
    assert_eq!(drawn[0].rect, [87.0, 400.0, 110.0, 95.0]);
    let shift = [144.0 - 480.0, 447.5 - 60.0];
    assert_eq!(
        drawn[1].rect,
        [403.0 + shift[0], -7.0 + shift[1], 154.0, 134.0]
    );
    assert_eq!(drawn[2].rect[0], 506.0 + shift[0]);
    assert!(!drawn.iter().any(|s| s.name == "PickupIcon"));
}

#[test]
fn only_a_gifted_craft_on_a_layout_with_the_widget_draws_it() {
    assert!(sprites(&layout(), &Readout::blank()).is_none());
    let bare = Layout::from_xml("<Screen></Screen>");
    assert!(sprites(&bare, &gifted(10, Some(5.0))).is_none());
}
