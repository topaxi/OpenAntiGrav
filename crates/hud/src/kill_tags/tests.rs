//! The rows' text, pinned against the live frame.

use super::{KillTag, scale, target_header, text};
use crate::Readout;

fn strings() -> oag_ui::language::StringTable {
    oag_ui::language::StringTable::from_xml(
        r#"<Screen name="Top"><Entry ID="Feisar" String="Feisar"/><Entry ID="AG_Systems" String="AG Systems"/></Screen>"#,
    )
}

/// The player's row has two spaces before the count and full size; an
/// opponent's has one and `0.8` of it; a row past the field has neither.
#[test]
fn the_rows_read_name_then_kills_and_shrink_the_opponents() {
    let readout = Readout {
        kill_tags: vec![
            KillTag {
                team: "AG_Systems".into(),
                count: 1,
                player: false,
            },
            KillTag {
                team: "Feisar".into(),
                count: 0,
                player: true,
            },
        ],
        ..Readout::blank()
    };
    let strings = strings();
    assert_eq!(
        super::text(&readout, "PosTag0", &strings).as_deref(),
        Some("AG Systems 1")
    );
    assert_eq!(
        super::text(&readout, "PosTag1", &strings).as_deref(),
        Some("Feisar  0")
    );
    assert_eq!(super::text(&readout, "PosTag2", &strings), None);
    assert_eq!(super::text(&readout, "Position", &strings), None);
    assert_eq!(super::scale(&readout, "PosTag0"), Some(0.8));
    assert_eq!(super::scale(&readout, "PosTag1"), Some(1.0));
    assert_eq!(super::scale(&readout, "PosTag5"), None);
}

const COLUMN: &str = r#"
<Screen>
<Screen name="HUD">
<Variable global="HudBGColour"><Values String="0x40000000"></Values></Variable>
<Item OffsetX="460" OffsetY="5">
<Text name="KillsText">
<Values idstring="IG_HUD_KILLS" font="HUDSmall" align="right" x="0" y="0" CalcBlur="1"/>
</Text>
<Text name="PosTag0">
<Values x="0" y="20" scale="1.0" font="Default" align="right" vertalign="centre" CalcBlur="1"/>
</Text>
<Text name="PosTag1">
<Values x="0" y="40" scale="1.0" font="Default" align="right" vertalign="centre" CalcBlur="1"/>
</Text>
</Item>
</Screen>
</Screen>"#;

fn column_readout() -> Readout {
    Readout {
        kill_target: 5,
        kill_tags: vec![
            KillTag {
                team: "AG_Systems".into(),
                count: 1,
                player: false,
            },
            KillTag {
                team: "Feisar".into(),
                count: 0,
                player: true,
            },
        ],
        ..Readout::blank()
    }
}

/// Through the whole draw list: the rows land in the `Default` bucket, the
/// player's at full size and the opponent's at `0.8` of it, under a `KILLS (5)`
/// header - and a title that has not had the column measured draws none of it.
#[test]
fn the_column_draws_in_the_default_bucket_and_only_where_the_title_has_it() {
    use crate::Draw;
    let layout = crate::Layout::from_xml(COLUMN);
    let strings = strings();
    let frame = crate::draw_list(&crate::tests::context(&layout, &strings), &column_readout());
    let scales: Vec<(String, f32)> = frame
        .default_text
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, scale, .. } => Some((text.clone(), *scale)),
            _ => None,
        })
        .collect();
    assert_eq!(
        scales,
        [
            ("AG Systems 1".to_string(), 0.8),
            ("Feisar  0".to_string(), 1.0)
        ]
    );
    let header: Vec<&Draw> = frame.small_text.iter().collect();
    assert!(
        matches!(header.as_slice(), [Draw::Text { text, .. }] if text == "IG_HUD_KILLS (5)"),
        "{header:?}"
    );

    let other = oag_title::HudArt {
        kill_column: false,
        message_slots: false,
        ..*oag_pulse::hud::ART
    };
    let mut cx = crate::tests::context(&layout, &strings);
    cx.art = &other;
    let frame = crate::draw_list(&cx, &column_readout());
    assert!(frame.default_text.is_empty(), "{:?}", frame.default_text);
    let header: Vec<&Draw> = frame.small_text.iter().collect();
    assert!(
        matches!(header.as_slice(), [Draw::Text { text, .. }] if text == "IG_HUD_KILLS"),
        "{header:?}"
    );
}

#[test]
fn a_score_row_prints_its_score_in_brackets_and_grows_the_player() {
    let strings = oag_ui::language::StringTable::default();
    let readout = Readout {
        kill_tags: vec![
            KillTag {
                team: "EG-X".to_string(),
                count: 41,
                player: false,
            },
            KillTag {
                team: "PLAYER".to_string(),
                count: 15,
                player: true,
            },
        ],
        kill_target: 200,
        score_rows: true,
        ..Readout::default()
    };
    assert_eq!(text(&readout, "PosTag0", &strings).unwrap(), "EG-X  ( 41 )");
    assert_eq!(
        text(&readout, "PosTag1", &strings).unwrap(),
        "PLAYER  ( 15 )"
    );
    assert_eq!(scale(&readout, "PosTag0"), Some(1.0));
    assert_eq!(scale(&readout, "PosTag1"), Some(1.2));
    assert_eq!(
        target_header(&readout, &strings).unwrap(),
        "IG_HUD_TARGET ( 200 )"
    );
}

#[test]
fn a_kill_race_has_no_target_header() {
    let strings = oag_ui::language::StringTable::default();
    let readout = Readout {
        kill_target: 5,
        ..Readout::default()
    };
    assert_eq!(target_header(&readout, &strings), None);
}

#[test]
fn a_rank_digit_draws_only_for_a_score_row_that_has_a_craft() {
    let tag = KillTag {
        team: "EG-X".to_string(),
        count: 0,
        player: false,
    };
    let mut readout = Readout {
        kill_tags: vec![tag],
        score_rows: true,
        ..Readout::default()
    };
    assert!(super::rank_shown(&readout, "PlaceString0"));
    assert!(!super::rank_shown(&readout, "PlaceString1"));
    readout.score_rows = false;
    assert!(!super::rank_shown(&readout, "PlaceString0"));
}

/// A score Eliminator on a layout with `KillsText` (Pulse under FURY's rules) heads its rows with
/// the target, not a kill count, in this project's TARGET word when the disc has no caption.
#[test]
fn a_score_race_heads_the_kills_widget_with_its_target() {
    let mut strings = oag_ui::language::StringTable::default();
    strings.merge(
        [("IG_HUD_KILLS", "KILLS"), ("OAG_RACE_TARGET", "TARGET")]
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .into(),
    );
    let label = super::super::Label {
        idstring: Some("IG_HUD_KILLS".to_string()),
        ..super::super::Layout::from_xml(
            r#"<Screen><Text name="KillsText"><Values idstring="IG_HUD_KILLS" font="HUDSmall" x="0" y="0"/></Text></Screen>"#,
        )
        .labels[0]
            .clone()
    };
    let scored = Readout {
        kill_target: 200,
        score_rows: true,
        ..Readout::default()
    };
    assert_eq!(
        super::header(&scored, &label, &strings).unwrap(),
        "TARGET ( 200 )"
    );
    let kills = Readout {
        kill_target: 5,
        ..Readout::default()
    };
    assert_eq!(
        super::header(&kills, &label, &strings).unwrap(),
        "KILLS (5)"
    );
}
