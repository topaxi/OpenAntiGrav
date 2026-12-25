//! Wipeout 2048's end-of-race pages held open over a finished race: the runtime
//! behind [`EndRace::Touch`], and the [`EndRace`] enum that lets
//! `RaceStage::endrace` hold either title family's flow.
//!
//! The model and the drawing are `oag_ui_screens::endrace::touch`; what a
//! finished race says is `crate::endrace::touch::summary`; the flow that
//! builds and drives this is `crate::app::session::endrace_touch`. Like
//! [`super::endrace`], it draws inside `Stage::Race` over the race's own last
//! frame rather than moving to `Stage::Menu`.

use anyhow::Result;
use oag_gameplay::cue::TouchCue;

use crate::render::Renderer;
use oag_ui_screens::endrace::touch::{self, Button, Layouts, Page, Summary};

use oag_ui_screens::endrace::TouchResults;

use super::endrace::EndRaceRuntime;

/// Ticks a page holds before the next comes up on its own: `5.0` seconds at
/// the engine's fixed 60 Hz. Measured, `FUN_810cd0b8`.
const PAGE_TICKS: u32 = (touch::PAGE_SECONDS * 60.0) as u32;
/// Ticks after the finish before a confirm may leave. **Chosen, not
/// measured**: a throttle held across the line must not dismiss a page the
/// player has not seen.
const CONFIRM_AFTER_TICKS: u32 = 60;

/// Ticks (two minutes) past every count-up of the XP block.
const SETTLED_TICKS: u32 = 2 * 60 * 60;

/// What a confirmed tile asks the session to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// Race the same event again.
    Restart,
    /// Leave the finished race.
    Exit,
}

/// One press the flow reads, already separated from the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Press {
    /// Move the pad cursor to the neighbouring tile.
    Sideways,
    /// Previous page.
    Previous,
    /// Next page.
    Next,
    /// Activate the selected tile.
    Confirm,
}

/// Which page is up, which tile the pad is on, and the clocks: the GPU-free
/// half of [`TouchRuntime`], tested without a device.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Flow {
    pages: u8,
    /// The second page is [`Page::Objectives`] rather than [`Page::Results`].
    objectives: bool,
    page: u8,
    selected: Button,
    on_page: u32,
    since_finish: u32,
    /// A page has been left once, so the summary comes back with its numbers counted.
    turned: bool,
    /// The sounds not yet played, oldest first.
    sounds: [Option<TouchCue>; 4],
    results: Results,
    /// The pad's confirm turns to an unseen `Results` before it leaves.
    results_first: bool,
}

/// The original's third page, `Results`, drawn after a Detonator run or a Zone Battle: what it posts as
/// it opens is due either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Results {
    Ahead,
    Due,
    Posted,
}

impl Flow {
    /// Opens on [`Page::Summary`] with the exit tile under the cursor.
    pub(crate) fn new(has_objectives_page: bool, has_results_page: bool) -> Self {
        Self {
            pages: 1 + u8::from(has_objectives_page) + u8::from(has_results_page),
            objectives: has_objectives_page,
            page: 0,
            selected: Button::Exit,
            on_page: 0,
            since_finish: 0,
            turned: false,
            sounds: [Some(TouchCue::Summary), None, None, None],
            results: Results::Ahead,
            results_first: false,
        }
    }

    /// Makes a pad confirm on the exit tile show `Results` before it leaves, for a board
    /// that is the race's standings. **Chosen**: the original's tile is a touch target that
    /// leaves from any page, while this build's exit tile starts selected, so the confirm
    /// that dismisses the summary would skip the board.
    pub(crate) fn hold_exit_for_results(&mut self) {
        self.results_first = true;
    }

    /// The sounds the pages and tiles called for since the last call
    /// (`docs/ghidra/functions/vita-2048-eu-v104/menu-sounds.md`).
    pub(crate) fn take_sounds(&mut self) -> impl Iterator<Item = TouchCue> {
        std::mem::take(&mut self.sounds).into_iter().flatten()
    }

    fn sound(&mut self, cue: TouchCue) {
        if let Some(slot) = self.sounds.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(cue);
        }
    }

    pub(crate) fn page(&self) -> Page {
        match self.page {
            0 => Page::Summary,
            1 if self.objectives => Page::Objectives,
            _ => Page::Results,
        }
    }

    pub(crate) fn selected(&self) -> Button {
        self.selected
    }

    /// One tick. A page that has held [`PAGE_TICKS`] hands over to the next,
    /// and the last page stays.
    pub(crate) fn tick(&mut self) {
        self.since_finish = self.since_finish.saturating_add(1);
        self.on_page += 1;
        if self.on_page >= PAGE_TICKS {
            if self.page + 1 < self.pages {
                self.go(self.page + 1);
            } else {
                self.open_results();
            }
        }
    }

    fn open_results(&mut self) {
        if self.results == Results::Ahead {
            self.results = Results::Due;
        }
    }

    /// Whether `Results` has just opened: when the last drawn page has held its time, or on a
    /// page turn past it (`FUN_810cd0b8`, `race-voices.md`, "The place line"). Once.
    pub(crate) fn take_results_opened(&mut self) -> bool {
        let due = self.results == Results::Due;
        if due {
            self.results = Results::Posted;
        }
        due
    }

    fn go(&mut self, page: u8) {
        if page != self.page {
            self.sound(if page == 0 {
                TouchCue::Summary
            } else {
                TouchCue::Objective
            });
        }
        self.turned |= page != self.page;
        self.page = page;
        self.on_page = 0;
        if self.page() == Page::Results {
            self.open_results();
        }
    }

    /// The ticks the XP block counts from. Coming back to the summary after a
    /// page turn shows it counted: the original's tap sets every counter to its
    /// end (`FUN_810d056c`); a turn by any means doing so is **chosen**.
    pub(crate) fn xp_ticks(&self) -> u32 {
        if self.turned {
            self.on_page.saturating_add(SETTLED_TICKS)
        } else {
            self.on_page
        }
    }

    /// Whether a confirm may leave yet.
    pub(crate) fn takes_confirm(&self) -> bool {
        self.since_finish >= CONFIRM_AFTER_TICKS
    }

    /// Applies one press. Only [`Press::Confirm`] answers with an action.
    pub(crate) fn press(&mut self, press: Press) -> Option<Action> {
        match press {
            Press::Sideways => {
                self.selected = match self.selected {
                    Button::Restart => Button::Exit,
                    Button::Exit => Button::Restart,
                };
                None
            }
            Press::Previous => {
                self.go(self.page.saturating_sub(1));
                None
            }
            Press::Next => {
                if self.page + 1 == self.pages {
                    self.open_results();
                }
                self.go((self.page + 1).min(self.pages - 1));
                None
            }
            Press::Confirm => {
                let unseen = self.results_first && self.results == Results::Ahead;
                if unseen && self.takes_confirm() && self.selected == Button::Exit {
                    self.go(self.page + 1);
                    return None;
                }
                self.confirm(self.selected)
            }
        }
    }

    /// A tap on a tile: selects it and answers its action at once, held to
    /// the same guard as [`Press::Confirm`].
    pub(crate) fn tap_tile(&mut self, button: Button) -> Option<Action> {
        self.selected = button;
        self.confirm(button)
    }

    /// A tap on the panel turns the page, wrapping, when there is more than one.
    pub(crate) fn tap_panel(&mut self) {
        if self.pages > 1 {
            self.go((self.page + 1) % self.pages);
        }
    }

    fn confirm(&mut self, button: Button) -> Option<Action> {
        self.takes_confirm().then(|| {
            self.sound(TouchCue::Confirm);
            self.action_of(button)
        })
    }

    fn action_of(&self, button: Button) -> Action {
        match button {
            Button::Restart => Action::Restart,
            Button::Exit => Action::Exit,
        }
    }
}

/// The pages, drawn over the race.
pub(crate) struct TouchRuntime {
    layouts: Layouts,
    sprites: oag_hud::sprite::Sheet,
    model: Summary,
    strings: oag_ui::language::StringTable,
    renderer: Renderer,
    space: oag_display::space::Space,
    scales: Vec<(String, f32)>,
    atlas: oag_ui::font::Atlas,
    flow: Flow,
    place: u8,
}

/// The race-independent half of [`TouchRuntime`]: the disc's pages and the renderer
/// that draws them. Built on the EndRace worker (`session::endrace::prefetch`).
pub(crate) struct TouchPrep {
    screens: crate::endrace::touch::TouchScreens,
    renderer: Renderer,
    space: oag_display::space::Space,
    scales: Vec<(String, f32)>,
    atlas: oag_ui::font::Atlas,
}

impl TouchPrep {
    /// # Errors
    ///
    /// Propagates the renderer's own pipeline-build errors.
    pub(crate) fn build(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        screens: crate::endrace::touch::TouchScreens,
        space: oag_display::space::Space,
        atlas: oag_ui::font::Atlas,
        scales: Vec<(String, f32)>,
    ) -> Result<Self> {
        // Only the pages' own textures: the front end's whole sheet is hundreds of MB to
        // upload, and the race's frames waited on it.
        let mut screens = screens;
        screens.sprites = screens.sprites.subset(&screens.drawn);
        log::debug!(
            "endrace: the touch sheet is {}x{}",
            screens.sprites.width,
            screens.sprites.height
        );
        let mut renderer =
            Renderer::new(device, queue, format, None, atlas.clone(), &screens.sprites)?;
        renderer.set_space(space);
        Ok(Self {
            screens,
            renderer,
            space,
            scales,
            atlas,
        })
    }
}

impl TouchRuntime {
    pub(crate) fn new(
        prep: TouchPrep,
        model: Summary,
        strings: oag_ui::language::StringTable,
        place: u8,
    ) -> Self {
        let mut flow = Flow::new(model.has_objectives_page(), model.results.is_some());
        if matches!(model.results, Some(TouchResults::ZoneBattle(_))) {
            flow.hold_exit_for_results();
        }
        Self {
            place,
            strings,
            flow,
            layouts: prep.screens.layouts,
            sprites: prep.screens.sprites,
            model,
            renderer: prep.renderer,
            space: prep.space,
            scales: prep.scales,
            atlas: prep.atlas,
        }
    }

    pub(crate) fn space(&self) -> oag_display::space::Space {
        self.space
    }

    /// Takes the retry and leave tiles off: a replay's page takes no press.
    pub(crate) fn read_only(&mut self) {
        self.layouts.shell.screen.touch_buttons.clear();
    }

    /// The player's finishing place, `1`-based.
    pub(crate) fn place(&self) -> u8 {
        self.place
    }

    pub(crate) fn flow_mut(&mut self) -> &mut Flow {
        &mut self.flow
    }

    /// What a pointer did this tick, in the grid.
    pub(crate) fn pointer_hit(&self, pointer: &oag_ui::pointer::Pointer) -> Option<touch::Hit> {
        touch::pointer_hit(&self.layouts, &self.model, pointer)
    }

    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
    ) {
        let sprites = &self.sprites;
        let list = touch::draw_list(
            &self.model,
            self.flow.page(),
            self.flow.xp_ticks(),
            self.flow.selected(),
            &self.layouts,
            &self.strings,
            &|src| sprites.get(src),
            &self.scales,
            &self.atlas,
        );
        self.renderer
            .overlay(device, queue, encoder, view, &list, viewport);
    }
}

/// Whichever family's end-of-race flow this race holds.
pub(crate) enum EndRace {
    /// Pulse's and HD's `Results`/`Rewards`/`Menu`.
    Disc(Box<EndRaceRuntime>),
    /// 2048's `RaceSummary` pages.
    Touch(Box<TouchRuntime>),
    /// Pure's `Race End *` chain.
    Pure(Box<super::endrace_pure::PureRuntime>),
}

impl std::fmt::Debug for EndRace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disc(runtime) => runtime.fmt(f),
            Self::Touch(_) => f.write_str("EndRace::Touch"),
            Self::Pure(_) => f.write_str("EndRace::Pure"),
        }
    }
}

impl EndRace {
    /// The grid the screens are authored in.
    pub(crate) fn space(&self) -> oag_display::space::Space {
        match self {
            Self::Disc(runtime) => runtime.space(),
            Self::Touch(runtime) => runtime.space(),
            Self::Pure(runtime) => runtime.space(),
        }
    }

    /// The results' headline - none on the touch pages or on Pure's.
    pub(crate) fn headline(&self) -> Option<oag_ui_screens::endrace::Headline> {
        match self {
            Self::Disc(runtime) => runtime.headline(),
            _ => None,
        }
    }

    /// Whether the results screen on top is a 2048 event's (`hd::EventPage`).
    pub(crate) fn shows_event_page(&self) -> bool {
        matches!(self, Self::Disc(runtime) if runtime.shows_event_page())
    }

    /// Where the disc screens' loyalty reveal stands, while `EndRace Rewards` is up.
    pub(crate) fn loyalty_reveal(&self) -> Option<String> {
        match self {
            Self::Disc(runtime) => runtime.loyalty_reveal(),
            _ => None,
        }
    }

    /// Whether HD's standings page is up, `None` where there is none.
    pub(crate) fn standings_shown(&self) -> Option<bool> {
        match self {
            Self::Disc(runtime) => runtime.standings_shown(),
            _ => None,
        }
    }

    /// `EndRace Menu`, while it is the screen up - never, on the touch pages.
    pub(crate) fn menu_on_screen(&self) -> Option<&oag_ui_screens::endrace::EndRaceMenu> {
        match self {
            Self::Disc(runtime) if runtime.on_menu() => Some(runtime.menu()),
            _ => None,
        }
    }

    /// Pure's `Proceed Menu` rows (their string ids) and the selected one, while it is up.
    pub(crate) fn pure_menu(&self) -> Option<(Vec<&'static str>, Option<&'static str>)> {
        let Self::Pure(runtime) = self else {
            return None;
        };
        let flow = runtime.flow();
        flow.on_menu().then(|| {
            (
                flow.choices().iter().map(|c| c.idstring()).collect(),
                flow.choices().get(flow.cursor()).map(|c| c.idstring()),
            )
        })
    }

    /// The touch pages' page and pad tile, `None` off 2048.
    pub(crate) fn touch_page(&self) -> Option<(String, String)> {
        let Self::Touch(runtime) = self else {
            return None;
        };
        Some((
            format!("{:?}", runtime.flow.page()).to_ascii_lowercase(),
            format!("{:?}", runtime.flow.selected()).to_ascii_lowercase(),
        ))
    }

    /// Whether `Race End Photo` is up - never, on the touch pages.
    pub(crate) fn is_photo(&self) -> bool {
        matches!(self, Self::Disc(runtime) if runtime.is_photo())
    }

    /// Whether `Race End Photo` is up and has been entered, so SELECT on it opens photo mode.
    pub(crate) fn photo_takes_select(&self) -> bool {
        matches!(self, Self::Disc(runtime) if runtime.is_photo() && runtime.takes_confirm())
    }

    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        viewport: (f32, f32, f32, f32),
        target_size: (u32, u32),
    ) {
        match self {
            Self::Disc(runtime) => {
                runtime.draw(device, queue, encoder, view, viewport, target_size);
            }
            Self::Touch(runtime) => runtime.draw(device, queue, encoder, view, viewport),
            Self::Pure(runtime) => {
                runtime.draw(device, queue, encoder, view, viewport, target_size);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(flow: &mut Flow, ticks: u32) -> u32 {
        (0..ticks)
            .filter(|_| {
                flow.tick();
                flow.take_results_opened()
            })
            .count() as u32
    }

    /// `Results` opens once, after the last drawn page has held its time: ten seconds with an
    /// objectives page, five without, or on a page turn past the last.
    #[test]
    fn results_opens_once_after_the_last_page() {
        let mut two = Flow::new(true, false);
        assert_eq!(hold(&mut two, 2 * PAGE_TICKS - 1), 0);
        assert_eq!(hold(&mut two, 1), 1);
        assert_eq!(hold(&mut two, 3 * PAGE_TICKS), 0);

        let mut one = Flow::new(false, false);
        assert_eq!(hold(&mut one, PAGE_TICKS - 1), 0);
        assert_eq!(hold(&mut one, 1), 1);

        let mut turned = Flow::new(false, false);
        turned.press(Press::Next);
        assert!(turned.take_results_opened());
    }

    /// A board that is the standings comes up before the pad's confirm can leave; a tap on the
    /// exit tile still leaves at once.
    #[test]
    fn a_held_exit_shows_the_board_before_it_leaves() {
        let mut held = Flow::new(false, true);
        held.hold_exit_for_results();
        for _ in 0..CONFIRM_AFTER_TICKS {
            held.tick();
        }
        assert_eq!(held.press(Press::Confirm), None);
        assert_eq!(held.page(), Page::Results);
        assert_eq!(held.press(Press::Confirm), Some(Action::Exit));

        let mut tapped = Flow::new(false, true);
        tapped.hold_exit_for_results();
        for _ in 0..CONFIRM_AFTER_TICKS {
            tapped.tick();
        }
        assert_eq!(tapped.tap_tile(Button::Exit), Some(Action::Exit));
    }

    fn flow() -> Flow {
        let mut flow = Flow::new(true, false);
        for _ in 0..CONFIRM_AFTER_TICKS {
            flow.tick();
        }
        flow
    }

    #[test]
    fn each_page_and_each_answered_tile_is_heard_once() {
        let mut flow = Flow::new(true, false);
        let heard = |flow: &mut Flow| flow.take_sounds().collect::<Vec<_>>();
        assert_eq!(heard(&mut flow), [TouchCue::Summary]);
        flow.press(Press::Confirm);
        assert_eq!(heard(&mut flow), [], "an early confirm is eaten silently");
        for _ in 0..PAGE_TICKS {
            flow.tick();
        }
        assert_eq!(heard(&mut flow), [TouchCue::Objective]);
        flow.tap_panel();
        assert_eq!(heard(&mut flow), [TouchCue::Summary]);
        flow.press(Press::Confirm);
        assert_eq!(heard(&mut flow), [TouchCue::Confirm]);
    }

    /// A Detonator run's `Results` is a page to turn to, after the objectives page when
    /// there is one, and posts what it opens with once.
    #[test]
    fn a_results_table_is_the_last_page() {
        let mut flow = Flow::new(false, true);
        flow.press(Press::Next);
        assert_eq!(flow.page(), Page::Results);
        assert!(flow.take_results_opened());
        flow.press(Press::Next);
        assert_eq!(flow.page(), Page::Results);
        assert!(!flow.take_results_opened());

        let mut both = Flow::new(true, true);
        both.press(Press::Next);
        assert_eq!(both.page(), Page::Objectives);
        both.press(Press::Next);
        assert_eq!(both.page(), Page::Results);
    }

    #[test]
    fn a_confirm_in_the_first_second_leaves_nothing() {
        let mut flow = Flow::new(false, false);
        flow.tick();
        assert_eq!(flow.press(Press::Confirm), None);
        assert_eq!(flow.tap_tile(Button::Restart), None);
    }

    #[test]
    fn the_cursor_starts_on_the_exit_tile_and_confirm_answers_it() {
        let mut flow = flow();
        assert_eq!(flow.selected(), Button::Exit);
        assert_eq!(flow.press(Press::Confirm), Some(Action::Exit));
        flow.press(Press::Sideways);
        assert_eq!(flow.press(Press::Confirm), Some(Action::Restart));
    }

    #[test]
    fn a_page_holds_five_seconds_then_hands_over_and_the_last_stays() {
        let mut flow = Flow::new(true, false);
        for _ in 0..PAGE_TICKS - 1 {
            flow.tick();
        }
        assert_eq!(flow.page(), Page::Summary);
        flow.tick();
        assert_eq!(flow.page(), Page::Objectives);
        for _ in 0..PAGE_TICKS * 2 {
            flow.tick();
        }
        assert_eq!(flow.page(), Page::Objectives);
    }

    #[test]
    fn an_event_with_no_objective_has_one_page_and_a_panel_tap_changes_nothing() {
        let mut flow = Flow::new(false, false);
        flow.tap_panel();
        flow.press(Press::Next);
        assert_eq!(flow.page(), Page::Summary);
    }

    #[test]
    fn paging_by_pad_and_by_tap_turn_the_same_pages() {
        let mut flow = flow();
        flow.press(Press::Next);
        assert_eq!(flow.page(), Page::Objectives);
        flow.press(Press::Previous);
        assert_eq!(flow.page(), Page::Summary);
        flow.tap_panel();
        assert_eq!(flow.page(), Page::Objectives);
    }

    /// Walking the strip by pad: from the first tile, Sideways reaches the second and comes
    /// back, each tile answers its own action, and so on both pages. No tile does nothing.
    #[test]
    fn every_strip_tile_the_pad_reaches_acts_on_every_page() {
        for page in [Press::Previous, Press::Next] {
            let mut flow = flow();
            flow.press(page);
            let first = flow.selected();
            let mut seen = Vec::new();
            loop {
                let action = flow.press(Press::Confirm);
                assert!(action.is_some(), "{:?} does nothing", flow.selected());
                seen.push(action);
                flow.press(Press::Sideways);
                if flow.selected() == first {
                    break;
                }
            }
            assert_eq!(seen, [Some(Action::Exit), Some(Action::Restart)]);
        }
    }
}
