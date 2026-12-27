//! Which tiles `2048extras` shows and where, as the Vita executable lays them out.

use super::wipeout2048::{XML, boot_on, three_events};
use super::*;

use oag_2048::frontend::states as w2048;

const EXTRAS_XML: &str = r#"<Screen name="2048extras">
  <TouchButton><Values idstring="FE_MANUAL" redirect="manual3D" x="86" y="190" width="140" height="140" Src="Data\FE\manual.gtf"></Values></TouchButton>
  <TouchButton><Values idstring="FE_MANUAL_DLC1" redirect="manualDLC1" x="86" y="190" width="140" height="140" Src="Data\FE\manual.gtf"></Values></TouchButton>
  <TouchButton><Values idstring="EXT_TUTORIALS" redirect="extrasTutorial" x="248" y="190" width="140" height="140" Src="Data\FE\tutorials.gtf"></Values></TouchButton>
  <TouchButton><Values idstring="ONL_CON_EULA" redirect="NetEulaScreen" x="410" y="190" width="140" height="140" Src="Data\FE\eula.gtf"></Values></TouchButton>
  <TouchButton><Values idstring="EXT_CREDITS" redirect="extrasCredits" x="572" y="190" width="140" height="140" Src="Data\FE\credits.gtf"></Values></TouchButton>
</Screen>"#;

/// `(idstring or label, x, y)` of every tile with a label, in the pad's order.
fn row(serial: Option<&str>, packs: bool) -> Vec<(String, f32, f32)> {
    let xml = XML.replacen(
        r#"<Screen name="#,
        &format!("{EXTRAS_XML}\n<Screen name="),
        1,
    );
    let mut frontend = boot_on(&xml, 0);
    frontend.set_release_serial(serial, oag_2048::frontend::FRONT_END.manual_hidden_serials);
    if packs {
        frontend.set_tiers(vec![Tier {
            tile: "FE_RC_HD".into(),
            events: three_events(),
            labels: Vec::new(),
            emblems: None,
        }]);
    }
    frontend.set_extra_tiles(vec![ExtraTile {
        label: "MODS".into(),
        launch: Launch::Page("mods".into()),
        replaces: None,
        icon: None,
        screen: Some(w2048::EXTRAS),
    }]);
    frontend
        .tiles(w2048::EXTRAS)
        .into_iter()
        .map(|tile| (tile.name, tile.rect[0], tile.rect[1]))
        .collect()
}

fn at(rows: &[(&str, f32, f32)]) -> Vec<(String, f32, f32)> {
    rows.iter()
        .map(|&(name, x, y)| (name.to_string(), x, y))
        .collect()
}

#[test]
fn without_a_pack_the_four_tiles_are_centred_and_mods_follows_them() {
    assert_eq!(
        row(Some("PCSF-00007"), false),
        at(&[
            ("FE_MANUAL", 156.0, 190.0),
            ("EXT_TUTORIALS", 318.0, 190.0),
            ("ONL_CON_EULA", 480.0, 190.0),
            ("EXT_CREDITS", 642.0, 190.0),
            ("MODS", 804.0, 190.0),
        ])
    );
}

#[test]
fn with_a_pack_the_two_manuals_stand_side_by_side_and_mods_takes_a_second_row() {
    assert_eq!(
        row(Some("PCSF-00007"), true),
        at(&[
            ("FE_MANUAL", 75.0, 190.0),
            ("FE_MANUAL_DLC1", 237.0, 190.0),
            ("EXT_TUTORIALS", 399.0, 190.0),
            ("ONL_CON_EULA", 561.0, 190.0),
            ("EXT_CREDITS", 723.0, 190.0),
            ("MODS", 410.0, 368.0),
        ])
    );
}

#[test]
fn the_us_release_has_no_base_manual() {
    let names = |packs| -> Vec<String> {
        row(Some("PCSA-00015"), packs)
            .into_iter()
            .map(|(name, ..)| name)
            .collect()
    };
    assert_eq!(
        names(false),
        ["EXT_TUTORIALS", "ONL_CON_EULA", "EXT_CREDITS", "MODS"]
    );
    assert_eq!(
        names(true),
        [
            "FE_MANUAL_DLC1",
            "EXT_TUTORIALS",
            "ONL_CON_EULA",
            "EXT_CREDITS",
            "MODS"
        ]
    );
    // Three tiles of the disc's own are left where the file puts them.
    assert_eq!(row(Some("PCSA-00015"), false)[0].1, 248.0);
}
