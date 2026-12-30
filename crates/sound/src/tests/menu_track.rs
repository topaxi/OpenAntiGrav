//! The menus' loop following the front end's style ([`Audio::set_menu_track`]).

use super::*;
use crate::menu_music::MenuLanded;

fn landed(what: &str) -> MenuLanded {
    MenuLanded::of(Loaded {
        from: None,
        sound: silence(44.0, 2, 44_100),
        what: what.to_string(),
        song: None,
    })
}

#[test]
fn a_styles_track_takes_over_from_the_loop_that_plays() {
    let (mut audio, base, _race_sound) = psp_boot_fixture();
    let before = audio.music.expect("the menus' loop plays");
    audio.apply_menu_landed(landed("fury"));
    let after = audio.music.expect("the style's loop plays");
    assert_ne!(after, before);
    assert!(!Arc::ptr_eq(audio.menu_sound.as_ref().unwrap(), &base));

    // The same track again, a style no disc has a track for, plays on.
    audio.apply_menu_landed(landed("fury"));
    assert_eq!(audio.music, Some(after));
}

#[test]
fn a_style_picked_before_the_music_starts_reads_nothing() {
    let (mut audio, _base, _race_sound) = psp_boot_fixture();
    audio.music_attempted = false;
    let discs = MusicDiscs::default();
    audio.set_menu_track(Some("fury"), &discs, MusicSource::Auto, Path::new("unused"));
    assert!(!audio.music_attempted && audio.menu_job.is_none());
    // Once it has, a change of style starts a read and the same style does not.
    audio.music_attempted = true;
    audio.set_menu_track(Some("fury"), &discs, MusicSource::Auto, Path::new("unused"));
    assert!(audio.menu_job.is_none());
}
