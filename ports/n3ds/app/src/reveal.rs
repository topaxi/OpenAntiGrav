//! What the race just left opened on Pure (`n3ds_drive::pure_reveal`), a page per entry over
//! the menu, with textures of its own in place of the menu's.

use n3ds_drive::Input;
use n3ds_drive::pure_reveal::Between;
use n3ds_drive::shell::{self, Shell};
use oag_records::Store;
use oag_ui::frontend::Draw;

use crate::gpu;
use crate::menu_gpu::Pages;
use crate::now;

pub struct Reveal {
    between: Between,
    /// The menu's pages, set aside while the reveal's are up.
    menu_pages: Option<Pages>,
}

impl Reveal {
    pub fn new(records: Store) -> Self {
        Self {
            between: Between::new(records),
            menu_pages: None,
        }
    }

    /// Whether a page has the screen and the presses.
    pub fn up(&self) -> bool {
        self.between.pages().is_some()
    }

    /// Back from a race flown at `class`. `pages` gets the reveal's textures and gives up the
    /// menu's until the last page is left. The lines to log come back.
    #[inline(never)]
    pub fn returned(
        &mut self,
        shell: Option<&Shell>,
        records: Store,
        class: &str,
        pages: &mut Option<Pages>,
    ) -> Option<String> {
        let shell = shell?;
        let started = now();
        let opened = self.between.returned(
            shell.pure_pages.as_ref(),
            "disc",
            shell.title,
            &shell.strings,
            records,
            class,
        );
        match opened {
            Ok(false) => None,
            Err(error) => Some(format!("Show Unlocks: {error}")),
            Ok(true) => {
                let reveal = self.between.pages()?;
                let faces = [shell::ROWS, shell::BODY, shell::TITLE]
                    .map(|slot| shell.atlases[slot].as_ref());
                let Some(own) = Pages::of(reveal.sheet(), faces, 2) else {
                    // The menu again: a page that cannot be drawn must not take the presses.
                    self.between.give_up();
                    return Some("out of memory for Show Unlocks".to_owned());
                };
                self.menu_pages = pages.replace(own);
                let took = crate::ms((now() - started) as f64);
                Some(format!(
                    "Show Unlocks read in {took:.0} ms; first page {}",
                    reveal.words()
                ))
            }
        }
    }

    /// One frame's presses; `start` is START's edge. The menu's pages are back after the last.
    pub fn press(
        &mut self,
        input: &mut Input,
        start: bool,
        screen: &mut gpu::Gpu,
        pages: &mut Option<Pages>,
    ) {
        if self.between.press(input, start) {
            // The reveal's textures, which the last picture may still read.
            screen.settle();
            *pages = self.menu_pages.take();
        }
    }

    /// The page on show over black, which the grid leaves at the screen's sides.
    pub fn list(&self, shell: &Shell) -> Option<Vec<Draw>> {
        let reveal = self.between.pages()?;
        let (wide, high) = shell.skin.space().size;
        let mut list = vec![Draw::Fill {
            rect: [-wide / 4.0, -high / 4.0, wide * 1.5, high * 1.5],
            color: [0.0, 0.0, 0.0, 1.0],
        }];
        let sheet = reveal.sheet();
        list.extend(reveal.list(&|src| sheet.get(src)));
        Some(list)
    }
}
