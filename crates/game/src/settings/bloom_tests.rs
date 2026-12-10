//! `graphics.bloom` in the per-title render profile: default, round trip and the old flat key.

use super::tests::{load_text, read};
use super::*;
use oag_display::display::{BloomLevel, GlowOffset};

/// A profile written without BLOOM gets the title's own, and every value survives a round trip
/// through the file.
#[test]
fn a_profile_without_bloom_is_original_and_every_value_round_trips() {
    let key = profile_key(oag_hd::TITLE, oag_disc::Platform::Ps3);
    let old = read("[render_profiles.\"Wipeout HD\"]\nrender_scale = 100\n");
    assert_eq!(old.render_profiles[&key].bloom, BloomLevel::Original);
    for level in BloomLevel::ALL {
        let text = format!(
            "[render_profiles.\"Wipeout HD\"]\nbloom = \"{}\"\n",
            level.name()
        );
        assert_eq!(read(&text).render_profiles[&key].bloom, level);
    }
}

/// A file from before the per-title row, with the retired flat `[graphics] bloom = false`, still
/// loads, keeps its other keys and draws the original's bloom.
#[test]
fn the_retired_flat_boolean_does_not_turn_the_bloom_off() {
    let key = profile_key(oag_hd::TITLE, oag_disc::Platform::Ps3);
    let text = "[graphics]\nbloom = false\n\n[render_profiles.\"Wipeout HD\"]\nrender_scale = 50\n";
    let (loaded, _) = load_text(text);
    let profile = &loaded.render_profiles[&key];
    assert_eq!(profile.bloom, BloomLevel::Original);
    assert_eq!(u32::from(profile.render_scale), 50);
}

/// A profile written without GLOW OFFSET draws the original's, and both values survive the file.
#[test]
fn a_profile_without_a_glow_offset_is_original_and_both_values_round_trip() {
    let key = profile_key(oag_pulse::TITLE, oag_disc::Platform::Ps2);
    let table = format!("[render_profiles.\"{key}\"]\n");
    let old = read(&format!("{table}render_scale = 100\n"));
    assert_eq!(old.render_profiles[&key].glow_offset, GlowOffset::Original);
    for offset in GlowOffset::ALL {
        let loaded = read(&format!("{table}glow_offset = \"{offset}\"\n"));
        assert_eq!(loaded.render_profiles[&key].glow_offset, offset);
    }
}
