//! Omega's 2048-mode held-icon table against the bytes of its own executables.
//!
//! **`#[ignore]`d and never run in CI.** It needs the decrypted PS4 packages in
//! `data/extracted/ps4/`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-omega --run-ignored all \
//!     -E 'test(/^omega_pickup_icon_table_ground_truth::/)'
//! ```

use oag_tables::weapons::Weapon;

/// The executable's own weapon ids 1..11, the order its table and caption strings are in.
const IDS: [Weapon; 11] = [
    Weapon::Rocket,
    Weapon::Missile,
    Weapon::Quake,
    Weapon::Turbo,
    Weapon::Shield,
    Weapon::Autopilot,
    Weapon::Plasma,
    Weapon::Mine,
    Weapon::Bomb,
    Weapon::Cannon,
    Weapon::LeachBeam,
];

/// File offset of the table's id-1 row (`docs/ghidra/functions/ps4-omega-eu/omega-pickup-table.md`,
/// "The 2048-mode icon rects").
const TABLES: [(&str, usize); 2] = [
    ("data/extracted/ps4/omega-eu/uroot/eboot.bin", 0x84_21a0),
    (
        "data/extracted/ps4/omega-eu-patch/uroot/eboot.bin",
        0x8a_8230,
    ),
];

/// Both executables hold, at half the atlas's scale, the rects the HUD draws. Fails if a row of
/// [`oag_omega::hud::PICKUP_ICON_UV_2048`] differs from twice the executable's.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn the_held_icon_rects_are_twice_the_executables_table() {
    for (path, offset) in TABLES {
        let Some(path) = oag_testdata::exact(path) else {
            return;
        };
        let eboot = std::fs::read(&path).expect("the executable reads");
        for (id, weapon) in IDS.into_iter().enumerate() {
            let row = &eboot[offset + 16 * id..][..16];
            let value = |i: usize| {
                u32::from_le_bytes(row[4 * i..4 * i + 4].try_into().expect("four bytes"))
            };
            let want: [u16; 4] =
                std::array::from_fn(|i| u16::try_from(value(i) * 2).expect("fits the atlas"));
            assert_eq!(
                oag_omega::hud::PICKUP_ICON_UV_2048[weapon.index()],
                Some(want),
                "{}: {weapon:?}",
                path.display()
            );
        }
    }
    let wired = IDS.map(Weapon::index);
    for (i, row) in oag_omega::hud::PICKUP_ICON_UV_2048.iter().enumerate() {
        assert_eq!(row.is_some(), wired.contains(&i), "row {i}");
    }
}
