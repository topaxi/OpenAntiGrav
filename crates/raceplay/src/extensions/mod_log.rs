//! A module's log lines: what `oag.log` collected during a call, capped and tagged with the
//! mod's id (`docs/architecture/wasm-extensions/determinism-and-state.md`, "Log lines").
//!
//! Lines are an output. Nothing here is hashed or fed back to a module: the host function
//! behaves the same with logging on or off, so a race plays the same either way. Logging is
//! on in debug builds and wherever `OAG_MOD_LOG=1` is set.

use oag_modhost::Log;

/// Lines one module may emit in one race; past it the rest are dropped.
pub(super) const MAX_PER_RACE: u32 = 256;

/// What a slot has emitted so far.
#[derive(Debug, Clone, Default)]
pub(super) struct Sent {
    lines: u32,
    told: bool,
}

/// One line on its way to the log sink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The mod's id.
    pub mod_id: String,
    /// Never `Info`: a mod's chatter is `debug` at most, a failure of its own `warn` or `error`.
    pub level: log::Level,
    /// The text.
    pub text: String,
}

/// Whether a race logs mod lines unless told otherwise.
pub(super) fn default_on() -> bool {
    cfg!(debug_assertions) || std::env::var_os("OAG_MOD_LOG").is_some_and(|v| v == "1")
}

fn level(raw: u8) -> log::Level {
    match raw {
        1 => log::Level::Error,
        2 => log::Level::Warn,
        3 | 4 => log::Level::Debug,
        _ => log::Level::Trace,
    }
}

/// Turns one call's `log` into records for module `mod_id`, counting them against the race
/// cap. The first line past a cap, or the first the host dropped, adds one notice that says
/// so. With `on` false nothing is counted and nothing is returned.
pub(super) fn collect(sent: &mut Sent, mod_id: &str, on: bool, log: &Log, out: &mut Vec<Record>) {
    if !on {
        return;
    }
    let mut dropped = log.dropped > 0;
    for line in &log.lines {
        if sent.lines >= MAX_PER_RACE {
            dropped = true;
            continue;
        }
        sent.lines += 1;
        out.push(Record {
            mod_id: mod_id.to_string(),
            level: level(line.level),
            text: line.text.clone(),
        });
    }
    if dropped && !sent.told {
        sent.told = true;
        out.push(Record {
            mod_id: mod_id.to_string(),
            level: log::Level::Warn,
            text: format!(
                "log lines dropped: at most {} a tick and {MAX_PER_RACE} a race are kept",
                oag_modhost::MAX_LOG_LINES
            ),
        });
    }
}

/// Writes records to the logger, tagged with the mod's id.
pub(super) fn write(records: &[Record]) {
    for record in records {
        log::log!(
            target: "oag_raceplay::mod_log",
            record.level,
            "mod {}: {}",
            record.mod_id,
            record.text
        );
    }
}

impl super::Extensions {
    /// Turns mod log lines on or off for this race, whatever the build's default.
    pub fn set_logging(&mut self, on: bool) {
        self.on.logging = on;
    }

    /// The lines the last tick's modules emitted, tagged with their mod ids.
    #[must_use]
    pub fn emitted_log(&self) -> &[Record] {
        &self.on.emitted
    }
}
