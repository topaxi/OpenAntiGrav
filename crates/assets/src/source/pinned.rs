//! One entry served from a named archive, where the mount order picks another.

use super::{Archives, Held};

impl Archives {
    /// Serves `name` from the mounted archive whose file is `archive`
    /// (`data06.psarc`, either case) from here on, ahead of the mount order and
    /// behind the player's override. `false`, and nothing changes, when no such
    /// archive holds it.
    pub fn serve_from(&mut self, name: &str, archive: &str) -> bool {
        let found = self.holders_of(name).into_iter().find(|at| {
            let label = self.label_at(*at);
            let file = label.rsplit(['/', '\\', ':']).next().unwrap_or(label);
            !matches!(at, Held::Override) && file.eq_ignore_ascii_case(archive)
        });
        if let Some(at) = found {
            self.pinned.push((fold(name), at));
        }
        found.is_some()
    }

    pub(super) fn pinned_holder(&self, name: &str) -> Option<Held> {
        if self.pinned.is_empty() {
            return None;
        }
        let name = fold(name);
        self.pinned
            .iter()
            .find(|(pinned, _)| *pinned == name)
            .map(|(_, at)| *at)
    }
}

fn fold(name: &str) -> String {
    name.replace('\\', "/").to_ascii_lowercase()
}
