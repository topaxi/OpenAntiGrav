//! What a race opened on Wipeout Pure, shown over the menu before the player is back on it: the
//! desktop's `Show Unlocks` pages (`oag_ui_screens::endrace::pure::reveal`), one per entry.

use crate::pure_results::Source;
use oag_core::buttons::{Button, Input};
use oag_hud::sprite::Sheet;
use oag_raceplay::campaign::pure_list::PureDisc;
use oag_raceplay::campaign::pure_unlocks::opened_since;
use oag_raceplay::campaign::unlock::campaign_medal_of;
use oag_records::Store;
use oag_tables::pure_ai_stats::PureClass;
use oag_tables::race_campaign::MedalTiers;
use oag_ui::frontend::{Draw, Placed};
use oag_ui::language::StringTable;
use oag_ui_screens::endrace::Layout;
use oag_ui_screens::endrace::pure::reveal::{Reveal, draw_list};
use oag_ui_screens::shell::endrace::pure::reveal_layout;

/// The pages of one reveal, with the picture they are drawn with.
pub struct Reveals {
    reveal: Reveal,
    layout: Layout,
    sheet: Sheet,
}

impl Reveals {
    /// What opened between `before` and `after` while a race at `class` was flown, or `None`
    /// where nothing did. Where no campaign row changed the disc is not read.
    ///
    /// # Errors
    ///
    /// The disc's campaign or its `Show Unlocks` screen does not read.
    #[inline(never)]
    pub fn open(
        source: &Source,
        image: &str,
        title: &'static oag_title::Title,
        strings: &StringTable,
        (before, after): (&Store, &Store),
        class: &str,
    ) -> Result<Option<Self>, String> {
        if title.campaign.list_entry.is_none() || before.campaign_rows() == after.campaign_rows() {
            return Ok(None);
        }
        let mut archives =
            oag_assets::Archives::open(image, title).map_err(|e| format!("the disc: {e}"))?;
        let disc = PureDisc::read(&mut archives, title).ok_or("the campaign does not read")?;
        let raced = PureClass::ALL
            .into_iter()
            .find(|at| at.title().eq_ignore_ascii_case(class))
            .unwrap_or(PureClass::Vector);
        let tiers = MedalTiers::standard();
        let entries = opened_since(
            &disc.campaign,
            &campaign_medal_of(before, title.name, tiers),
            &campaign_medal_of(after, title.name, tiers),
            raced,
            title
                .campaign
                .classes_at_start
                .map_or("", |gate| gate.opened_by),
        );
        let pages = entries.iter().map(|entry| entry.words(strings)).collect();
        let Some(reveal) = Reveal::new(pages) else {
            return Ok(None);
        };
        let globals: Vec<(&str, &str)> = source
            .globals
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let xml = disc.root_screens.ok_or("no Show Unlocks screen")?;
        let layout = reveal_layout(&xml, strings, source.faces, source.grid, &globals)
            .map_err(|e| format!("{e:#}"))?;
        let sheet = picture(&mut archives, &layout)?;
        Ok(Some(Self {
            reveal,
            layout,
            sheet,
        }))
    }

    /// One frame's presses. `start` is START's edge, which confirms like the accept button.
    /// `true` once the last page is left.
    pub fn press(&mut self, input: &mut Input, start: bool) -> bool {
        (input.take(Button::Cross) || start) && self.reveal.confirm()
    }

    /// The picture's textures.
    #[must_use]
    pub fn sheet(&self) -> &Sheet {
        &self.sheet
    }

    /// The words of the page on show.
    #[must_use]
    pub fn words(&self) -> &str {
        self.reveal.page()
    }

    /// The page on show, `placed` finding a picture on [`Self::sheet`]'s textures.
    #[must_use]
    pub fn list(&self, placed: &dyn Fn(&str) -> Option<Placed>) -> Vec<Draw> {
        draw_list(&self.reveal, &self.layout, placed)
    }
}

/// The pictures `layout` draws, off `archives`.
fn picture(archives: &mut oag_assets::Archives, layout: &Layout) -> Result<Sheet, String> {
    let mut blobs = Vec::new();
    for image in &layout.screen.images {
        let (_, blob) = archives
            .read_texture(&image.src)
            .map_err(|error| format!("{}: {error}", image.src))?;
        blobs.push((image.src.clone(), blob));
    }
    Ok(Sheet::build(&blobs, &mut Vec::new()))
}
