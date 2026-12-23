//! 2048's unsuffixed weapon tables are HD's (`docs/gameplay/cross-play.md`,
//! "Weapon tables").

use oag_tables::weapons::{WeaponStats, from_blob};

fn table(archives: &mut oag_assets::Archives, name: &str) -> WeaponStats {
    from_blob(&archives.read_name(name).expect(name)).expect(name)
}

#[test]
#[ignore = "needs HD Fury and 2048 data"]
fn the_unsuffixed_tables_2048_ships_are_hds_plus_a_fifth_class() {
    let (Some(hd), Some(vita)) = (
        oag_testdata::image("hdfury-ps3-eu-dec.iso"),
        oag_testdata::exact("data/extracted/vita/PCSF00007"),
    ) else {
        return;
    };
    let mut hd = oag_assets::Archives::open(&hd.display().to_string(), oag_hd::TITLE).expect("HD");
    let mut vita =
        oag_assets::Archives::open(&vita.display().to_string(), oag_2048::TITLE).expect("2048");
    for name in [
        r"Data\XML\WeaponStats_Race.xml",
        r"Data\XML\WeaponStats_Elimination.xml",
    ] {
        let ours = table(&mut hd, name);
        let theirs = table(&mut vita, name);
        assert_eq!(theirs.pickups.len(), ours.pickups.len() + 1, "{name}");
        let extra = theirs.pickups.last().expect("a fifth class");
        assert_eq!(extra.class, "SuperPhantom", "{name}");
        for class in ["VENOM", "FLASH", "RAPIER", "PHANTOM"] {
            assert_eq!(
                theirs.for_class(class),
                ours.for_class(class),
                "{name}, {class}"
            );
        }
        let factor = |table: &WeaponStats| table.quake().and_then(|q| q.superphantom_factor);
        assert_eq!(factor(&ours), None, "{name}");
        println!("{name}: superphantomspeed {:?}", factor(&theirs));
    }
}
