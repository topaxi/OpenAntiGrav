//! The browser's side of `pipelines_ahead`: nothing is compiled in the menus, since a page has no
//! thread of its own to do it on (`docs/tools/web.md`).

use super::session::Session;

pub(crate) struct PipelinesAhead;

impl PipelinesAhead {
    pub(crate) fn new(_windowed: bool) -> Self {
        Self
    }

    pub(crate) fn choose(&mut self, _entry: Option<&str>, _kind: &'static str) {}

    pub(crate) fn stop(&mut self) {}

    pub(crate) fn is_compiling(&self) -> bool {
        false
    }
}

impl Session {
    pub(crate) fn recorded_kind(&self, _mode: oag_race::Mode) -> &'static str {
        ""
    }

    pub(crate) fn tend_pipelines_ahead(&mut self) {}
}
