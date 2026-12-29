//! What the track sends on its channels by itself (`[[channels.send]]`): by lap, or by the time
//! since GO (`docs/formats/track-file.md`, "Channels: events between a track and mods").

use serde::{Deserialize, Serialize};

use crate::{Error, Track};

/// The most rows a track may have. **Chosen.**
pub const MAX_SENDS: usize = 16;
/// The most values one row picks from. **Chosen.**
pub const MAX_VALUES: usize = 16;
/// The last lap a row may name. **Chosen.**
pub const MOST_LAPS: f32 = 999.0;
/// The most seconds after GO, and between two sends. **Chosen.**
pub const MOST_SECONDS: f32 = 3600.0;

/// One row: a channel, and when the race sends it.
#[derive(Debug, Clone, PartialEq)]
pub struct Send {
    /// One of [`Track::channels`].
    pub channel: String,
    pub on: On,
    /// How many laps have to be completed, a whole number from 1; for [`On::Go`] the seconds
    /// after GO, from 0.
    pub after: f32,
    /// Again every so many laps or seconds, from 1. `None` sends once (for [`On::CraftLap`] once
    /// for each craft).
    pub every: Option<f32>,
    /// The race picks one for each send, the same on every machine. Empty sends 1, as a trigger
    /// does.
    pub values: Vec<f32>,
}

/// What a row counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum On {
    /// The first craft to complete the lap.
    LeaderLap,
    /// Every craft that completes it.
    CraftLap,
    /// The race's clock.
    Go,
}

/// A `[[channels.send]]` row.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SendRow {
    channel: String,
    on: On,
    after: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    every: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    values: Vec<f64>,
    #[serde(flatten)]
    pub(crate) extra: std::collections::BTreeMap<String, toml::Value>,
}

impl SendRow {
    pub(crate) fn of(send: &Send) -> Self {
        Self {
            channel: send.channel.clone(),
            on: send.on,
            after: f64::from(send.after),
            every: send.every.map(f64::from),
            values: send.values.iter().copied().map(f64::from).collect(),
            extra: std::collections::BTreeMap::new(),
        }
    }

    pub(crate) fn read(self) -> Send {
        Send {
            channel: self.channel,
            on: self.on,
            after: self.after as f32,
            every: self.every.map(|every| every as f32),
            values: self.values.into_iter().map(|value| value as f32).collect(),
        }
    }
}

/// Refuses a row no race could follow, naming it and what to change.
pub(crate) fn check(track: &Track) -> Result<(), Error> {
    if track.sends.len() > MAX_SENDS {
        return Err(Error::Manifest(format!(
            "{} channels.send rows, and {MAX_SENDS} is the most",
            track.sends.len()
        )));
    }
    for (index, send) in track.sends.iter().enumerate() {
        let refuse = |why: String| {
            Err(Error::Manifest(format!(
                "channels.send row {} ({}): {why}",
                index + 1,
                send.channel
            )))
        };
        if !track.channels.contains(&send.channel) {
            return refuse("the channel is not in [channels] publishes".to_owned());
        }
        let (least, most, whole, unit) = match send.on {
            On::LeaderLap | On::CraftLap => (1.0, MOST_LAPS, true, "laps, a whole number"),
            On::Go => (0.0, MOST_SECONDS, false, "seconds"),
        };
        for (key, value, least) in [
            ("after", Some(send.after), least),
            ("every", send.every, 1.0),
        ] {
            if let Some(value) = value
                && (!(least..=most).contains(&value) || whole && value.fract() != 0.0)
            {
                return refuse(format!("{key} is {value}: write {least} to {most} {unit}"));
            }
        }
        if send.values.len() > MAX_VALUES {
            return refuse(format!(
                "{} values, and {MAX_VALUES} is the most",
                send.values.len()
            ));
        }
        if !send.values.iter().all(|value| value.is_finite()) {
            return refuse("a value is not a finite number".to_owned());
        }
    }
    Ok(())
}
