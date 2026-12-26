//! `OAG_RECORD_PIPELINES=<file>`: writes the race pipelines this run asked for to `<file>`, one
//! description a line, for `scripts/record-race-pipelines.py` to merge into a title's recording
//! (`oag_mesh_render::mesh_render::recorded`).

use oag_mesh_render::mesh_render::recorded;

/// A recording under way, written when [`Self::finish`] is called.
pub(crate) struct Recording(Option<std::ffi::OsString>);

impl Recording {
    /// Starts one if the environment asks.
    pub(crate) fn begin() -> Self {
        let file = std::env::var_os("OAG_RECORD_PIPELINES");
        if file.is_some() {
            recorded::start();
        }
        Self(file)
    }

    pub(crate) fn finish(self) {
        let Some(file) = self.0 else { return };
        let mut text = recorded::finish().join("\n");
        text.push('\n');
        if let Err(error) = std::fs::write(&file, text) {
            log::error!("OAG_RECORD_PIPELINES: {}: {error}", file.display());
        }
    }
}
