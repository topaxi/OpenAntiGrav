//! The race song held for the green light: silent through the countdown, started by the first
//! step the race is no longer gated, and re-armed by the next race. Built on
//! [`psp_boot_fixture`], whose race track is already decoded, so no disc is read.

use super::*;
use crate::sfx::RaceFrame;

fn discs() -> MusicDiscs {
    MusicDiscs {
        library: &NoLibrary,
        listings: Listings::default(),
        later: Default::default(),
        pool: Default::default(),
        psp: Some("psp.chd".into()),
        ps2: Some("ps2.chd".into()),
        ps3: None,
        vita: None,
        ps4: None,
        booted: Some(Platform::Psp),
    }
}

/// One step of a race with no effects banks, gated or not.
fn step(audio: &mut Audio, gated: bool) {
    let banks = Default::default();
    let emitters = Default::default();
    let announcer = Default::default();
    let class_announcer = Default::default();
    audio.race_tick(RaceFrame {
        banks: &banks,
        emitters: &emitters,
        announcer: &announcer,
        class_announcer: &class_announcer,
        cues: Vec::new(),
        mod_sounds: Vec::new(),
        mod_loops: Vec::new(),
        announcements: Vec::new(),
        class_announcements: Vec::new(),
        listener: oag_audio::Listener::at_origin(),
        craft: [None; oag_gameplay::MAX_SHIPS],
        mod_craft: [None; oag_gameplay::MAX_SHIPS],
        slot_teams: [None; oag_gameplay::MAX_SHIPS],
        player_slot: 0,
        local_seats: Default::default(),
        throttle: 0.0,
        thrusts: Default::default(),
        leans: Default::default(),
        zones: [0; oag_gameplay::MAX_SHIPS],
        reversing: false,
        ground_heights: [4.0; oag_gameplay::MAX_SHIPS],
        landing_cue: true,
        speed_class: None,
        internal_view: false,
        projectiles: &const { oag_weapons::projectile::Projectiles::new() },
        running: true,
        shielded: Default::default(),
        exploding: false,
        energy: 100.0,
        air_brakes: Default::default(),
        autopilot_active: false,
        thrust_gated: gated,
        sight: oag_race::sight::State::Absent,
        quake_points: [None; 2],
        leach_beams: [None; oag_weapons::projectile::leach_beam::POOL_SIZE],
    });
}

#[test]
fn a_held_race_song_starts_on_the_first_step_the_race_is_not_gated() {
    let (mut audio, ..) = psp_boot_fixture();
    audio.hold_race_song(true);
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));

    assert!(audio.music.is_none(), "the menu voice still gives way");
    assert!(
        audio.race_voice.is_none(),
        "no race voice before the release"
    );
    for _ in 0..272 {
        step(&mut audio, true);
        audio.tick();
        assert!(audio.race_voice.is_none(), "silent through the countdown");
        assert!(audio.now_playing().is_none(), "and nothing to display");
    }

    step(&mut audio, false);
    assert!(audio.race_voice.is_some(), "the release starts the song");
    assert_eq!(audio.playhead_race(), Some(0.0), "from its start");
    let song = audio.now_playing().expect("the display has its song");
    assert_eq!(song.serial, 1);
}

#[test]
fn without_the_hold_the_song_starts_at_load_as_it_did() {
    let (mut audio, ..) = psp_boot_fixture();
    audio.hold_race_song(false);
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    assert!(audio.race_voice.is_some(), "an AtLoad title plays at once");
    assert!(audio.now_playing().is_some());
}

#[test]
fn a_song_that_lands_after_the_release_starts_when_it_lands() {
    let (mut audio, ..) = psp_boot_fixture();
    audio.hold_race_song(true);
    step(&mut audio, false);
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    assert!(
        audio.race_voice.is_some(),
        "released already, so a late track does not wait for a second release"
    );
}

#[test]
fn a_restart_arms_the_hold_again_and_starts_one_voice() {
    let (mut audio, ..) = psp_boot_fixture();
    audio.hold_race_song(true);
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    step(&mut audio, false);
    let first = audio.race_voice.expect("the first race's song");
    assert_eq!(audio.song_serial, 1);

    // The restart: the same hand-off the first race went through.
    audio.pause_race_music();
    audio.hold_race_song(true);
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    assert!(
        audio.race_voice.is_none(),
        "the second race is silent again"
    );
    assert!(
        audio.now_playing().is_none(),
        "and does not show the song the race before it started"
    );
    assert!(!audio.output.with_mixer(|mixer| mixer.is_playing(first)));

    step(&mut audio, true);
    assert!(audio.race_voice.is_none());
    step(&mut audio, false);
    let second = audio.race_voice.expect("the second race's song");
    assert_ne!(first, second);
    step(&mut audio, false);
    assert_eq!(
        audio.race_voice,
        Some(second),
        "later steps do not start the song again"
    );
    assert_eq!(audio.song_serial, 2, "one release, one new song");
    assert!(
        audio.now_playing().is_some(),
        "the display has it at the release"
    );
}

#[test]
fn leaving_the_race_during_the_countdown_keeps_the_song_for_the_release() {
    let (mut audio, ..) = psp_boot_fixture();
    audio.hold_race_song(true);
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    step(&mut audio, true);
    audio.pause_race_music();
    assert!(audio.race_voice.is_none());

    // Back from the menus, still before the light: the same hold applies.
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    assert!(audio.race_voice.is_none());
    step(&mut audio, false);
    assert!(audio.race_voice.is_some());
}

/// A `MUSIC SOURCE` switch made while the song waits for the light used to find no race voice
/// to move and no menu voice either, and was ignored until the next race.
#[test]
fn a_source_switch_made_while_the_song_waits_changes_what_the_release_starts() {
    let (mut audio, ..) = psp_boot_fixture();
    audio.hold_race_song(true);
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    assert!(audio.race_voice.is_none(), "parked");
    let index = audio
        .race_index
        .expect("the parked track's place in the playlist");

    // The PS2 recording of the same track, as if an earlier read had it.
    audio.race_cache = Some((Platform::Ps2, index, silence(180.0, 2, 48_000), None));
    audio.set_music_source(&discs(), MusicSource::Ps2, Path::new("unused"));
    assert!(
        audio.race_voice.is_none(),
        "still silent: the switch is not a start"
    );

    step(&mut audio, true);
    step(&mut audio, false);
    assert!(audio.race_voice.is_some(), "the release starts the song");
    assert_eq!(
        audio.race_from,
        Some(Platform::Ps2),
        "and it is the release the player moved to"
    );
    assert_eq!(
        audio.playhead_race(),
        Some(0.0),
        "from its start, as parked"
    );
}

/// The switch that has to be fetched: queued at once, and a fetch that fails leaves the parked
/// track to start unchanged.
#[test]
fn a_source_switch_that_must_be_fetched_is_queued_while_the_song_waits() {
    let (mut audio, ..) = psp_boot_fixture();
    audio.hold_race_song(true);
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    audio.set_music_source(&discs(), MusicSource::Ps2, Path::new("unused"));
    assert!(
        audio.source_switch.is_some(),
        "fetching the other release in the background"
    );
    super::source_switch::wait_for_source_switch(&mut audio);

    step(&mut audio, false);
    assert_eq!(
        audio.race_from,
        Some(Platform::Psp),
        "a release that will not read leaves the parked track as it was"
    );
}

/// A switch that lands after the light has been released moves the song that is sounding, from
/// where it has got to: the parked case does not take over the ordinary race switch.
#[test]
fn a_source_switch_landing_after_the_release_moves_the_sounding_song() {
    let (mut audio, ..) = psp_boot_fixture();
    audio.hold_race_song(true);
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    let index = audio.race_index.expect("the parked track's place");
    step(&mut audio, false);
    assert_eq!(audio.race_from, Some(Platform::Psp));

    audio.race_cache = Some((Platform::Ps2, index, silence(180.0, 2, 48_000), None));
    audio.set_music_source(&discs(), MusicSource::Ps2, Path::new("unused"));
    assert_eq!(audio.race_from, Some(Platform::Ps2));
}

#[test]
fn a_race_launch_on_a_decoded_track_spawns_no_fetch() {
    let (mut audio, ..) = psp_boot_fixture();
    let fetch = audio.race_music_fetch(&discs(), MusicSource::Auto, Path::new("unused"));
    assert!(fetch.is_none(), "the cached track needs no worker");

    audio.race_cache = None;
    let fetch = audio.race_music_fetch(&discs(), MusicSource::Auto, Path::new("unused"));
    assert!(fetch.is_some(), "an empty cache still fetches");
}

/// The frame a song changes in starts no thread: the fetch of the song after it and the free of
/// the one that ended go to the worker the race's start already ran
/// (`docs/architecture/music-threads.md`, "A song change starts no thread").
#[test]
fn a_song_change_in_a_race_starts_no_thread() {
    let (mut audio, _menu, race) = psp_boot_fixture();
    audio.start_race_music(&discs(), MusicSource::Auto, Path::new("unused"));
    let first = audio.race_voice.expect("the race's song");
    let started = oag_thread::threads_started();

    // The tick after a song starts fetches the next one ahead.
    audio.tick();
    assert!(
        audio.race_prefetch.is_some(),
        "the next song is fetched ahead"
    );
    assert_eq!(oag_thread::threads_started(), started, "the fetch ahead");

    // The song ends, and the boundary takes the next one in.
    audio.output.with_mixer(|mixer| mixer.stop(first));
    audio.tick();
    assert_eq!(oag_thread::threads_started(), started, "the boundary");

    // The next song starts: the cache lets go of the last one, the only owner left.
    drop(race);
    audio.race_job = None;
    let index = audio.race_index.expect("a song is playing");
    let next = silence(180.0, 2, 44_100);
    let loaded = Loaded {
        from: Some(Platform::Psp),
        sound: next,
        what: "the next song".into(),
        song: None,
    };
    audio.start_race_voice(index, loaded, None);
    assert_eq!(
        oag_thread::threads_started(),
        started,
        "the free of the last song"
    );
}
