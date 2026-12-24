//! The clock of a 2048 event's results page (`oag_ui_screens::endrace::hd::EventPage`), on the
//! `Disc` flow that already holds HD's results screen.

use oag_ui_screens::endrace::hd::EventPage;
use oag_ui_screens::endrace::touch::Summary;

use super::EndRaceRuntime;

/// The summary of the event just flown and how long the page has been up.
#[derive(Debug)]
pub(super) struct Page {
    summary: Summary,
    ticks: u32,
}

impl Page {
    pub(super) fn tick(&mut self) {
        self.ticks = self.ticks.saturating_add(1);
    }

    /// The counts at their ends, as the screen shows them when it is opened a second time:
    /// `FUN_014c6f20` leaves the widget disarmed (`docs/ui/endrace-screens.md`,
    /// "Omega's 2048 event page").
    pub(super) fn settle(&mut self) {
        let counted = self.summary.xp.as_ref().map_or(0, |xp| xp.counted_ticks());
        self.ticks = self.ticks.max(counted);
    }

    pub(super) fn page(&self) -> EventPage<'_> {
        EventPage {
            summary: &self.summary,
            ticks: self.ticks,
        }
    }
}

impl EndRaceRuntime {
    /// Whether the results screen on top is the event's.
    pub(crate) fn shows_event_page(&self) -> bool {
        self.event.is_some() && self.flow.which() == super::endrace_flow::Which::Results
    }

    /// Shows `summary` as the 2048 event's page over the results table.
    pub(crate) fn show_event(&mut self, summary: Summary) {
        self.event = Some(Page { summary, ticks: 0 });
    }
}
