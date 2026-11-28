//! What the activity stack holds under the stage on screen (ADR-0099).

use crate::app::activity_stack::{ActivityStack, RunId};
use crate::app::menu_stage::MenuStage;
use crate::app::race_stage::RaceStage;
use crate::app::screen_stage::Screen;

use super::{Stage, StageKind};

impl Stage {
    /// The run a stage belongs to on its own: a race's.
    pub(crate) fn own_run(&self) -> Option<RunId> {
        match self {
            Self::Race(stage) => Some(stage.run.id),
            _ => None,
        }
    }
}

impl ActivityStack<Stage> {
    /// How far below the top the menus on screen are: 0 when they are the top, else how many
    /// screens are pushed over them (ADR-0104). `None` when the menus are not on screen.
    pub(crate) fn menus_depth(&self) -> Option<usize> {
        for depth in 0.. {
            match self.below(depth)? {
                Stage::Screen(_) => {}
                Stage::Menu(_) => return Some(depth),
                _ => return None,
            }
        }
        None
    }

    /// The menus on screen: the top entry, or the one every screen on top is pushed over.
    pub(crate) fn menus(&self) -> Option<&MenuStage> {
        match self.below(self.menus_depth()?)? {
            Stage::Menu(stage) => Some(stage),
            _ => None,
        }
    }

    pub(crate) fn menus_mut(&mut self) -> Option<&mut MenuStage> {
        let depth = self.menus_depth()?;
        match self.below_mut(depth)? {
            Stage::Menu(stage) => Some(stage),
            _ => None,
        }
    }

    /// The menu tree itself is on top, no screen over it.
    pub(crate) fn menu_tree_on_top(&self) -> bool {
        matches!(self.top(), Stage::Menu(_))
    }

    /// The screen on top, if one is.
    pub(crate) fn screen(&self) -> Option<&Screen> {
        match self.top() {
            Stage::Screen(screen) => Some(screen),
            _ => None,
        }
    }

    pub(crate) fn screen_mut(&mut self) -> Option<&mut Screen> {
        match self.top_mut() {
            Stage::Screen(screen) => Some(screen),
            _ => None,
        }
    }

    /// The screen on top and the menus it is drawn with.
    pub(crate) fn screen_and_menus_mut(&mut self) -> Option<(&mut Screen, &mut MenuStage)> {
        let depth = self.menus_depth()?;
        match self.top_and_below_mut(depth)? {
            (Stage::Screen(screen), Stage::Menu(menus)) => Some((screen, menus)),
            _ => None,
        }
    }

    /// The menus on screen and the screen on top of them, if one is.
    pub(crate) fn menus_and_screen_mut(&mut self) -> Option<(&mut MenuStage, Option<&mut Screen>)> {
        let depth = self.menus_depth()?;
        if depth == 0 {
            return self.menus_mut().map(|menus| (menus, None));
        }
        match self.top_and_below_mut(depth)? {
            (Stage::Screen(screen), Stage::Menu(menus)) => Some((menus, Some(screen))),
            _ => None,
        }
    }

    /// The Race Campaign's screens on top, if they are.
    pub(crate) fn campaign(&self) -> Option<&crate::app::campaign_stage::CampaignStage> {
        match self.screen()? {
            Screen::Campaign(open) => Some(open),
            _ => None,
        }
    }

    pub(crate) fn campaign_mut(
        &mut self,
    ) -> Option<&mut crate::app::campaign_stage::CampaignStage> {
        match self.screen_mut()? {
            Screen::Campaign(open) => Some(open),
            _ => None,
        }
    }

    /// The LAN or online screen, wherever it is among the screens over the menus: JOIN GAME's
    /// Ship Select is pushed over it.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn lan_screen(&self) -> Option<&oag_ui_screens::join::Join> {
        self.screens().find_map(|screen| match screen {
            Screen::Lan(open) => Some(open),
            _ => None,
        })
    }

    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn lan_screen_mut(&mut self) -> Option<&mut oag_ui_screens::join::Join> {
        let over = self.menus_depth()?;
        let depth = (0..over).find(|&depth| {
            matches!(self.below(depth), Some(Stage::Screen(screen)) if matches!(**screen, Screen::Lan(_)))
        })?;
        match self.below_mut(depth)? {
            Stage::Screen(screen) => match &mut **screen {
                Screen::Lan(open) => Some(open),
                _ => None,
            },
            _ => None,
        }
    }

    /// The selection screen on top, if one is.
    pub(crate) fn pickers(&self) -> Option<&crate::app::screen_stage::Pickers> {
        match self.screen()? {
            Screen::Picker(open) => Some(open),
            _ => None,
        }
    }

    pub(crate) fn pickers_mut(&mut self) -> Option<&mut crate::app::screen_stage::Pickers> {
        match self.screen_mut()? {
            Screen::Picker(open) => Some(open),
            _ => None,
        }
    }

    /// Every screen over the menus, bottom first.
    pub(crate) fn screens(&self) -> impl Iterator<Item = &Screen> {
        let over = self.menus_depth().unwrap_or(0);
        let skip = self.depth_under_top() + 1 - over;
        self.iter().skip(skip).filter_map(|stage| match stage {
            Stage::Screen(screen) => Some(&**screen),
            _ => None,
        })
    }

    /// How far below the top the race paused under the menus is: a race entry directly under a
    /// menu entry. A finished race held under a replay watch is not one.
    pub(crate) fn paused_race_depth(&self) -> Option<usize> {
        self.find_under(StageKind::Race, StageKind::Menu)
    }

    /// The race paused under the menus.
    pub(crate) fn paused_race(&self) -> Option<&RaceStage> {
        match self.below(self.paused_race_depth()?)? {
            Stage::Race(stage) => Some(stage),
            _ => None,
        }
    }

    pub(crate) fn paused_race_mut(&mut self) -> Option<&mut RaceStage> {
        let depth = self.paused_race_depth()?;
        match self.below_mut(depth)? {
            Stage::Race(stage) => Some(stage),
            _ => None,
        }
    }

    /// Takes the race paused under the menus off the stack, the menus and any screen over them
    /// staying on top: those entries are popped, the menus replace the race, and the screens are
    /// pushed back. `None` when no race is paused directly under the menus on screen.
    pub(crate) fn take_paused_race(&mut self) -> Option<Box<RaceStage>> {
        let menus = self.menus_depth()?;
        if self.paused_race_depth() != Some(menus + 1) {
            return None;
        }
        let mut over: Vec<Stage> = (0..menus)
            .filter_map(|_| self.pop())
            .map(|popped| popped.entry.activity)
            .collect();
        let menu = self.pop()?.entry.activity;
        let race = match self.replace(menu, None).entry.activity {
            Stage::Race(stage) => Some(stage),
            _ => None,
        };
        while let Some(screen) = over.pop() {
            self.push(screen, None);
        }
        race
    }

    /// `stage` takes the place of everything on the stack, which comes back topmost first: a
    /// pop of every entry above the bottom, then a replace of it.
    pub(crate) fn replace_all(&mut self, stage: Stage, run: Option<RunId>) -> Vec<Stage> {
        let mut gone: Vec<Stage> = std::iter::from_fn(|| self.pop())
            .map(|popped| popped.entry.activity)
            .collect();
        gone.push(self.replace(stage, run).entry.activity);
        gone
    }

    /// Every race under the top, bottom first: paused under the menus, or finished under a
    /// replay watch.
    pub(crate) fn races_under_top(&self) -> impl Iterator<Item = &RaceStage> {
        let under = self.depth_under_top();
        self.iter().take(under).filter_map(|stage| match stage {
            Stage::Race(stage) => Some(&**stage),
            _ => None,
        })
    }

    /// Every race under the top: paused under the menus, or finished under a replay watch.
    pub(crate) fn races_under_top_mut(&mut self) -> impl Iterator<Item = &mut RaceStage> {
        let under = self.depth_under_top();
        self.iter_mut().take(under).filter_map(|stage| match stage {
            Stage::Race(stage) => Some(&mut **stage),
            _ => None,
        })
    }

    /// Every race on the stack, the one on screen included.
    pub(crate) fn races_mut(&mut self) -> impl Iterator<Item = &mut RaceStage> {
        self.iter_mut().filter_map(|stage| match stage {
            Stage::Race(stage) => Some(&mut **stage),
            _ => None,
        })
    }
}
