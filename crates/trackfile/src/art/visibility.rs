//! What can be seen from where (`[[art.section]]`): the circuit cut into at most 64 sections,
//! each with the sections that may be drawn from inside it.
//!
//! A mesh names the section it stands in (`oag_section`) and a spline point the one a craft
//! there is in (its `section_id`). A mesh without one, and every mesh while a camera is in no
//! section, is always drawn, so a file without the table draws all of its art.

use serde::{Deserialize, Serialize};

use super::{Art, finite};
use crate::Error;

/// How many sections a track may have: one bit each of a 64-bit mask.
pub const MAX_SECTIONS: u8 = 64;

/// One section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// Its number, below [`MAX_SECTIONS`].
    pub id: u8,
    /// The least corner of the box that holds its meshes, world space.
    pub min: [f32; 3],
    /// The greatest corner of that box.
    pub max: [f32; 3],
    /// The other sections that may be drawn from inside this one. It always sees itself.
    pub sees: Vec<u8>,
}

/// Every section has a number of its own and a whole box, and every number named is a section.
pub(super) fn validate(art: &Art) -> Result<(), Error> {
    let refuse = |what: String, why: String| Err(Error::Range { what, why });
    let mut known = 0u64;
    for section in &art.sections {
        let what = format!("art section {}", section.id);
        if section.id >= MAX_SECTIONS {
            return refuse(what, format!("a number is below {MAX_SECTIONS}"));
        }
        if known & (1 << section.id) != 0 {
            return refuse(what, "appears twice".into());
        }
        known |= 1 << section.id;
        finite(&what, "min", section.min)?;
        finite(&what, "max", section.max)?;
        if (0..3).any(|axis| section.min[axis] > section.max[axis]) {
            return refuse(what, "its box is inside out".into());
        }
    }
    let named = |id: u8| id < MAX_SECTIONS && known & (1 << id) != 0;
    for section in &art.sections {
        if let Some(id) = section.sees.iter().find(|&&id| !named(id)) {
            return refuse(
                format!("art section {}", section.id),
                format!("sees {id}, which is no section"),
            );
        }
    }
    for (index, mesh) in art.meshes.iter().enumerate() {
        let what = || format!("art mesh {index} ({})", mesh.name);
        match mesh.section {
            Some(id) if !named(id) => return refuse(what(), format!("{id} is no section")),
            Some(_) if mesh.transform.is_some() => {
                return refuse(what(), "a mesh that moves stands in no section".into());
            }
            _ => {}
        }
    }
    Ok(())
}
