//! Running an [`Extension`] natively: `cargo test` in the mod's own crate, no wasm
//! toolchain. The observation goes through `oag-ext-abi`'s writer, the host's, and the
//! reply comes back through its decoder, so what a test sees is what the host would.

use std::marker::PhantomData;

use oag_ext_abi::{Command, Event, IO_LEN, MAX_CRAFTS, Slot};

/// A craft record as the host writes it, to put on a test grid.
#[doc(inline)]
pub use oag_ext_abi::Craft as CraftRecord;

use crate::{Blob, Extension};

thread_local! {
    /// The stream the running extension's draws come from, put here for the length of a
    /// [`Race::tick`].
    static STREAM: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

thread_local! {
    /// The lines the running extension wrote through `oag_ext::log`.
    static LOGGED: std::cell::RefCell<Vec<(u8, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(crate) fn record_log(level: u8, text: &str) {
    LOGGED.with(|lines| lines.borrow_mut().push((level, text.to_string())));
}

/// Takes the lines the extension has written through [`crate::log`] on this thread so far,
/// as `(level, text)` with the level numbered as the host's (1 error ... 5 trace).
#[must_use]
pub fn take_logged() -> Vec<(u8, String)> {
    LOGGED.with(|lines| std::mem::take(&mut *lines.borrow_mut()))
}

/// The next number of the stand-in stream (SplitMix64): what `oag_ext::random` reads under
/// a test. A test's numbers are its own, **not** the host's.
pub(crate) fn draw() -> u32 {
    STREAM.with(|state| {
        let mut z = state.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
        state.set(z);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    })
}

/// A track as a test puts it under a race: each entity's `(prop_key, value)` pairs,
/// every box the identity placement and empty. What the host writes for a track file
/// with those properties.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackRecord {
    /// The track's own properties.
    pub props: Vec<(u32, f32)>,
    /// One list per speed pad.
    pub speed_pads: Vec<Vec<(u32, f32)>>,
    /// One list per weapon pad.
    pub weapon_pads: Vec<Vec<(u32, f32)>>,
    /// One list per trigger.
    pub triggers: Vec<Vec<(u32, f32)>>,
    /// One list per spline path.
    pub paths: Vec<Vec<(u32, f32)>>,
    /// One list per route: the properties of the paths it drives, as the host merges
    /// them.
    pub routes: Vec<Vec<(u32, f32)>>,
}

impl TrackRecord {
    /// The region the host would write.
    ///
    /// # Panics
    ///
    /// If the track is over a cap of `oag_ext_abi::track`: the host would refuse it.
    #[must_use]
    pub fn region(&self) -> Vec<u8> {
        use oag_ext_abi::track::{Entity, IDENTITY, TRACK_LEN, write};
        fn entities(lists: &[Vec<(u32, f32)>]) -> Vec<Entity<'_>> {
            lists
                .iter()
                .map(|props| Entity {
                    to_world: IDENTITY,
                    min: [0.0; 3],
                    max: [0.0; 3],
                    props,
                })
                .collect()
        }
        let mut region = vec![0; TRACK_LEN];
        let used = write(
            &mut region,
            &self.props,
            &entities(&self.speed_pads),
            &entities(&self.weapon_pads),
            &entities(&self.triggers),
            &entities(&self.paths),
            &entities(&self.routes),
        )
        .unwrap_or_else(|e| panic!("the host would refuse this track: {e}"));
        region.truncate(used);
        region
    }
}

/// A race as one extension sees it: the crafts on the grid, the events queued for the
/// next call, and the state carried between calls.
#[derive(Debug)]
pub struct Race<E: Extension> {
    tick: u64,
    crafts: [Option<CraftRecord>; MAX_CRAFTS],
    tracking: [oag_ext_abi::Tracking; MAX_CRAFTS],
    course_length: f32,
    title: u32,
    options: [u8; oag_ext_abi::OPTIONS_LEN],
    aiming: oag_ext_abi::Aiming,
    pose: [oag_ext_abi::Pose; MAX_CRAFTS],
    events: Vec<Event>,
    state: Vec<u8>,
    track: Vec<u8>,
    stream: u64,
    extension: PhantomData<E>,
}

impl<E: Extension> Default for Race<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: Extension> Race<E> {
    /// An empty grid at tick 0, the state all zeros.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tick: 0,
            crafts: [None; MAX_CRAFTS],
            tracking: [oag_ext_abi::Tracking::default(); MAX_CRAFTS],
            course_length: 0.0,
            title: 0,
            options: [0; oag_ext_abi::OPTIONS_LEN],
            aiming: oag_ext_abi::Aiming::default(),
            pose: [oag_ext_abi::Pose::default(); MAX_CRAFTS],
            events: Vec::new(),
            state: vec![0; E::State::BYTES],
            track: Vec::new(),
            stream: 0,
            extension: PhantomData,
        }
    }

    /// Puts `craft` in `slot`.
    #[must_use]
    pub fn with_craft(mut self, slot: Slot, craft: CraftRecord) -> Self {
        self.crafts[slot.index()] = Some(craft);
        self
    }

    /// Sets the course's length and where `slot` runs on it: its distance along the lap
    /// (`None`: no fix yet) and its place.
    #[must_use]
    pub fn with_course(
        mut self,
        length: f32,
        slot: Slot,
        progress: Option<f32>,
        place: u8,
    ) -> Self {
        self.course_length = length;
        self.tracking[slot.index()] = oag_ext_abi::Tracking { progress, place };
        self
    }

    /// Puts `slot` at `progress` along the lap (`None`: no fix), its place and the course's
    /// length as they are: a craft flown on between two ticks of a test.
    pub fn set_progress(&mut self, slot: Slot, progress: Option<f32>) -> &mut Self {
        self.tracking[slot.index()].progress = progress;
        self
    }

    /// Sets where `target` sits in `observer`'s frame, in world units ahead, to the right and
    /// above: what [`Craft::aim_at`](crate::Craft::aim_at) reads.
    #[must_use]
    pub fn with_aim(
        mut self,
        observer: Slot,
        target: Slot,
        (forward, right, up): (f32, f32, f32),
    ) -> Self {
        self.aiming.set(
            observer.index(),
            target.index(),
            oag_ext_abi::Aim::from_offset(forward, right, up),
        );
        self
    }

    /// Sets `slot`'s body: what [`Craft::position`](crate::Craft::position), `forward`, `up` and
    /// `velocity` read.
    #[must_use]
    pub fn with_pose(mut self, slot: Slot, pose: oag_ext_abi::Pose) -> Self {
        self.pose[slot.index()] = pose;
        self
    }

    /// The player's picks the module reads with `Observation::option`.
    #[must_use]
    pub fn with_options(mut self, options: [u8; oag_ext_abi::OPTIONS_LEN]) -> Self {
        self.options = options;
        self
    }

    /// Races a title: `title` is `oag_ext::title!("wipeout-hd")`.
    #[must_use]
    pub fn with_title(mut self, title: u32) -> Self {
        self.title = title;
        self
    }

    /// Seeds the stream `random()` and its helpers draw from. The same seed gives the same
    /// numbers in a test; they are a stand-in for the host's per-module stream, not its
    /// values.
    #[must_use]
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.stream = seed;
        self
    }

    /// Races on `track`.
    #[must_use]
    pub fn with_track(mut self, track: &TrackRecord) -> Self {
        self.track = track.region();
        self
    }

    /// The craft in `slot`, to change between ticks; `None` empties the slot.
    pub fn craft_mut(&mut self, slot: Slot) -> &mut Option<CraftRecord> {
        &mut self.crafts[slot.index()]
    }

    /// Queues `event` for the next call.
    pub fn event(&mut self, event: Event) -> &mut Self {
        self.events.push(event);
        self
    }

    /// Queues for the next call what the host would deliver for `command`, an
    /// [`Command::Emit`] another extension's [`Race::tick`] returned, as sent by the mod
    /// whose id is `sender` (`channel!` of it). Any other command is ignored.
    pub fn hear(&mut self, sender: u32, command: &Command) -> &mut Self {
        if let Command::Emit {
            slot,
            channel,
            value,
        } = *command
        {
            self.events.push(Event::Mod {
                slot,
                from: sender,
                channel,
                value,
            });
        }
        self
    }

    /// The state as the last call left it.
    #[must_use]
    pub fn state(&self) -> E::State {
        E::State::from_bytes(&self.state)
    }

    /// Runs one call: the queued events, the grid, the carried state. Returns the
    /// commands as the host decodes them.
    ///
    /// # Panics
    ///
    /// If the tick's status is not 0 or a command is malformed: the host would fault
    /// the module on either.
    pub fn tick(&mut self) -> Vec<Command> {
        let mut io = Box::new([0_u8; IO_LEN]);
        let active = self
            .crafts
            .iter()
            .enumerate()
            .filter(|(_, craft)| craft.is_some())
            .fold(0_u32, |mask, (slot, _)| mask | 1 << slot);
        let records: Vec<CraftRecord> = self.crafts.iter().map(|c| c.unwrap_or_default()).collect();
        oag_ext_abi::write_observation(
            &mut io,
            self.tick,
            active,
            &self.events,
            &records,
            &oag_ext_abi::Course {
                length: self.course_length,
                tracking: &self.tracking,
                title: self.title,
                aiming: Some(&self.aiming),
                pose: &self.pose,
                options: self.options,
            },
            &self.state,
        );
        STREAM.with(|state| state.set(self.stream));
        let status = crate::run::<E>(&mut io, &self.track);
        self.stream = STREAM.with(std::cell::Cell::get);
        assert_eq!(status, 0, "the tick returned {status}");
        let at = oag_ext_abi::STATE_AT;
        let len = self.state.len();
        self.state.copy_from_slice(&io[at..at + len]);
        let count = oag_ext_abi::reply_count(&io).expect("a reply within MAX_COMMANDS");
        let commands = (0..count)
            .map(|i| {
                Command::decode_in(
                    &oag_ext_abi::command_record(&io, i),
                    oag_ext_abi::hud::pool(&io),
                )
                .unwrap_or_else(|e| panic!("command {i}: {e}"))
            })
            .collect();
        self.events.clear();
        self.tick += 1;
        commands
    }
}

/// What `E` answers when the host asks whether it runs in `race`: the description goes through
/// the host's writer and the export's body, as `oag_wants_race` would run it.
#[must_use]
pub fn wants_race<E: Extension>(race: &oag_ext_abi::RaceInfo) -> bool {
    let mut io = Box::new([0_u8; IO_LEN]);
    race.write(&mut io);
    match crate::ask::<E>(&io) {
        oag_ext_abi::RUN => true,
        oag_ext_abi::SKIP => false,
        other => panic!("oag_wants_race returned {other}"),
    }
}
