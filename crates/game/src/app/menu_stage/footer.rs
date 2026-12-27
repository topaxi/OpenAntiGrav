//! The ordinary menu pages' own footer: the front-end root's `Confirm`/`Back`
//! legend and its scrolling tip ticker - split out of `menu_stage.rs` once
//! wiring the ticker in pushed that file past
//! `scripts/check-file-size.py`'s 1,000-line ceiling. The legend half is a
//! plain move (`MenuStage::render` drew it inline before); the ticker half
//! is new - see `MenuStage::render`'s own call site for both.

use oag_ui::frontend::Draw;
use oag_ui_screens::campaign::footer::Prompts;
use oag_ui_screens::picker;

use super::MenuStage;

/// The front-end root's `Confirm`/`Back` legend under Wipeout HD/Fury's own
/// `Team Selection` - `Back` shown, since the screen is always reached from
/// another. An RPCS3 frame of the screen shows both under it
/// (`screen-Team-Selection.png`, `racebox` walk). Empty on every other
/// title's picker, whose screens author their own footer text.
pub(super) fn hd_nav(
    legend: &Option<oag_ui_screens::campaign::footer::NavigationLegend>,
    picker: &crate::app::picker_stage::PickerStage,
) -> Vec<Draw> {
    match legend {
        Some(legend) if picker.layout.is_hd() => {
            legend.draw_gated(&picker::FaceScales::default(), true)
        }
        _ => Vec::new(),
    }
}

/// The ticker's own clip candidate: the draw's index in a flattened list,
/// plus its viewport's `(left, right)` in screen space - unresolved against
/// the value marquee's own clip until [`resolve_clip`] combines the two.
type TickerClip = Option<(usize, (f32, f32))>;

impl MenuStage {
    /// The front-end root's own `Confirm`/`Back` legend - see
    /// [`Self::nav_legend`]'s own doc for what `None` means.
    ///
    /// `Confirm` always; `Back` only past the tree's own root
    /// (`self.menu.depth() > 1`) - this build's own tree has no disc screen
    /// to read a gate off, but the boundary itself is measured, not guessed:
    /// see `docs/architecture/menus.md`'s "A mouse and a finger" section
    /// (`NavigationButtons` census, confidence ~70) for the two real RPCS3
    /// captures - `Main Menu` alone shows `Confirm` only, a page reached
    /// from it shows both - this reproduces.
    #[must_use]
    fn nav_legend_overlay(&self, mask: Option<u8>) -> Vec<Draw> {
        let mut draws = self.nav_legend_draws(mask);
        crate::campaign::drop_value_stamps(&self.skin, &mut draws);
        draws
    }

    fn nav_legend_draws(&self, mask: Option<u8>) -> Vec<Draw> {
        // The disc's pause screen draws its own footer.
        if self.on_pause_page() {
            return Vec::new();
        }
        let Some(legend) = &self.nav_legend else {
            return Vec::new();
        };
        // A pause screen laid out as the front end's own list (Pulse's) keeps the `Confirm` prompt and
        // loses the player's tag, which belongs to the frame bar the pause screen does not draw
        // (`docs/ui/pause-menu.md`, "Pulse").
        let shown = Prompts::of(mask, Prompts::back(self.menu.depth() > 1));
        if self.pause_scrim.is_some() {
            return legend
                .clone()
                .with_tag("")
                .draw_prompts(&picker::FaceScales::default(), shown);
        }
        legend.draw_prompts(&crate::prompts::footer_faces(&self.skin), shown)
    }

    /// The footer's own scrolling tip ticker, at [`Self::ticker_elapsed`] -
    /// see [`Self::ticker`]'s own doc. `None` on a source with none, no
    /// tips honestly to show, or (briefly, once a cycle) the gap between one
    /// tip leaving and the next entering - see
    /// `oag_ui_screens::campaign::footer::ticker_draw`'s own doc for that last case.
    ///
    /// Never gated on depth the way [`Self::nav_legend_overlay`]'s `Back`
    /// is: nothing measured suggests the disc hides the ticker on any
    /// ordinary page it appears on. The bound pair alongside the draw is the
    /// ticker's own viewport, `(left, right)` in screen space - what a
    /// caller turns into `Renderer::render_with`'s own `clip` once it has
    /// found the draw's index in its own flattened list, the same
    /// `oag_ui_screens::campaign::footer`-driven idiom
    /// `crate::app::campaign_stage::CampaignStage::ticker_clip_bounds` already
    /// uses for the Race Campaign's own footer.
    ///
    /// `measure` reads [`Self::default_atlas`]: the ticker draws in the
    /// `Default` role, the face the disc's own tips are lowercase in.
    #[must_use]
    fn ticker_overlay(&self, tips: &[String]) -> Option<(Draw, (f32, f32))> {
        if self.pause_scrim.is_some() {
            return None;
        }
        let layout = self.ticker.as_ref()?;
        let measure = oag_ui_screens::shell::fonts::text_ink(&self.default_atlas, self.pens);
        let draw = oag_ui_screens::campaign::footer::ticker_draw(
            layout,
            self.drawn_ticker_elapsed(),
            tips,
            &picker::FaceScales::default(),
            &measure,
        )?;
        let [x, _, width, _] = layout.viewport;
        Some((draw, (x, x + width)))
    }

    /// Where the ticker scrolls, `[x, y, width, height]` in the grid the page draws in; `None`
    /// where no ticker is drawn.
    #[must_use]
    pub(crate) fn ticker_box(&self) -> Option<[f32; 4]> {
        if self.pause_scrim.is_some() {
            return None;
        }
        let layout = self.ticker.as_ref()?;
        let [x, y, width, height] = layout.viewport;
        // One line of text at the top of the viewport, which is authored twice as tall.
        Some(self.skin.reach().moved([x, y, width, height.min(16.0)]))
    }

    /// `description` typed along the footer's `TextInfo` viewport (Wipeout
    /// Pure's selection-screen description line) `since` seconds after its
    /// screen appeared; nothing on a source with no such viewport.
    #[must_use]
    pub(super) fn description_overlay(&self, description: &str, since: f32) -> Vec<Draw> {
        let Some(layout) = self.ticker.as_ref() else {
            return Vec::new();
        };
        let measure = oag_ui_screens::shell::fonts::description_ink(
            &self.default_atlas,
            self.stats_atlas.as_ref(),
            self.pens,
        );
        let mut draws = oag_ui_screens::campaign::footer::description_draws(
            layout,
            description,
            Some(since),
            &measure,
        );
        self.skin.reach().appended(&mut draws);
        draws
    }

    /// A prompt or message drawn over the page: its scrim grows to a taller window, and
    /// whatever of it stands in the footer's band moves with the footer (`oag_ui::bands`).
    #[must_use]
    pub(super) fn over_reach(&self, mut draws: Vec<Draw>) -> Vec<Draw> {
        let reach = self.skin.reach();
        for draw in &mut draws {
            reach.content(draw);
        }
        draws
    }

    /// The footer a picker carries: the `Confirm`/`Back` legend and the ticker,
    /// on a title that draws a ticker at all and whose picker is its own
    /// layout (not HD's, which [`hd_nav`] covers). Pulse's pickers author the
    /// `Help` prompt and nothing else of the footer, and the original shows
    /// the rest under them, as far as the screen's own `NavigationButtons` allows.
    /// `None` elsewhere. The clip's index is into the returned draws; [`append`] moves it.
    #[must_use]
    pub(super) fn picker_footer(
        &self,
        picker: Option<&crate::app::picker_stage::PickerStage>,
        tips: &[String],
    ) -> Option<(Vec<Draw>, TickerClip)> {
        let own = picker.filter(|p| !p.layout.is_hd() && self.ticker.is_some())?;
        // The reason an entry cannot be raced is typed where the ticker runs.
        let tips = if own.model.unavailable().is_some() {
            &[]
        } else {
            tips
        };
        Some(self.masked_footer_overlay(Vec::new(), tips, own.layout.screen.navigation_buttons))
    }

    /// [`Self::nav_legend_overlay`] and [`Self::ticker_overlay`] appended to
    /// `list`, in that order - `MenuStage::render`'s own call site, pulled
    /// out here so the `self.change.is_none()` gate that skips both
    /// mid-transition is one branch there rather than two. The second half
    /// of the pair is the ticker's own clip, unresolved: see
    /// [`resolve_clip`] for what a caller still has to combine it with.
    #[must_use]
    pub(super) fn footer_overlay(
        &self,
        list: Vec<Draw>,
        ticker_tips: &[String],
    ) -> (Vec<Draw>, TickerClip) {
        self.masked_footer_overlay(list, ticker_tips, None)
    }

    /// [`Self::footer_overlay`] with a screen's `NavigationButtons` mask over the legend.
    pub(super) fn masked_footer_overlay(
        &self,
        list: Vec<Draw>,
        ticker_tips: &[String],
        mask: Option<u8>,
    ) -> (Vec<Draw>, TickerClip) {
        let reach = self.skin.reach();
        let mut legend = self.nav_legend_overlay(mask);
        reach.appended(&mut legend);
        let list: Vec<Draw> = list.into_iter().chain(legend).collect();
        match self.ticker_overlay(ticker_tips) {
            Some((mut draw, bounds)) => {
                reach.appended(std::slice::from_mut(&mut draw));
                let index = list.len();
                (
                    list.into_iter().chain(std::iter::once(draw)).collect(),
                    Some((index, bounds)),
                )
            }
            None => (list, None),
        }
    }
}

/// `footer`'s draws after `flat`, with the ticker's clip index moved to where
/// the ticker landed in the joined list. `footer` is [`MenuStage::picker_footer`]'s.
#[must_use]
pub(super) fn append(
    mut flat: Vec<Draw>,
    footer: Option<(Vec<Draw>, TickerClip)>,
) -> (Vec<Draw>, TickerClip) {
    let Some((extra, clip)) = footer else {
        return (flat, None);
    };
    let at = flat.len();
    flat.extend(extra);
    (flat, clip.map(|(index, bounds)| (index + at, bounds)))
}

/// Puts the pause overlay's `scrim` under `list` and moves the marquee's clips with the draws they
/// name, each of which is one further on.
pub(super) fn under_scrim(
    scrim: Draw,
    mut list: Vec<Draw>,
    mut clips: Vec<(usize, f32, f32)>,
) -> (Vec<Draw>, Vec<(usize, f32, f32)>) {
    list.insert(0, scrim);
    for (index, ..) in &mut clips {
        *index += 1;
    }
    (list, clips)
}

/// The clip `Self::render` hands `Renderer::render_with`, combining the value
/// marquee's own (`marquee_clip`, from `oag_ui_screens::marquee::apply`) with the
/// ticker's (`ticker_clip`, from [`MenuStage::ticker_overlay`]) - the render
/// pass has exactly one clip slot, and the two can genuinely both want it on
/// the same frame (an overflowing settings value while the footer ticker is
/// also scrolling).
///
/// **Chosen: the marquee wins.** An overflowing value is the thing a player
/// is reading; an unclipped ticker for as long as that row stays focused and
/// overflowing - not just one frame, since nothing here times out a held
/// selection - is a page-edge overdraw past its own footer strip, not a
/// correctness bug. `ticker_clip`'s own
/// index is shifted by one exactly when `frozen_race`, the same way the Race
/// Campaign's own ticker clip is (`CampaignStage::ticker_clip_bounds`'s call
/// site) - the pause overlay's `Fill` is prepended ahead of the unshifted
/// list either index was found against, and only on that path.
#[must_use]
pub(super) fn resolve_clip(
    marquee_clip: Option<(usize, f32, f32)>,
    ticker_clip: TickerClip,
    frozen_race: bool,
) -> Option<(usize, f32, f32)> {
    marquee_clip.or_else(|| {
        let (index, (left, right)) = ticker_clip?;
        let index = if frozen_race { index + 1 } else { index };
        Some((index, left, right))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(x: f32) -> Draw {
        Draw::Fill {
            rect: [x, 0.0, 1.0, 1.0],
            color: [1.0; 4],
        }
    }

    /// A marquee clip names a draw by index, so the pause scrim going in front has to move it.
    #[test]
    fn a_marquee_clip_still_names_its_draw_under_the_pause_scrim() {
        let list = vec![fill(1.0), fill(2.0)];
        let (list, clips) = under_scrim(fill(0.0), list, vec![(1, 10.0, 20.0)]);
        assert_eq!(list[0], fill(0.0));
        assert_eq!(clips, vec![(2, 10.0, 20.0)]);
        assert_eq!(list[clips[0].0], fill(2.0));
    }
}
