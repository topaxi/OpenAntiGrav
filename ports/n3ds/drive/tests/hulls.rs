//! Which hull each mode flies on the port, as the title has it.

use n3ds_drive::field::{hull_entry, hull_file};
use oag_race::Mode;

#[test]
fn zone_flies_the_teams_zone_hull_and_has_its_own_file() {
    let title = oag_pulse::TITLE;
    assert_eq!(
        hull_entry(title, Mode::SingleRace, "Assegai", None),
        r"Data\Ships\Assegai\Ship.vex"
    );
    assert_eq!(
        hull_entry(title, Mode::Zone, "Assegai", None),
        r"Data\Ships\Assegai\Zone.vex"
    );
    assert_eq!(hull_file(Mode::SingleRace, "Assegai", None), "ship-assegai");
    assert_eq!(hull_file(Mode::Zone, "Assegai", None), "ship-assegai-zone");
}
