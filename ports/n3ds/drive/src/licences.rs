//! LICENCES on a console: the desktop's list page and reader
//! (`oag_ui_screens::licences`), with the console's own list, read while it is looked at
//! and dropped again (`docs/tools/licences.md`, "On the consoles").

use oag_ui::font::Atlas;
use oag_ui::language::StringTable;
use oag_ui::menu::{Definition, Skin};
use oag_ui_screens::licences::{self, Document, Labels, Reader};

use crate::shell::{BODY, ROWS};

/// One row per component of this port's build on `definition`'s list page.
pub fn expand(definition: &mut Definition) {
    licences::expand_from(definition, &Document::this_builds());
}

/// Whether `page` is the list, whose rows open a text.
#[must_use]
pub fn is_list(page: &str) -> bool {
    page == licences::PAGE
}

/// The face the reader's text is drawn in: what the `Default` role names.
#[must_use]
pub fn face<'a>(atlases: &'a [Option<Atlas>; 3], body_role: Option<&str>) -> Option<&'a Atlas> {
    let body = body_role.filter(|role| *role == oag_ui::language::roles::DEFAULT);
    body.and(atlases[BODY].as_ref())
        .or(atlases[ROWS].as_ref())
}

/// The text of the list row `id`, wrapped for `skin`'s screen in `face`.
#[must_use]
pub fn open(id: &str, strings: &Labels, skin: &Skin, face: &Atlas) -> Option<Reader> {
    let document = Document::this_builds();
    let component = licences::component_in(&document, id)?;
    Some(Reader::of(&document, component, strings, skin, face))
}

/// The reader's words in `strings`' language.
#[must_use]
pub fn labels(strings: &StringTable) -> Labels {
    Labels::read(strings)
}
