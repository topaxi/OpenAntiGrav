//! Where a track file's host reference finds its picture on the disc that is in.
//!
//! One title ships on several discs, and they do not keep a picture in the same place: Pulse's
//! PS2 disc has pictures of the PSP's circuits in other circuits, under other names or not at
//! all. A reference is looked up in this order (`docs/formats/track-file.md`, "Another
//! platform's disc"):
//!
//! 1. the circuit and the name it spells;
//! 2. each further place its `also` list spells;
//! 3. the same asset path, spaces aside, in that circuit and then in the others the file names.

use std::collections::BTreeMap;
use std::sync::Arc;

use oag_assets::Archives;
use oag_mesh::mesh::ModelTexture;
use oag_trackfile::art::{Art, HostName, TextureSource};

use super::{HostTable, canonical, host_table};

/// The circuits the art's host references name, in the file's order, each read when a
/// reference needs it.
pub(super) struct Hosts {
    circuits: Vec<String>,
    /// By the circuit's canonical path.
    tables: BTreeMap<String, Option<HostTable>>,
    /// How many references the third rule answered.
    moved: usize,
}

impl Hosts {
    pub(super) fn new(art: &Art) -> Self {
        let mut circuits: Vec<String> = Vec::new();
        for source in &art.textures {
            let TextureSource::Host { entry, also, .. } = source else {
                continue;
            };
            for entry in std::iter::once(entry).chain(also.iter().map(|h| &h.entry)) {
                if !circuits.iter().any(|c| canonical(c) == canonical(entry)) {
                    circuits.push(entry.clone());
                }
            }
        }
        Self {
            circuits,
            tables: BTreeMap::new(),
            moved: 0,
        }
    }

    fn table(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        report: &mut Vec<String>,
    ) -> Option<&mut HostTable> {
        let key = canonical(entry);
        if !self.tables.contains_key(&key) {
            let table = host_table(archives, entry)
                .map_err(|e| {
                    report.push(format!(
                        "art: host circuit {entry} does not read on this disc ({e})"
                    ));
                })
                .ok();
            self.tables.insert(key.clone(), table);
        }
        self.tables.get_mut(&key)?.as_mut()
    }

    /// The picture of the reference `label` stands for in the report, `None` with a line there
    /// where no rule finds it.
    pub(super) fn picture(
        &mut self,
        archives: &mut Archives,
        label: &str,
        first: (&str, &str),
        also: &[HostName],
        report: &mut Vec<String>,
    ) -> Option<Arc<ModelTexture>> {
        let places =
            std::iter::once(first).chain(also.iter().map(|h| (h.entry.as_str(), h.name.as_str())));
        for (entry, name) in places {
            let Some(table) = self.table(archives, entry, report) else {
                continue;
            };
            let Some((at, more)) = table.find(archives, name) else {
                continue;
            };
            if let Some(picture) = table.texture(archives, at) {
                if more > 0 {
                    report.push(format!(
                        "{label}: {name} names {} nodes of {entry}; the first is drawn",
                        more + 1
                    ));
                }
                return Some(picture);
            }
        }
        let (entry, name) = first;
        if let Some(picture) = self.elsewhere(archives, entry, name, report) {
            self.moved += 1;
            return Some(picture);
        }
        report.push(format!(
            "{label}: {entry} has no decodable texture {name}, nor has another circuit the file \
             names; draws nothing"
        ));
        None
    }

    /// The node that carries `name`'s whole path in `entry`, or else in another circuit the file
    /// names. A bare file name is not looked for: two circuits use one for two pictures.
    fn elsewhere(
        &mut self,
        archives: &mut Archives,
        entry: &str,
        name: &str,
        report: &mut Vec<String>,
    ) -> Option<Arc<ModelTexture>> {
        if !name.contains(['\\', '/']) {
            return None;
        }
        let home = canonical(entry);
        let mut circuits = self.circuits.clone();
        circuits.sort_by_key(|c| canonical(c) != home);
        for circuit in circuits {
            let Some(table) = self.table(archives, &circuit, report) else {
                continue;
            };
            // Pictures that are files have one path for every circuit: the first rule read it.
            if table.files.is_some() {
                continue;
            }
            let at = table
                .names
                .iter()
                .position(|n| n.as_deref().is_some_and(|n| same_path(name, n)));
            if let Some(picture) = at.and_then(|at| table.texture(archives, at)) {
                return Some(picture);
            }
        }
        None
    }

    /// What the third rule did, for the report.
    pub(super) fn summary(&self) -> Option<String> {
        (self.moved > 0).then(|| {
            format!(
                "art: {} texture(s) found by their asset path, not where the file says",
                self.moved
            )
        })
    }
}

/// Whether two asset paths are one path but for spaces: the PSP's `Dark Track Textures` is the
/// PS2's `DarkTrackTextures`.
fn same_path(a: &str, b: &str) -> bool {
    bare_path(a) == bare_path(b)
}

/// An asset path as [`same_path`] compares it.
pub(super) fn bare_path(path: &str) -> String {
    canonical(path).replace(' ', "")
}

#[cfg(test)]
mod tests {
    use super::same_path;

    #[test]
    fn a_path_is_the_same_without_the_builds_root_its_spaces_and_its_case() {
        let psp = "Data\\Environments\\Dark Track Textures\\Dsurface6_7.tga";
        let ps2 = "Wipeout PSP\\PS2\\Data\\Environments\\DarkTrackTextures\\Dsurface6_7.tga";
        assert!(same_path(psp, ps2));
        assert!(!same_path(psp, "Data\\Environments\\Dsurface6_7.tga"));
    }
}
