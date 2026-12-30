//! The front end's music in a capture, which `--dump-audio` writes out.

use super::Options;

impl Options {
    /// Starts the menus' music as the session does: the track of the style `frame` is in.
    pub(super) fn start_menu_music(
        &self,
        audio: &mut oag_sound::Audio,
        title: &'static oag_title::Title,
        frame: &oag_ui::menu::Frame,
    ) {
        let (settings, discs) = (&self.settings, &self.music_discs);
        crate::sound::follow_menu_track(audio, title, settings, frame, discs);
        audio.start_music(
            discs,
            settings.music_source(Some(title)),
            &oag_source::cache::default_audio_cache_dir(),
        );
    }
}
