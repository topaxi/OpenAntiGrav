//! What a patch changes, and that it changes nothing else.

use super::*;
use crate::weapons::parse;

/// A table authoring every patchable attribute, every number **invented**
/// (`docs/architecture/adr/0006-no-copyrighted-content.md`).
fn fixture() -> String {
    let blocks: String = Weapon::ALL
        .into_iter()
        .map(|weapon| {
            let attrs: String = attributes(weapon)
                .iter()
                .enumerate()
                .map(|(at, name)| format!(" {name}=\"{}\"", at + 2))
                .collect();
            // The Disruptor's block is a tree of its own; its absorb alone is patchable.
            format!(
                "<Weapon type=\"{}\"><Stats{attrs}/></Weapon>\n",
                weapon.as_type()
            )
        })
        .collect();
    format!(
        "<WeaponStats>\n<Weapon type=\"Global\"><Stats slowdown_limit=\"1\"/></Weapon>\n\
         {blocks}\
         <Pickupodds class=\"Venom\"><Weapon type=\"Turbo\"><Stats ai=\"1\" back=\"2\" \
         front=\"3\" human=\"4\"/></Weapon></Pickupodds>\n</WeaponStats>"
    )
}

fn patch(weapon: Weapon, attribute: &str, value: f32) -> Patch {
    Patch::new(Table::Elimination, weapon, attribute, value).expect("a patchable attribute")
}

#[test]
fn every_listed_attribute_is_one_the_decoder_reads() {
    let xml = fixture();
    let disc = parse(&xml).expect("the fixture parses");
    for weapon in Weapon::ALL {
        for name in attributes(weapon) {
            // A value no fixture attribute holds; `rate` is stored as its reciprocal.
            let patched = from_blob_patched(xml.as_bytes(), &[patch(weapon, name, 900.0)])
                .expect("the patched table parses");
            assert!(
                matches!(patched.outcomes[0], Outcome::Replaced(_)),
                "{weapon:?} {name}: {:?}",
                patched.outcomes
            );
            assert_ne!(patched.stats, disc, "{weapon:?} {name} reads nothing");
        }
    }
}

#[test]
fn the_values_set_are_the_only_ones_that_move() {
    let xml = fixture();
    let patched = from_blob_patched(
        xml.as_bytes(),
        &[
            patch(Weapon::LeachBeam, "damage", 0.25),
            patch(Weapon::LeachBeam, "active_time", 5.0),
            patch(Weapon::LeachBeam, "slowShipFactor", 0.6),
            patch(Weapon::Shield, "time", 2.5),
        ],
    )
    .expect("the patched table parses");
    let disc = parse(&xml).expect("the fixture parses");
    let mut expected = disc.clone();
    let mut beam = expected.leach_beam.expect("a LeachBeam");
    beam.damage = 0.25;
    beam.active_time = 5.0;
    beam.slow_ship_factor = 0.6;
    expected.leach_beam = Some(beam);
    let shield = expected.simple[1].as_mut().expect("a Shield");
    shield.time = 2.5;
    assert_eq!(patched.stats, expected);
    assert_ne!(patched.stats, disc);
}

#[test]
fn an_absorb_moves_in_both_places_it_is_held() {
    let xml = fixture();
    let patched = from_blob_patched(xml.as_bytes(), &[patch(Weapon::LeachBeam, "absorb", 41.0)])
        .expect("the patched table parses");
    assert_eq!(patched.stats.absorb(Weapon::LeachBeam), Some(41.0));
    assert_eq!(patched.stats.leach_beam().map(|b| b.absorb), Some(41.0));
}

#[test]
fn a_cannon_rate_is_rounds_per_second() {
    let xml = fixture();
    let patched = from_blob_patched(xml.as_bytes(), &[patch(Weapon::Cannon, "rate", 4.0)])
        .expect("the patched table parses");
    assert_eq!(patched.stats.cannon().map(|c| c.rate), Some(0.25));
}

#[test]
fn a_patch_never_adds_an_attribute_the_block_does_not_author() {
    // A single-`speed` dialect: adding `venomspeed` would switch it and fail the table.
    let xml = r#"<WeaponStats><Weapon type="Global"><Stats slowdown_limit="1"/></Weapon>
<Weapon type="Rocket"><Stats absorb="1" blastforce="2" blastradius="3" damage="4" slowdown_time="5" speed="6" spread="1"/></Weapon>
</WeaponStats>"#;
    let patched = from_blob_patched(
        xml.as_bytes(),
        &[
            patch(Weapon::Rocket, "venomspeed", 9.0),
            patch(Weapon::Shield, "time", 9.0),
        ],
    )
    .expect("the file still parses");
    assert_eq!(patched.outcomes, [Outcome::Absent, Outcome::Absent]);
    assert_eq!(patched.stats, parse(xml).expect("parses"));
}

#[test]
fn the_first_of_two_patches_of_an_attribute_wins() {
    let xml = fixture();
    let patched = from_blob_patched(
        xml.as_bytes(),
        &[
            patch(Weapon::Shield, "time", 2.5),
            patch(Weapon::Shield, "time", 9.0),
        ],
    )
    .expect("the patched table parses");
    assert_eq!(patched.outcomes[1], Outcome::Shadowed);
    assert_eq!(
        patched.stats.simple(Weapon::Shield).map(|s| s.time),
        Some(2.5)
    );
}

#[test]
fn an_unknown_attribute_or_a_bad_value_is_refused_by_name() {
    let say = |weapon, attribute: &str, value| {
        Patch::new(Table::Race, weapon, attribute, value).unwrap_err()
    };
    let unknown = say(Weapon::LeachBeam, "damge", 1.0);
    assert!(unknown.contains("\"damge\""), "{unknown}");
    assert!(unknown.contains("active_time"), "{unknown}");
    assert!(say(Weapon::Shield, "damage", 1.0).contains("Shield"));
    assert!(say(Weapon::Shield, "time", f32::NAN).contains("finite"));
    assert!(say(Weapon::Cannon, "rate", 0.0).contains("above zero"));
    assert_eq!(Table::from_key("detonator"), None);
    assert_eq!(Table::from_key("elimination"), Some(Table::Elimination));
}
