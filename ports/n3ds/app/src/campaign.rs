//! `RACE CAMPAIGN`'s screens on the 3DS: `n3ds_drive::campaign` over its own textures, laid as
//! the menu's pages are.

use n3ds_drive::Input;
use n3ds_drive::campaign::{Campaign, Look, Outcome};
use n3ds_drive::menu::cell_choice;
use n3ds_drive::shell::{self, Shell};
use oag_raceplay::front::{Offer, Pick};
use oag_tables::race_campaign::Difficulty;
use oag_ui::frontend::{Draw, Placed};

use crate::menu_gpu::Pages;
use crate::records::Keeper;

pub struct Screens {
    campaign: Campaign,
    placed: Vec<(String, Placed)>,
    /// The menu's pages, set aside while these are up.
    menu_pages: Option<Pages>,
}

impl Screens {
    /// The screens over `shell`, on the cell named `land` where `RETURN TO GRID` asks. `pages`
    /// gets this screen's textures and gives up the menu's until [`Self::close`].
    pub fn open(
        shell: &Shell,
        keeper: &Keeper,
        offer: &Offer,
        pick: &Pick,
        land: Option<&str>,
        pages: &mut Option<Pages>,
    ) -> Result<(Self, Vec<String>), String> {
        let (mut campaign, mut lines) = Campaign::open(
            "disc",
            shell.title,
            &shell.layout,
            &shell.strings,
            keeper.store(),
        )?;
        let locked = campaign
            .lock_unraceable(&|cell| cell_choice(pick, offer, cell, Difficulty::Medium).is_ok());
        lines.push(format!(
            "{locked} campaign cells locked: not in this data folder"
        ));
        if let Some(cell) = land {
            campaign.land_on(cell);
        }
        let faces =
            [shell::ROWS, shell::BODY, shell::TITLE].map(|slot| shell.atlases[slot].as_ref());
        let own = Pages::of(campaign.sheet(), faces, 2)
            .ok_or("out of memory for the campaign's screens")?;
        let placed = campaign.sheet().entries().to_vec();
        let menu_pages = pages.replace(own);
        Ok((
            Self {
                campaign,
                placed,
                menu_pages,
            },
            lines,
        ))
    }

    pub fn update(&mut self, input: &mut Input) -> Outcome {
        self.campaign.update(input)
    }

    /// Writes the rung and cursor left, and gives `pages` the menu's back.
    pub fn close(mut self, keeper: &mut Keeper, pages: &mut Option<Pages>) -> Vec<String> {
        let campaign = &mut self.campaign;
        let lines = keeper.change(|store| campaign.keep(store));
        *pages = self.menu_pages.take();
        lines
    }

    pub fn list(&self, shell: &mut Shell) -> Option<Vec<Draw>> {
        let rows = shell.atlases[shell::ROWS].as_ref()?;
        shell.skin.tick_pulse(1.0 / 60.0);
        let (wide, high) = shell.skin.space().size;
        let look = Look {
            skin: &shell.skin,
            frame: &shell.frame,
            strings: &shell.strings,
        };
        let placed = |src: &str| {
            self.placed
                .iter()
                .find(|(name, _)| name == src)
                .map(|(_, placed)| *placed)
        };
        let footer = self.campaign.footer();
        // The grid is not the screen's shape: what it leaves is black.
        let mut list = vec![Draw::Fill {
            rect: [-wide / 4.0, -high / 4.0, wide * 1.5, high * 1.5],
            color: [0.0, 0.0, 0.0, 1.0],
        }];
        list.extend(self.campaign.draw(&look, &placed, (rows, None), &footer));
        Some(list)
    }
}
