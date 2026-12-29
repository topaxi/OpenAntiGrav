//! The scenery's per-frame animation tables, pulled out of `frame.rs` under
//! the 1,000-line rule in `scripts/check-file-size.py` - a move, with no
//! behaviour change.

impl super::super::Scene {
    /// Samples both animation mechanisms of every piece of scenery off the world clock and
    /// uploads them.
    ///
    /// The circuit's material tables are the exception on a capture: HD samples every material
    /// curve of the circuit, and binds its programs' `time`, at the frame context's clock
    /// (`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`, "The circuit's material curves"),
    /// which a pair imposes. In a race the two are one.
    pub(super) fn write_scenery_anims(
        &self,
        queue: &dyn oag_gpu::writes::Writes,
        seconds: f32,
        race: &crate::Race,
    ) {
        let started = |cue| race.anim_started(cue, seconds);
        self.track.write_anims(
            queue,
            super::super::scene_blocks::flame_seconds(race.flame_seconds(), seconds),
        );
        self.track
            .write_node_anims_started(queue, seconds, &started);
        for drawable in [
            self.sky.as_ref(),
            self.collision.as_ref(),
            self.pads.as_ref(),
            self.weapon_pads.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            drawable.write_anims(queue, seconds);
            // The scenery that *moves* rides the same clock as the scenery
            // that scrolls, so `--anim-seconds` aims both at once and a race
            // runs both off the tick.
            drawable.write_node_anims_started(queue, seconds, &started);
        }
    }
}
