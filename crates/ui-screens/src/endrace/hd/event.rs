//! Wipeout Omega Collection's `EndRace Results` after a 2048 campaign event: the screen's
//! `2048Items` groups filled from the race, over the same standings grid.
//!
//! The law is the executable's (`FUN_014c52e0` fills the widgets, `FUN_014c49b0` counts them;
//! `docs/ui/endrace-screens.md`, "Omega's 2048 event page"). The words, verdict and XP are the
//! 2048 summary's own [`Summary`]: the two titles read the same event the same way.

use oag_ui::frontend::Placed;
use oag_ui::language::StringTable;
use oag_ui::menu::{Frame, Layers, Picture, Skin};

use super::super::touch::{Summary, Tone, xp::XpFrame};
use super::super::{FieldResults, Layout};

/// `TotalXPFill`'s width at a full bar: `FUN_014c49b0` writes `int(fraction * 73)`.
const FILL_FULL: f32 = 73.0;
/// `RankItem`'s authored width, which a rank-up's flip scales.
const RANK_WIDTH: f32 = 96.0;
/// What a rank-up leaves `RankText`'s scale at once the flip has written it.
const RANK_TEXT_SCALE: f32 = 0.65;
/// The `Post_Race_Medals` cell (`U`) each verdict shows.
const MEDAL_PASS_U: f32 = 256.0;
const MEDAL_ELITE_U: f32 = 512.0;
const MEDAL_FAIL_U: f32 = 0.0;
/// Long past every bracket's `delay`.
const SETTLED_SECONDS: f32 = 1.0e3;

/// The screen read twice, once per XP block that sits at the same place.
#[derive(Debug, Clone, Copy)]
pub struct EventLayouts<'a> {
    /// The face with the block that counts the race's XP.
    pub race: &'a Layout,
    /// The face with the block that shows the profile's total and rank.
    pub total: &'a Layout,
}

/// The front end the page is drawn in, as [`super::hd_results_draw_list`] takes it.
#[derive(Debug)]
pub struct Chrome<'a> {
    pub skin: &'a Skin,
    pub frame: &'a Frame,
    pub strings: &'a StringTable,
    pub backdrop: Option<Picture>,
    pub race_behind: bool,
}

/// What the event came to and how long the page has been up.
#[derive(Debug, Clone, Copy)]
pub struct EventPage<'a> {
    pub summary: &'a Summary,
    /// 60 Hz ticks since the page came up, which the XP counts run on.
    pub ticks: u32,
}

impl EventPage<'_> {
    fn frame(&self) -> Option<XpFrame> {
        let xp = self.summary.xp.as_ref()?;
        Some(xp.at_width(self.ticks, FILL_FULL))
    }

    /// The `Post_Race_Medals` cell, `None` where no medal block draws: a speed lap that did
    /// not pass, and an event with nothing to judge against.
    fn medal_u(&self) -> Option<f32> {
        match self.summary.tone {
            Tone::Pass => Some(MEDAL_PASS_U),
            Tone::Elite => Some(MEDAL_ELITE_U),
            Tone::Fail => Some(MEDAL_FAIL_U),
            Tone::Unjudged => None,
        }
    }

    /// The medal caption as `FUN_014c7300` writes it: one word in the middle line, else the
    /// first word above and the rest below.
    fn caption(&self, widget: &str) -> Option<String> {
        let label = self.summary.medal_label.as_deref()?;
        match (widget, label.split_once(' ')) {
            ("PostRaceMedalText", None) => Some(label.to_string()),
            ("PostRaceMedalText1", Some((first, _))) => Some(first.to_string()),
            ("PostRaceMedalText2", Some((_, rest))) => Some(rest.to_string()),
            _ => None,
        }
    }

    /// What the code writes into the widget `name`: `None` when the code fills it, or
    /// `Some(None)` to draw nothing (an authored placeholder never shows).
    fn text(&self, name: &str, frame: Option<&XpFrame>) -> Option<Option<String>> {
        let summary = self.summary;
        let xp = summary.xp.as_ref();
        Some(match name {
            "RaceSummaryTitle" => summary.title.clone(),
            "Objective" => summary.objective.clone(),
            // A speed lap writes its result to a widget this file does not author.
            "RaceResultText" => summary.result.clone().filter(|_| !summary.speed_shape),
            "PostRaceMedalText" | "PostRaceMedalText1" | "PostRaceMedalText2" => self.caption(name),
            "PassBonusXP" => xp
                .filter(|xp| xp.bonus_xp > 0 && !summary.speed_shape)
                .map(|xp| xp.bonus_xp.to_string()),
            // The speed lap's own XP box is not authored here either.
            "RaceXP" => frame
                .filter(|_| !summary.speed_shape)
                .map(|frame| frame.race_xp.to_string()),
            "RaceTotalXPNum" => frame.map(|frame| frame.event_total_now.to_string()),
            "TotalXPNum" => frame.map(|frame| frame.counter.to_string()),
            "RankText" => frame.map(|frame| frame.rank_text.clone()),
            _ => return None,
        })
    }

    /// `layout` with the code's writes made in it: texts, the medal's cell, the rank badge's
    /// flip and the XP bar.
    fn filled(&self, layout: &Layout) -> Layout {
        let frame = self.frame();
        let mut layout = layout.clone();
        let screen = &mut layout.screen;
        screen.texts.retain_mut(|text| {
            let Some(name) = text.name.as_deref() else {
                return true;
            };
            let flipped = frame.as_ref().filter(|frame| frame.flipped);
            match self.text(name, frame.as_ref()) {
                None => true,
                Some(None) => false,
                Some(Some(content)) => {
                    if name == "RankText"
                        && let Some(frame) = flipped
                    {
                        text.scale = RANK_TEXT_SCALE * frame.flip;
                    }
                    text.string = Some(content);
                    !text.string.as_deref().is_some_and(str::is_empty)
                }
            }
        });
        screen
            .images
            .retain_mut(|image| match image.name.as_deref() {
                Some("PostRaceMedal") => {
                    image.u = self.medal_u();
                    // Authored `centred="true"`: `x`,`y` are the middle, which is also
                    // where its captions stand.
                    if image.centred {
                        image.x -= image.width.unwrap_or(0.0) / 2.0;
                        image.y -= image.height.unwrap_or(0.0) / 2.0;
                    }
                    image.u.is_some()
                }
                Some("RankItem") => {
                    let flip = frame.as_ref().map_or(1.0, |frame| frame.flip);
                    image.width = Some((RANK_WIDTH * flip).floor());
                    image.x += ((1.0 - flip) * RANK_WIDTH / 2.0).floor();
                    true
                }
                _ => true,
            });
        screen.fills.retain_mut(|fill| match fill.name.as_deref() {
            Some("TotalXPFill") => {
                let Some(frame) = &frame else {
                    return false;
                };
                fill.width = Some(frame.fill_px.max(1) as f32);
                true
            }
            _ => true,
        });
        layout
    }
}

/// `EndRace Results`' draw list after a 2048 event: the grid [`super::hd_results_draw_list`]
/// draws, under the event's headline, XP block and medal.
#[must_use]
pub fn hd_event_results_draw_list(
    model: &FieldResults,
    page: EventPage<'_>,
    layouts: EventLayouts<'_>,
    chrome: Chrome<'_>,
    sprites: &dyn Fn(&str) -> Option<Placed>,
) -> Layers {
    let Chrome {
        skin,
        frame,
        strings,
        backdrop,
        race_behind,
    } = chrome;
    let total_face = page.frame().is_some_and(|frame| frame.showing_total);
    let layout = page.filled(if total_face {
        layouts.total
    } else {
        layouts.race
    });
    let mut layers = super::hd_results_draw_list(
        model,
        &layout,
        skin,
        frame,
        strings,
        backdrop,
        race_behind,
        sprites,
    );
    // The medal block's caption and corners, which the race screen leaves off with its own.
    let caption = strings.get_or_id("ER_MEDAL_AWARD");
    let labels: Vec<_> = layout
        .labels
        .iter()
        .filter(|label| label.text == caption)
        .cloned()
        .collect();
    crate::picker::hd::draw_labels(&labels, &mut layers.body);
    let brackets: Vec<_> = layout
        .screen
        .brackets
        .iter()
        .filter(|bracket| bracket.group.as_deref() == Some(MEDAL_BLOCK))
        .cloned()
        .collect();
    layers
        .body
        .extend(crate::campaign::hd::cell_brackets::draws(
            &brackets,
            sprites,
            SETTLED_SECONDS,
        ));
    layers
}

/// The `<Text>` that holds the medal's caption and corner marks.
const MEDAL_BLOCK: &str = "2048MedalBlock";

/// Every name the draw writes, for a loader or a test to check the file against.
pub const EVENT_WIDGETS: [&str; 11] = [
    "RaceSummaryTitle",
    "Objective",
    "RaceResultText",
    "PostRaceMedalText",
    "PostRaceMedalText1",
    "PostRaceMedalText2",
    "PassBonusXP",
    "RaceXP",
    "RaceTotalXPNum",
    "TotalXPNum",
    "RankText",
];
