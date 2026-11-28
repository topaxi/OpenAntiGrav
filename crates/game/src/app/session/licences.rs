//! A row of a list page opened: the MODS list's (`super::mods_page`) or the LICENCES list's,
//! whose row opens its licence text over the page (`oag_ui_screens::licences`).

use oag_ui_screens::licences::{self, Labels, Reader};

use crate::app::overlay::{Prompt, Purpose};
use crate::app::session::Session;
use crate::app::stage::Stage;

impl Session {
    /// Accept on the item `id` of the list page on screen.
    pub(crate) fn open_list_item(&mut self, id: &str) {
        let Stage::Menu(stage) = self.stack.top() else {
            return;
        };
        if stage.menu.page().id == licences::PAGE {
            self.open_licence(id);
        } else {
            self.open_mod_item(id);
        }
    }

    /// The licence text of the list row `id`, over the page.
    fn open_licence(&mut self, id: &str) {
        let (Some(component), Some(shell)) = (licences::component_of(id), self.shell.as_ref())
        else {
            return;
        };
        let labels = Labels::read(&shell.strings);
        if let Stage::Menu(stage) = self.stack.top_mut() {
            let reader = Reader::new(component, &labels, &stage.skin, &stage.default_atlas);
            stage.prompt = Some(Prompt::reading(Purpose::LicenceText, reader));
        }
    }
}
