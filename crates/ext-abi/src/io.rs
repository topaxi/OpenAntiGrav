//! The buffer as a whole: writing a tick's observation into it (host side), and reading
//! the reply's records and splitting it into what a guest reads and writes (guest side).

use crate::{
    ABI, ABI_AT, ACTIVE_AT, COMMAND_LEN, COURSE_LENGTH_AT, CRAFT_LEN, CRAFTS_AT, Command, Course,
    Craft, EVENT_COUNT_AT, EVENT_LEN, EVENTS_AT, Event, IO_LEN, MAX_COMMANDS, MAX_CRAFTS,
    MAX_EVENTS, MAX_SLOTS, MAX_STATE_BYTES, Malformed, OPTIONS_AT, OPTIONS_LEN, POSE_AT, POSE_LEN,
    REPLY_AT, SLOTS_AT, STATE_AT, STATE_LEN_AT, Slot, TICK_AT, TITLE_AT, TRACKING_AT, TRACKING_LEN,
    get_u32, put_u32,
};

/// Writes one tick's observation into a whole buffer, the state blob included. Events
/// past [`MAX_EVENTS`] and crafts and tracking records past [`MAX_CRAFTS`] are left out.
pub fn write_observation(
    io: &mut [u8; IO_LEN],
    tick: u64,
    active: u32,
    events: &[Event],
    crafts: &[Craft],
    course: &Course<'_>,
    state: &[u8],
) {
    let events = &events[..events.len().min(MAX_EVENTS)];
    put_u32(io, ABI_AT, ABI);
    put_u32(io, COURSE_LENGTH_AT, course.length.to_bits());
    io[TICK_AT..TICK_AT + 8].copy_from_slice(&tick.to_le_bytes());
    put_u32(io, SLOTS_AT, MAX_SLOTS);
    put_u32(io, ACTIVE_AT, active);
    put_u32(io, EVENT_COUNT_AT, events.len() as u32);
    put_u32(io, STATE_LEN_AT, state.len() as u32);
    for (i, event) in events.iter().enumerate() {
        let at = EVENTS_AT + i * EVENT_LEN;
        io[at..at + EVENT_LEN].copy_from_slice(&event.encode());
    }
    io[STATE_AT..STATE_AT + state.len()].copy_from_slice(state);
    for (i, craft) in crafts.iter().take(MAX_CRAFTS).enumerate() {
        let at = CRAFTS_AT + i * CRAFT_LEN;
        io[at..at + CRAFT_LEN].copy_from_slice(&craft.encode());
    }
    for (i, tracking) in course.tracking.iter().take(MAX_CRAFTS).enumerate() {
        let at = TRACKING_AT + i * TRACKING_LEN;
        io[at..at + TRACKING_LEN].copy_from_slice(&tracking.encode());
    }
    for (i, pose) in course.pose.iter().take(MAX_CRAFTS).enumerate() {
        let at = POSE_AT + i * POSE_LEN;
        io[at..at + POSE_LEN].copy_from_slice(&pose.encode());
    }
    put_u32(io, TITLE_AT, course.title);
    if let Some(aiming) = course.aiming {
        aiming.write(io);
    }
    io[OPTIONS_AT..OPTIONS_AT + OPTIONS_LEN].copy_from_slice(&course.options);
}

/// The reply's command count.
///
/// # Errors
///
/// [`Malformed::TooMany`] past [`MAX_COMMANDS`].
pub fn reply_count(io: &[u8; IO_LEN]) -> Result<usize, Malformed> {
    let count = get_u32(io, REPLY_AT);
    if count as usize > MAX_COMMANDS {
        return Err(Malformed::TooMany(count));
    }
    Ok(count as usize)
}

/// The reply's `index`-th command record, `index` below [`MAX_COMMANDS`].
#[must_use]
pub fn command_record(io: &[u8; IO_LEN], index: usize) -> [u8; COMMAND_LEN] {
    let at = REPLY_AT + 4 + index * COMMAND_LEN;
    let mut record = [0; COMMAND_LEN];
    record.copy_from_slice(&io[at..at + COMMAND_LEN]);
    record
}

/// A tick's buffer split into what a guest reads and what it writes, for the guest
/// side: the header and events, the state blob, the reply, the craft records.
#[derive(Debug)]
pub struct Sections<'a> {
    /// Everything before the state blob: the header and the events.
    pub head: &'a [u8],
    /// The state blob's whole area, [`MAX_STATE_BYTES`] long.
    pub state: &'a mut [u8],
    /// The reply: the count, then the command records.
    pub reply: &'a mut [u8],
    /// The craft records.
    pub crafts: &'a [u8],
}

impl<'a> Sections<'a> {
    /// Splits a whole buffer.
    #[must_use]
    pub fn split(io: &'a mut [u8; IO_LEN]) -> Self {
        let (head, rest) = io.split_at_mut(STATE_AT);
        let (state, rest) = rest.split_at_mut(MAX_STATE_BYTES);
        let (reply, crafts) = rest.split_at_mut(CRAFTS_AT - REPLY_AT);
        Self {
            head,
            state,
            reply,
            crafts,
        }
    }

    /// The world tick.
    #[must_use]
    pub fn tick(head: &[u8]) -> u64 {
        u64::from(get_u32(head, TICK_AT)) | (u64::from(get_u32(head, TICK_AT + 4)) << 32)
    }

    /// The active mask.
    #[must_use]
    pub fn active(head: &[u8]) -> u32 {
        get_u32(head, ACTIVE_AT)
    }

    /// The state blob's length as the host wrote it.
    #[must_use]
    pub fn state_len(head: &[u8]) -> usize {
        get_u32(head, STATE_LEN_AT) as usize
    }

    /// The events written, at most [`MAX_EVENTS`].
    #[must_use]
    pub fn event_count(head: &[u8]) -> usize {
        (get_u32(head, EVENT_COUNT_AT) as usize).min(MAX_EVENTS)
    }

    /// The `index`-th event record.
    #[must_use]
    pub fn event_record(head: &[u8], index: usize) -> Option<&[u8; EVENT_LEN]> {
        let at = EVENTS_AT + index * EVENT_LEN;
        head.get(at..at + EVENT_LEN)?.try_into().ok()
    }

    /// The course length, units; 0 when the race has no course.
    #[must_use]
    pub fn course_length(head: &[u8]) -> f32 {
        f32::from_bits(get_u32(head, COURSE_LENGTH_AT))
    }

    /// The slot's tracking record; `crafts` is [`Self::crafts`], which starts at
    /// [`CRAFTS_AT`].
    #[must_use]
    pub fn tracking_record(crafts: &[u8], slot: Slot) -> Option<&[u8; TRACKING_LEN]> {
        let at = (TRACKING_AT - CRAFTS_AT) + slot.index() * TRACKING_LEN;
        crafts.get(at..at + TRACKING_LEN)?.try_into().ok()
    }

    /// The module's `n`-th option ([`OPTIONS_AT`]); `crafts` is [`Self::crafts`], which
    /// starts at [`CRAFTS_AT`]. 0 past [`OPTIONS_LEN`].
    #[must_use]
    pub fn option(crafts: &[u8], n: usize) -> u8 {
        if n >= OPTIONS_LEN {
            return 0;
        }
        crafts.get(OPTIONS_AT - CRAFTS_AT + n).copied().unwrap_or(0)
    }

    /// The title's key; `crafts` is [`Self::crafts`], which starts at [`CRAFTS_AT`].
    #[must_use]
    pub fn title(crafts: &[u8]) -> u32 {
        get_u32(crafts, TITLE_AT - CRAFTS_AT)
    }

    /// The slot's pose record.
    #[must_use]
    pub fn pose_record(crafts: &[u8], slot: Slot) -> Option<&[u8; POSE_LEN]> {
        let at = (POSE_AT - CRAFTS_AT) + slot.index() * POSE_LEN;
        crafts.get(at..at + POSE_LEN)?.try_into().ok()
    }

    /// The slot's craft record.
    #[must_use]
    pub fn craft_record(crafts: &[u8], slot: Slot) -> Option<&[u8; CRAFT_LEN]> {
        let at = slot.index() * CRAFT_LEN;
        crafts.get(at..at + CRAFT_LEN)?.try_into().ok()
    }

    /// Writes the `index`-th command record of a reply section.
    pub fn put_command(reply: &mut [u8], index: usize, command: &Command) {
        let at = 4 + index * COMMAND_LEN;
        if let Some(slot) = reply.get_mut(at..at + COMMAND_LEN) {
            slot.copy_from_slice(&command.encode());
        }
    }

    /// Writes a reply section's count.
    pub fn put_count(reply: &mut [u8], count: usize) {
        put_u32(reply, 0, count as u32);
    }
}
