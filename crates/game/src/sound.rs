//! The composition root's half of the sound crate.
//!
//! [`oag_sound`] decodes soundtracks and effects and plays them over the
//! mixer, and by design knows nothing of the game: it cannot open a source as
//! whichever title it is, cannot see a [`Race`], and cannot search the player's
//! image directories. This module is what supplies those, and nothing else:
//!
//! - [`GameLibrary`] opens a source through [`oag_source::title::open_source`] and
//!   lists the disc images [`oag_source::source::search_path`] names, which is what
//!   [`oag_sound::library::Library`] asks of its host;
//! - [`hold_race_song`] arms the race song for the title's start rule;
//! - [`race_tick`] turns a race's state into the plain-data
//!   [`oag_sound::sfx::RaceFrame`] the effects read, so the sound crate never
//!   depends on `Race`;
//! - [`listener_of`] and the craft positions the frame carries.

use std::path::PathBuf;

use oag_sound::Audio;
use oag_sound::library::{Library, Opened};
use oag_sound::sfx::RaceFrame;

use oag_raceplay::Race;
use oag_raceplay::sound::{Ears, Queued, SoundRefs};

/// Opens sources as whichever title they are, and searches the player's image
/// directories for a second release.
#[derive(Debug, Clone, Copy, Default)]
pub struct GameLibrary;

impl Library for GameLibrary {
    fn open(&self, source: &str) -> Option<Opened> {
        let opened = oag_source::title::open_source(source, Vec::new(), Vec::new()).ok()?;
        Some(Opened {
            title: opened.title,
            archives: opened.archives,
        })
    }

    fn containers(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for directory in oag_source::source::search_path() {
            let Ok(entries) = std::fs::read_dir(&directory) else {
                continue;
            };
            let mut candidates: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_file() && oag_source::source::is_container(path))
                .collect();
            // Alphabetical, so two runs of the same directory pick the same
            // image - the same reason `oag_source::source::first_image` sorts.
            candidates.sort();
            found.extend(candidates);
        }
        found
    }

    fn sources(&self) -> Vec<PathBuf> {
        oag_source::source::candidates()
    }

    fn lender(&self, title: &'static oag_title::Title, name: &str) -> Option<Opened> {
        // A Wipeout HD without the Fury content plays its own loop, as it always has.
        if oag_source::title::lends_fury_front_end(title) {
            return None;
        }
        front_end_lender(&self.sources(), name)
    }
}

/// The first of `sources` that is a disc lending its front end and has the track `name`.
pub fn front_end_lender(sources: &[PathBuf], name: &str) -> Option<Opened> {
    sources.iter().find_map(|path| {
        let source = path.to_string_lossy();
        oag_source::title::identify(&source)
            .is_some_and(oag_source::title::lends_fury_front_end)
            .then(|| GameLibrary.open(&source))
            .flatten()
            .filter(|opened| opened.archives.locate(name).is_some())
    })
}

/// The front-end cue a menu's navigation sound is played as.
///
/// The one place the menus' vocabulary meets the sound crate's, so a pad press,
/// a click and a selection screen all end in the same cues. `pad` is the
/// direction the pad edge of this tick pointed, for a screen that reported a
/// move without saying which way; a title with one cue for every direction
/// (Pulse) never reads it.
#[must_use]
pub fn menu_cue(
    nav: oag_ui::menu::nav::Nav,
    pad: Option<oag_ui::menu::nav::Dir>,
) -> oag_gameplay::cue::Cue {
    use oag_gameplay::cue::Cue;
    use oag_ui::menu::nav::{Dir, Nav};
    match nav {
        Nav::Moved(dir) => match dir.or(pad).unwrap_or(Dir::Down) {
            Dir::Up => Cue::MenuUp,
            Dir::Down => Cue::MenuDown,
            Dir::Left => Cue::MenuLeft,
            Dir::Right => Cue::MenuRight,
        },
        Nav::Stepped(dir) => match dir.or(pad) {
            Some(Dir::Left) => Cue::MenuStepLeft,
            _ => Cue::MenuStepRight,
        },
        Nav::Accept => Cue::MenuAccept,
        Nav::Decline => Cue::MenuDecline,
        Nav::Touch(role) => Cue::Touch(role),
    }
}

/// Reads the front end's navigation sounds, voices and results lines out of
/// `title`'s own banks. **The one place the load's arguments are decided**: a
/// boot and the ground-truth tests that hold its result to the disc all come
/// through here, so the zone tick and the Fury style cannot drift between them.
/// `fury` is the style the served front end is in, which picks HD's
/// `accept_fury`/`reject_fury`.
pub fn load_menu_sfx(
    archives: &mut oag_assets::source::Archives,
    title: &oag_title::Title,
    fury: bool,
) -> oag_sound::sfx::MenuSfx {
    oag_sound::sfx::MenuSfx::load(
        archives,
        title.race.sounds,
        title
            .race
            .zone_announcer
            .map_or(oag_title::SequenceTick::Unknown, |z| z.tick),
        fury,
    )
}

/// Gives `audio` the track of the style the menus are in: read with the front end's music at
/// the start, and taking over from it when the style changes. `frame` is the menus' own, whose
/// ground says which style that is with none saved.
pub(crate) fn follow_menu_track(
    audio: &mut Audio,
    title: &'static oag_title::Title,
    settings: &crate::settings::Settings,
    frame: &oag_ui::menu::Frame,
    discs: &oag_sound::MusicDiscs,
) {
    let dark = frame.blocks.as_ref().is_some_and(|blocks| blocks.fury);
    let style = crate::front_end_style::style_of(settings);
    audio.set_menu_track(
        crate::front_end_style::menu_track(title, style, dark),
        discs,
        settings.music_source(Some(title)),
        &oag_source::cache::default_audio_cache_dir(),
    );
}

/// Starts the cue `nav` calls for on the front-end sound path, and says which
/// cue it was and whether it began. What the session's `play_navs` does for
/// each nav a screen logged, so a test drives exactly that.
pub fn play_nav(
    sfx: &mut oag_sound::sfx::MenuSfx,
    audio: &Audio,
    nav: oag_ui::menu::nav::Nav,
    pad: Option<oag_ui::menu::nav::Dir>,
) -> (oag_gameplay::cue::Cue, bool) {
    let cue = menu_cue(nav, pad);
    (cue, sfx.play(audio, cue))
}

/// Arms the race song for the title about to race: when its original starts the song at the
/// release (`oag_title::Music::race_song_start`), the race hand-off holds it until
/// [`race_tick`] sees the race leave its countdown. Called before every fresh race starts its
/// music, whichever way it was reached; a resume mid-race does not call it. Also sets the title's
/// volume laws and master trim for that race ([`Audio::set_title_mix`]).
pub fn hold_race_song(audio: &mut Audio, title: &oag_title::Title) {
    audio.hold_race_song(title.music.is_some_and(oag_title::Music::song_waits_for_go));
    audio.set_title_mix(title);
}

/// Starts decoding `race`'s flyby voice-over, where it has one, off this thread: the clip is ready
/// by the time the flyby's counter reaches zero. See [`Audio::prepare_pre_race_voice`].
pub fn prepare_intro_voice(audio: &mut Audio, discs: &oag_sound::MusicDiscs, race: &Race) {
    if let Some(entry) = race.intro_voice_entry() {
        audio.prepare_pre_race_voice(discs, entry, &oag_source::cache::default_audio_cache_dir());
    }
}

/// Forwards the audio calls `race`'s flyby raised this tick to the audio, in order.
/// Called after every [`Race::tick_intro`].
pub fn intro_cues(audio: &mut Audio, race: &mut Race) {
    use oag_raceplay::intro_camera::IntroCue;
    for cue in race.take_intro_cues() {
        match cue {
            IntroCue::Start(_) => audio.start_pre_race_voice(),
            IntroCue::Stop => audio.stop_pre_race_voice(),
            IntroCue::SilenceEffects => audio.silence_sfx(),
            IntroCue::FadeInEffects { per_tick } => audio.fade_in_sfx(per_tick),
        }
    }
}

/// Plays one tick of `race`'s sound effects. See [`Audio::race_tick`].
///
/// Called from inside the fixed-timestep loop, immediately after `Race::tick`,
/// and also on a finished race.
pub fn race_tick(audio: &mut Audio, race: &mut Race) {
    race_tick_keeping(audio, race, |_| true);
}

/// [`race_tick`], handing the mixer only the cues `keep` accepts. A
/// verification aid: a ground-truth test renders a race twice, once with a cue
/// held back, and compares the two files to show what that cue added.
pub fn race_tick_keeping(
    audio: &mut Audio,
    race: &mut Race,
    keep: impl Fn(&oag_gameplay::cue::CueEvent) -> bool,
) {
    tick_effects(audio, race, keep, false);
}

/// A seek in a recorded race: every effect voice is stopped and the continuous ones are
/// rebuilt from the race as it stands at `tick` (`Audio::rebuild_race_sfx`). The cues of the
/// ticks the seek ran are dropped, so nothing that sounded before the target sounds late.
pub fn rebuild(audio: &mut Audio, race: &mut Race, tick: u64) {
    drop(race.core.sim.drain_cues());
    drop(race.core.sim.drain_mod_sounds());
    drop(race.core.sim.drain_announcements());
    drop(race.core.sim.drain_class_announcements());
    audio.rebuild_race_sfx(frame_of(race, Queued::default()), tick);
}

/// The sound of one step of a replay being watched. At 1X the race sounds as a race does; at any
/// other speed the cues of the ticks that ran are dropped and the effects stopped, and back at
/// 1X they are rebuilt from the state at `at` (`muted` remembers it), not started cold.
pub fn viewer_step(audio: &mut Audio, race: &mut Race, normal: bool, muted: &mut bool, at: u64) {
    if !normal {
        drop(race.core.sim.drain_cues());
        drop(race.core.sim.drain_mod_sounds());
        drop(race.core.sim.drain_announcements());
        drop(race.core.sim.drain_class_announcements());
        audio.stop_race_sfx();
        *muted = true;
    } else if std::mem::take(muted) {
        rebuild(audio, race, at);
    } else {
        race_tick(audio, race);
    }
}

/// One tick of the sound effects under a title's pre-race flyby, where its rule fades them in
/// (`Race::intro_plays_race_sounds`): the circuit's ambience emitters from the flyby camera's
/// ears, through the effects fade, and the craft's engines by range (inaudible until the camera
/// nears the grid, as the original's are). No cue is taken: the original starts no front-end or
/// UI cue in the window, and the song marquee is left alone. A title whose flyby does not fade its
/// effects in stays silent, as before (`docs/gameplay/race-intro.md`, "What ours does").
pub fn flyby_tick(audio: &mut Audio, race: &mut Race) {
    if race.intro_plays_race_sounds() {
        tick_effects(audio, race, |_| false, true);
    }
}

fn tick_effects(
    audio: &mut Audio,
    race: &mut Race,
    keep: impl Fn(&oag_gameplay::cue::CueEvent) -> bool,
    flyby: bool,
) {
    let mut queued = if flyby {
        Queued::default()
    } else {
        Queued {
            cues: race.core.sim.drain_cues(),
            mod_sounds: race.core.sim.drain_mod_sounds(),
            announcements: race.core.sim.drain_announcements(),
            class_announcements: race.core.sim.drain_class_announcements(),
        }
    };
    queued.cues.retain(|event| keep(event));
    let frame = frame_of(race, queued);
    audio.race_tick(frame);
    if flyby {
        return;
    }
    // The song-name marquee shows each race song once, off the same audio state a `--no-audio`
    // run reaches: the selection does not wait on a device.
    race.note_song(audio.now_playing().as_ref());
}

/// One tick of `race` as the sound effects see it, with what the caller drained from it: the
/// desktop's camera, reticle and Quake point over [`oag_raceplay::sound::frame_of`].
#[must_use]
pub fn frame_of<'a>(race: &'a Race, queued: Queued) -> RaceFrame<'a> {
    oag_raceplay::sound::frame_of(
        &race.core,
        SoundRefs {
            banks: race.sounds(),
            emitters: race.track_emitters(),
            announcer: race.announcer(),
            class_announcer: race.class_announcer(),
        },
        Ears {
            listener: listener_of(race),
            internal_view: race.camera_view() == oag_display::display::CameraView::Internal,
            sight: race.sight_state(),
            quake_points: race.quake_points(),
        },
        queued,
    )
}

/// The listener, off the camera the frame is actually drawn from.
///
/// `SoundManager_Update` (`0x0893a2b0`) copies the active camera's rotation
/// rows and the negation of its `+0x70` into the sound manager once a frame.
/// The negation is there because the camera stores a *negated* eye beside a
/// world-to-camera rotation whose world axes are its columns - a split
/// `docs/.../camera.md` measured from the rendering side and this reads back
/// from the audio side. Inverting `RaceView::view` recovers both halves at once:
/// the camera's world matrix, whose translation is the eye and whose first
/// column is the right axis the pan projects onto.
///
/// `pub` because a circuit's own emitters are placed against the same ears the
/// craft cues are, and the two must not be allowed to disagree about where the
/// listener is - see [`TrackEmitters`].
pub fn listener_of(race: &oag_raceplay::Race) -> oag_audio::Listener {
    oag_raceplay::sound::listener_of_view(race.view_state().view(&race.core))
}

#[cfg(test)]
mod tests {
    use oag_gameplay::cue::Cue;
    use oag_ui::menu::nav::{Dir, Nav};

    use super::menu_cue;

    #[test]
    fn a_move_takes_its_own_direction_before_the_pads() {
        assert_eq!(
            menu_cue(Nav::Moved(Some(Dir::Up)), Some(Dir::Left)),
            Cue::MenuUp
        );
        assert_eq!(menu_cue(Nav::Moved(Some(Dir::Right)), None), Cue::MenuRight);
    }

    #[test]
    fn a_screen_that_does_not_say_which_way_takes_the_pad_edge() {
        assert_eq!(menu_cue(Nav::Moved(None), Some(Dir::Left)), Cue::MenuLeft);
        assert_eq!(menu_cue(Nav::Moved(None), Some(Dir::Up)), Cue::MenuUp);
        assert_eq!(
            menu_cue(Nav::Moved(None), None),
            Cue::MenuDown,
            "a pointer move onto a lower row"
        );
        assert_eq!(
            menu_cue(Nav::Stepped(None), Some(Dir::Left)),
            Cue::MenuStepLeft
        );
        assert_eq!(menu_cue(Nav::Stepped(None), None), Cue::MenuStepRight);
        assert_eq!(menu_cue(Nav::Accept, Some(Dir::Up)), Cue::MenuAccept);
        assert_eq!(menu_cue(Nav::Decline, None), Cue::MenuDecline);
    }

    /// Arming a race puts each title's speech source on the bus: Pulse's Speech group is the SFX
    /// slider squared, HD's stays on the Speech slider. Fails if `hold_race_song` drops the field.
    #[test]
    fn arming_a_race_sets_the_titles_speech_source() {
        use oag_audio::Bus;
        use oag_sound::Volume;
        use oag_sound::settings::Settings;
        let settings = Settings {
            sfx_volume: Volume::OFFERED[2],
            ..Default::default()
        };
        let bus = |title: &oag_title::Title| {
            let mut audio =
                oag_sound::Audio::open(&settings, None, None, oag_audio::MIN_BUFFER, false);
            super::hold_race_song(&mut audio, title);
            audio.output().with_mixer(|m| m.bus_gain(Bus::Speech))
        };
        assert_eq!(bus(oag_pulse::TITLE), 0.25);
        assert_eq!(bus(oag_hd::TITLE), 1.0);
    }

    const REAR_FILE: &str = r#"<AudioConfig><RearOcclusion><Stereo max_frequency="14000.0"/></RearOcclusion>
<ParameterMaps><ParameterMapFrontEnd><Stereo><GroupVolumes music="1" user1="1" user2="1" user3="1" user4="1" user5="1" user6="1" user7="1" user8="1" user9="1" user10="1" user11="1" user12="1"/></Stereo></ParameterMapFrontEnd></ParameterMaps></AudioConfig>"#;

    /// Fails if a title's layout or a circuit's low-pass switch stops reaching the audio, or if a
    /// title that names no layout plays the law because its file carries one.
    #[test]
    fn a_race_arms_the_rear_low_pass_from_its_title_and_its_circuit() {
        let mut audio = oag_sound::Audio::open(
            &oag_sound::settings::Settings::default(),
            None,
            None,
            oag_audio::MIN_BUFFER,
            false,
        );
        audio.set_hd_mix(oag_sound::hd_mix::Maps::parse(REAR_FILE));
        let mut emitters = oag_sound::sfx::TrackEmitters::default();
        let law = |audio: &oag_sound::Audio| audio.rear_low_pass();

        audio.arm_rear_low_pass(oag_hd::TITLE, &emitters);
        assert_eq!(
            law(&audio),
            Some(14_000.0),
            "HD reads its file's stereo value"
        );
        emitters.low_pass_off = true;
        audio.arm_rear_low_pass(oag_hd::TITLE, &emitters);
        assert_eq!(law(&audio), None, "a circuit with its low-pass off");
        emitters.low_pass_off = false;
        audio.arm_rear_low_pass(oag_pulse::TITLE, &emitters);
        assert_eq!(law(&audio), None, "Pulse names no layout");
        audio.arm_rear_low_pass(oag_omega::TITLE, &emitters);
        assert_eq!(
            law(&audio),
            None,
            "Omega's file has the element and nothing reads it"
        );
    }
}
