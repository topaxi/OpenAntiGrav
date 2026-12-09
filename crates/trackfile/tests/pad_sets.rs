//! A weapon pad's set (2048's offensive, defensive and elimination pads) survives the file, and a
//! file without the attribute reads every pad as of no class.

use oag_trackfile::fixture::oval;
use oag_trackfile::{from_parts, to_parts};
use oag_vex::pads::{PadClass, PadSet};

#[test]
fn every_pad_set_round_trips() {
    let mut track = oval();
    let sets = [
        PadSet::default(),
        PadSet {
            class: PadClass::Offensive,
            elimination: false,
        },
        PadSet {
            class: PadClass::Defensive,
            elimination: false,
        },
        PadSet {
            class: PadClass::Offensive,
            elimination: true,
        },
        PadSet {
            class: PadClass::Defensive,
            elimination: true,
        },
    ];
    let template = track.weapon_pads[0];
    track.weapon_pads = sets
        .iter()
        .map(|&set| oag_vex::pads::PadVolume { set, ..template })
        .collect();
    let parts = to_parts(&track, "t.glb").expect("writable");
    let back = from_parts(&parts.manifest, &parts.glb)
        .expect("reads")
        .track;
    let read: Vec<PadSet> = back.weapon_pads.iter().map(|p| p.set).collect();
    assert_eq!(read, sets);
}

#[test]
fn a_track_of_unclassed_pads_writes_no_pad_set() {
    let parts = to_parts(&oval(), "t.glb").expect("writable");
    assert!(!parts.glb.windows(11).any(|w| w == b"OAG_PAD_SET"));
    let back = from_parts(&parts.manifest, &parts.glb)
        .expect("reads")
        .track;
    assert!(back.weapon_pads.iter().all(|p| p.set == PadSet::default()));
}
