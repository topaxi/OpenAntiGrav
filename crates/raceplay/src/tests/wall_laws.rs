//! The wall laws a race settles from its circuit and its mode, end to end through `Race::start`.

use super::*;

/// The two wall laws a race decides reach the physics off Omega's data: a 2048 circuit shares a touch
/// among the hull points that made it, and a Zone or Detonator race takes the title's own friction. A title
/// without the nearest-triangle test shares nothing.
#[test]
fn a_race_settles_the_wall_laws_its_circuit_and_mode_decide() {
    use oag_physics::wall::HullContacts;
    let laws =
        |craft: &'static oag_title::craft_laws::CraftLaws, shares: bool, mode: oag_race::Mode| {
            let mut setup = setup(oag_physics::Handling::ZERO);
            setup.craft_laws = Some(craft);
            setup.shares_hull_contacts = shares;
            setup.mode = mode;
            let race = Race::start(
                setup,
                fixture_view(),
                crate::extensions::Prepared::default(),
            );
            let laws = race.core.sim.physics_laws();
            (laws.hull_contacts, laws.wall_friction)
        };
    let omega = &oag_omega::race::CRAFT_LAWS;
    let race = oag_race::Mode::SingleRace;
    let nearest = |shared| HullContacts::Nearest { shared };
    assert_eq!(laws(omega, false, race), (nearest(false), None));
    assert_eq!(laws(omega, true, race), (nearest(true), None));
    for mode in [oag_race::Mode::Zone, oag_race::Mode::Detonator] {
        assert_eq!(laws(omega, false, mode), (nearest(false), Some(0.025)));
    }
    let hd = laws(&oag_hd::race::CRAFT_LAWS, true, oag_race::Mode::Zone);
    assert_eq!(hd, (HullContacts::EveryTriangle, None));

    let shares = |circuit: &str| {
        oag_omega::TITLE
            .race
            .circuit_lineage(circuit)
            .is_some_and(|lineage| lineage.shares_hull_contacts)
    };
    assert!(shares(r"Data\environments2048\altima\track.vex"));
    assert!(!shares(r"Data\Environments\modesto_heights\track.vex"));
}
