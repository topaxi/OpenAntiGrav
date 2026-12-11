use oag_ui_screens::picker::{Details, Entry, Kind, Picker};

use super::{image, shell};

/// The Zone relabelling resolves: every id Pulse's `track_zone_labels` names is in the disc's
/// table, and lands on a stat-row title widget of `Track Creation`.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_track_pickers_zone_rows_are_named_off_the_discs_table() {
    let Some(path) = image() else {
        return;
    };
    let shell = shell(&path);
    let labels = oag_pulse::FRONT_END.track_zone_labels;
    assert_eq!(labels.len(), 2);
    let mut layout = shell.track_select.clone().expect("Track Creation reads");
    layout.override_labels(labels, &shell.strings);
    let picker = Picker::new(
        Kind::Track,
        vec![Entry {
            id: "16_Track".into(),
            label: "a".into(),
            details: Details::Track {
                info: ["-".into(), "--".into(), "--".into()],
                emblem: None,
                icon: None,
                reversed: false,
                model_pose: None,
            },
        }],
        None,
        None,
    );
    let face = shell.menu_font.as_ref().unwrap_or(&shell.font);
    let skin = oag_ui::menu::Skin::new(shell.menu_skin, shell.space, face.line_height);
    let layers = oag_ui_screens::picker::draw_list(
        &picker,
        &layout,
        &skin,
        &shell.frame,
        None,
        false,
        &|src| shell.sprites.get(src),
        &|text| oag_ui::font::measure(face, text),
    );
    let texts: Vec<&str> = layers
        .body
        .iter()
        .filter_map(|draw| match draw {
            oag_ui::frontend::Draw::Text { text, .. }
            | oag_ui::frontend::Draw::FacedText { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    for (widget, id) in labels {
        let word = shell.strings.get(id).expect(id);
        assert!(texts.contains(&word), "{widget}: {word:?} in {texts:?}");
    }
    let lap = shell.strings.get("IG_HUD_LAP_REC").expect("the lap label");
    assert!(!texts.contains(&lap), "{texts:?}");
}
