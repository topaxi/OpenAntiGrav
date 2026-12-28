//! The circuits Pure's releases store differently in what a simulation reads: USA 2.00 (which
//! the EU release equals) against USA 1.04. Recomputed from the discs by
//! `oag-net`'s `pressings_ground_truth`, which names a row that no longer holds.

/// Each circuit's two values, USA 2.00 and then USA 1.04.
pub(crate) const CIRCUITS: [(&str, u64); 8] = [
    (MODESTO, 0xd67f_8b07_3e41_ba1d),
    (MODESTO, 0xc069_009d_d9ea_e880),
    (BLUE_RIDGE, 0xc794_d722_2f36_cfa6),
    (BLUE_RIDGE, 0x02f1_756a_d410_8fcf),
    (SINUCIT, 0x9f6e_b7c8_bbfd_084d),
    (SINUCIT, 0x68c6_183f_138c_01ad),
    (SEBENCO, 0x4a94_9808_1596_2c4b),
    (SEBENCO, 0xf0b0_aaf7_7c4a_b2aa),
];

const MODESTO: &str = "Data\\Environments\\03_Modesto_Heights\\track.vex";
const BLUE_RIDGE: &str = "Data\\Environments\\07_Blue_Ridge\\track.vex";
const SINUCIT: &str = "Data\\Environments\\08_Sinucit\\track.vex";
const SEBENCO: &str = "Data\\Environments\\10_Sebenco_Climb\\track.vex";
