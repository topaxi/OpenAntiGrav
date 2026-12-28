//! The circuits Pure's releases store differently in what a simulation reads: USA 2.00 (which
//! the EU release equals) against USA 1.04. Recomputed from the discs by
//! `oag-net`'s `pressings_ground_truth`, which names a row that no longer holds.

/// Each circuit's two values, USA 2.00 and then USA 1.04.
pub(crate) const CIRCUITS: [(&str, u64); 8] = [
    (MODESTO, 0x67c0_2838_6936_0f77),
    (MODESTO, 0x59ff_d59a_1c16_dbea),
    (BLUE_RIDGE, 0x46d9_70c1_5386_067d),
    (BLUE_RIDGE, 0x2ec6_42ce_a0ab_d11e),
    (SINUCIT, 0x7cf4_5806_5bb4_a623),
    (SINUCIT, 0x7675_3403_86af_8f23),
    (SEBENCO, 0xbf11_2974_6909_c10d),
    (SEBENCO, 0x54c9_bd60_7b9e_bf0e),
];

const MODESTO: &str = "Data\\Environments\\03_Modesto_Heights\\track.vex";
const BLUE_RIDGE: &str = "Data\\Environments\\07_Blue_Ridge\\track.vex";
const SINUCIT: &str = "Data\\Environments\\08_Sinucit\\track.vex";
const SEBENCO: &str = "Data\\Environments\\10_Sebenco_Climb\\track.vex";
