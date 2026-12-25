//! The weapon values the data folder carries reach a race through the desktop's patch code.

use n3ds_drive::tuning::Tuning;
use oag_tables::weapons::patch::Table;

#[test]
fn the_folder_s_values_become_the_race_s_patches() {
    let text = "oag.rebalance\telimination\tLeachBeam\tdamage\t0.2\n\
                oag.rebalance\telimination\tShield\ttime\t2.5\n";
    let tuning = Tuning::parse(text).expect("parses");
    assert_eq!(tuning.to_text(), text);
    let layering = tuning.layering();
    let patches = layering.weapon_patches(
        oag_pulse::TITLE,
        oag_assets::Platform::Psp,
        Table::Elimination,
    );
    assert_eq!(
        patches
            .iter()
            .map(|(id, p)| (*id, p.path(), p.value()))
            .collect::<Vec<_>>(),
        [
            ("oag.rebalance", "elimination.leachbeam.damage".into(), 0.2),
            ("oag.rebalance", "elimination.shield.time".into(), 2.5),
        ]
    );
    assert!(
        layering
            .weapon_patches(oag_pulse::TITLE, oag_assets::Platform::Psp, Table::Race)
            .is_empty()
    );
}

#[test]
fn a_line_that_names_no_attribute_is_refused() {
    for bad in [
        "oag.x\telimination\tShield\trange\t1",
        "oag.x\tracing\tShield\ttime\t1",
        "oag.x\telimination\tShield\ttime",
    ] {
        assert!(Tuning::parse(bad).is_err(), "{bad}");
    }
}
