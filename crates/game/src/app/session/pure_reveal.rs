//! Wipeout Pure's `Show Unlocks`, run on the way out of every race before `Main Menu`
//! (`docs/formats/pure-campaign.md`, "What the original reveals after a race"): the pause
//! menu's QUIT RACE, the end screens' rows and ESCAPE all pass here through
//! [`Session::leave_race`]. The screen is `oag_ui_screens::endrace::pure::reveal`'s, its
//! entries `crate::campaign::pure_unlocks`'s.

use log::warn;
use oag_gameplay::input::Button;
use oag_tables::pure_ai_stats::PureClass;
use oag_ui_screens::endrace::pure::reveal::Reveal;

use crate::app::pure_chain_stage::PureRevealStage;
use crate::app::screen_stage::Screen;

use super::Session;

impl Session {
    /// Shows what the race that was just left opened, over the menus. Nothing happens on a
    /// title with no list campaign, without a snapshot of the profile from the race's launch
    /// (`Session::unlock_before`, taken here so a later leave never compares against it), or
    /// when nothing opened. A leave that changed a medal reads the disc on this thread.
    pub(super) fn open_pure_reveal(&mut self) {
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let title = shell.title;
        // Before the snapshot is taken: on a map campaign the field is the unlock cards'.
        if title.campaign.list_entry.is_none() {
            return;
        }
        let Some(before) = self.unlock_before.take() else {
            return;
        };
        // No campaign row changed, so nothing can have opened: most leaves, and every quit that
        // recorded nothing, read no disc.
        if before.campaign_rows() == self.records.campaign_rows() {
            return;
        }
        let Some(front_end) = title.front_end else {
            return;
        };
        let root = front_end.root;
        let strings = shell.strings.clone();
        let sprites = std::sync::Arc::clone(&shell.sprites);
        let grid = [shell.space.size.0, shell.space.size.1];
        let globals: Vec<(String, String)> = shell
            .globals
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let faces = oag_ui_screens::picker::FaceScales {
            default: oag_ui_screens::picker::FaceScales::default_ratio(
                shell.font.line_height,
                shell.menu_font.as_ref().map(|menu| menu.line_height),
                shell.menu_skin.default_face_is_row_face,
            ),
            ..oag_ui_screens::picker::FaceScales::default()
        };
        let raced = self
            .raced_class
            .as_deref()
            .and_then(|raced| {
                PureClass::ALL
                    .into_iter()
                    .find(|class| class.title().eq_ignore_ascii_case(raced))
            })
            .unwrap_or(PureClass::Vector);
        let records = self.records.clone();
        let tiers = oag_tables::race_campaign::MedalTiers::standard();
        let was = crate::unlock::campaign_medal_of(&before, title.name, tiers);
        let now = crate::unlock::campaign_medal_of(&records, title.name, tiers);
        let opened_by = title
            .campaign
            .classes_at_start
            .map_or("", |gate| gate.opened_by);
        let loaded = self.with_menu_archives("Show Unlocks", |archives| {
            let campaign = crate::campaign::pure_list::load(archives, title)?;
            let entries = crate::campaign::pure_unlocks::opened_since(
                &campaign, &was, &now, raced, opened_by,
            );
            if entries.is_empty() {
                return anyhow::Ok(None);
            }
            let global_refs: Vec<(&str, &str)> = globals
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str()))
                .collect();
            let layout = crate::endrace::pure::load_reveal(
                archives,
                root,
                &strings,
                faces,
                grid,
                &global_refs,
            )?;
            Ok(Some((entries, layout)))
        });
        let (entries, layout) = match loaded {
            Some(Ok(Some(found))) => found,
            Some(Err(error)) => {
                warn!("{error:#} - no Show Unlocks reveal");
                return;
            }
            _ => return,
        };
        let pages = entries.iter().map(|entry| entry.words(&strings)).collect();
        let Some(reveal) = Reveal::new(pages) else {
            return;
        };
        if let Some(stage) = self.stack.menus_mut() {
            stage
                .renderer
                .set_sprites(&self.gpu.device, &self.gpu.queue, &sprites);
        }
        self.push_screen(Screen::PureReveal(PureRevealStage {
            reveal,
            layout,
            sprites,
        }));
    }

    /// One tick of the reveal: Cross, Start or a click turns the page.
    pub(crate) fn tick_pure_reveal(&mut self, pointer: &oag_ui::pointer::Pointer) {
        let mut turns = false;
        for button in [Button::Cross, Button::Start] {
            turns |= self.controls.buttons_mut().take(button);
        }
        if pointer.clicked {
            turns = true;
        }
        if turns {
            self.confirm_pure_reveal();
        }
    }

    /// The next page, or the main menu under the reveal once the last is left.
    pub(crate) fn confirm_pure_reveal(&mut self) {
        let Some(Screen::PureReveal(open)) = self.stack.screen_mut() else {
            return;
        };
        let done = open.reveal.confirm();
        self.play_navs(Some(oag_ui::menu::nav::Nav::Accept));
        if done {
            self.pop_screen();
        }
    }
}
