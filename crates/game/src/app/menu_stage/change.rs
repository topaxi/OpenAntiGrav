//! A page change part-way through (`docs/ui/menus-original.md`, "The transition").

use oag_ui::menu;

use super::MenuStage;

/// A page change part-way through.
///
/// Held for as long as the tween runs and then dropped. See
/// [`menu::Layers::zoomed`] for the effect.
pub(crate) struct PageChange {
    /// The page being left, as it looked on its last frame.
    pub(super) leaving: menu::Layers,
    /// The clock both halves share.
    pub(super) tween: oag_ui::anim::Tween,
    /// How far each half travels.
    pub(super) shape: menu::Transition,
    /// Which way the tree was stepped.
    pub(super) step: menu::Step,
    /// The title's zoom.
    pub(super) zoom: oag_title::PageZoom,
}

impl PageChange {
    /// The half being left and the half arriving, as a draw `back` seconds short of the last
    /// step shows them.
    pub(super) fn poses(&self, back: f32) -> (menu::Pose, menu::Pose) {
        self.shape.poses(&self.tween, back, self.step, self.zoom)
    }
}

impl MenuStage {
    /// The page on screen as a change away from it leaves it. Taken **before** the input that
    /// may move the model, since the page stops existing once it has.
    pub(crate) fn leaving_page(
        &self,
        bound_keys: &dyn Fn(crate::input::Button) -> Vec<&'static str>,
        // A change mid-pause drops the full-screen chrome from the outgoing half too.
        paused: bool,
    ) -> menu::Layers {
        let mut leaving = menu::draw_list(
            &self.menu,
            &self.skin,
            bound_keys,
            &oag_ui_screens::shell::fonts::text_ink(&self.text_atlas, self.pens),
            None,
            &self.frame,
            paused,
        );
        // The page being left is the disc's own screen where it is one of tiles: the other
        // titles' pause lists have always faded as the front end's.
        let tiles = self
            .pause_screen_on_page()
            .is_some_and(|screen| screen.is_tiles());
        if let Some(drawn) = self.pause_draw(bound_keys).filter(|_| tiles) {
            leaving.chrome = drawn.chrome;
            leaving.body = drawn.body;
        }
        leaving
    }

    /// Whether a confirm or back press is dropped now rather than acted on.
    pub(crate) fn drops_presses(&self) -> bool {
        self.change.is_some() && self.skin.change_drops_presses()
    }

    /// `forward`, `back` or `none` (no zoom), while a change is in flight.
    pub(crate) fn zoom_direction(&self) -> Option<&'static str> {
        // Read off what is drawn: a page arriving from larger than the screen is a step back.
        self.change.as_ref().map(|change| {
            let arriving = change.poses(0.0).1.scale;
            if arriving == 1.0 {
                "none"
            } else if arriving > 1.0 {
                "back"
            } else {
                "forward"
            }
        })
    }

    /// Starts a page change, snapshotting the page being left.
    ///
    /// Called after the model has already moved, so `leaving` is passed in
    /// rather than drawn here - the page it holds no longer exists as far as
    /// the model is concerned. The model also says which way it went.
    ///
    /// A transition already in flight is **replaced**, not queued: a player
    /// holding a direction moves faster than half a second a page, and queueing
    /// would run the menus behind the input by however long the player kept
    /// going.
    pub(crate) fn begin_change(&mut self, leaving: menu::Layers) {
        let step = self.menu.take_step();
        self.change_tail = None;
        // The hub walks the tree's pages under one picture, so a step inside it is no change.
        if self.hub_shown && self.sync_hub() {
            return;
        }
        self.change = Some(PageChange {
            leaving,
            tween: oag_ui::anim::Tween::new(self.skin.transition_secs()),
            shape: menu::Transition::default(),
            step,
            zoom: self.skin.page_zoom(),
        });
    }
}
