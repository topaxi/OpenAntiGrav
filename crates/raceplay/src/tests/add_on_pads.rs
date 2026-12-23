use crate::Options;

fn mask(campaign: Option<&str>, event: Option<u8>) -> Option<u8> {
    Options {
        add_on_campaign: campaign.map(str::to_string),
        active_weapon_pads: event,
        ..Options::default()
    }
    .weapon_pad_mask(oag_2048::TITLE, &oag_trackfile::PadRules::default())
}

#[test]
fn a_downloadable_campaigns_race_arms_every_weapon_pad() {
    assert_eq!(mask(Some("HD"), None), None);
    assert_eq!(mask(Some("Fury"), None), None);
}

#[test]
fn a_race_outside_those_campaigns_keeps_the_mode_mask() {
    assert_eq!(mask(None, None), Some(3));
}

#[test]
fn an_events_own_mask_beats_the_campaign() {
    assert_eq!(mask(Some("HD"), Some(1)), Some(1));
}
