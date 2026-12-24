//! How far ahead of the server the client runs, kept so that its input is there in time and no
//! earlier: an extra or a skipped tick now and then for a drift, and double speed for a client
//! that a silence left behind (`docs/networking/online-lobby.md`, "A link that loses").

use super::{ADJUST_COOLDOWN, LEAD_HIGH, LEAD_LOW, LEAD_TARGET};

/// How much of a new measurement of [`Steering::usual`] counts. Chosen.
const SHARE: f32 = 1.0 / 32.0;

/// What a step does about the lead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Speed {
    Skip,
    Keep,
    Extra,
}

#[derive(Debug, Default)]
pub(super) struct Steering {
    /// The present tick of the last adjustment.
    adjusted: u32,
    /// How far the present runs ahead of the newest record while the input is in time: the round
    /// trip and the server's buffer, in ticks.
    usual: Option<f32>,
    /// Extra ticks still to run before the lead is read again.
    owed: u32,
    /// The present tick of the last extra one run to catch up. A lead measured on an older input
    /// says nothing about it yet.
    settled: u32,
}

impl Steering {
    /// Takes the `lead` the server reported with the newest record, the one before tick `heard`,
    /// the present being at `present`.
    pub(super) fn hear(&mut self, lead: i16, present: u32, heard: u32) {
        let ahead = (i64::from(present) - i64::from(heard)) as f32;
        if (LEAD_LOW..=LEAD_HIGH).contains(&lead) {
            let usual = self.usual.get_or_insert(ahead);
            *usual += (ahead - *usual) * SHARE;
        } else if lead < 0
            && self.owed == 0
            && i64::from(heard) + i64::from(lead) >= i64::from(self.settled)
        {
            let short = f32::from(LEAD_TARGET) - f32::from(lead);
            // Inputs that were lost read as late ones too. Only a present that is itself nearer
            // to the server than usual is behind. One never yet in time is late.
            let behind = self.usual.map_or(short, |usual| usual - ahead);
            self.owed = behind.min(short).round().max(0.0) as u32;
        }
    }

    /// What the step at `present` does, `lead` being the last one reported.
    pub(super) fn speed(&mut self, lead: Option<i16>, present: u32) -> Speed {
        if self.owed > 0 {
            self.owed -= 1;
            self.adjusted = present;
            self.settled = present;
            return Speed::Extra;
        }
        let Some(lead) = lead else {
            return Speed::Keep;
        };
        if present.saturating_sub(self.adjusted) < ADJUST_COOLDOWN {
            return Speed::Keep;
        }
        let speed = if lead < LEAD_LOW {
            Speed::Extra
        } else if lead > LEAD_HIGH {
            Speed::Skip
        } else {
            return Speed::Keep;
        };
        self.adjusted = present;
        speed
    }

    /// The present waits for the server, so what was owed is no longer known.
    pub(super) fn waits(&mut self) {
        self.owed = 0;
    }
}
