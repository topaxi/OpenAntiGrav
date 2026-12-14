//! The Rust guest SDK for OpenAntiGrav's simulation mods: write an [`Extension`],
//! name it in [`export!`], build for `wasm32-unknown-unknown`.
//!
//! ```ignore
//! #![cfg_attr(not(test), no_std)]
//! use oag_ext::{Extension, Observation, Reply};
//!
//! oag_ext::blob! {
//!     /// One countdown per grid slot.
//!     pub struct Curses { pub countdown: [u16; 8] }
//! }
//!
//! struct WallPenalty;
//!
//! impl Extension for WallPenalty {
//!     type State = Curses;
//!     fn tick(obs: &Observation<'_>, state: &mut Curses, reply: &mut Reply<'_>) {
//!         // ...
//!     }
//! }
//!
//! oag_ext::export!(WallPenalty);
//! ```
//!
//! Everything here is a typed view over ABI 1's I/O buffer, laid out once in
//! `oag-ext-abi` for the host and this crate alike: an [`Observation`] reads it and the
//! [`Track`] the host writes beside it, a
//! [`Reply`] writes commands that name a slot only through a [`Craft`] the observation
//! handed out, and the state is a [`blob!`] struct. The exports (`oag_abi`, `oag_io`,
//! `oag_track`, `oag_state_len`, `tick`) and the panic handler exist only when built for wasm32; the
//! same `tick` runs natively under the `test` feature's [`test::Race`].
#![cfg_attr(not(any(test, feature = "test")), no_std)]

mod blob;
pub mod lap;
mod line;
pub mod log;
mod look;
mod random;
mod reply;
#[cfg(any(test, feature = "test"))]
pub mod test;
mod track;

pub use blob::Blob;
pub use line::Line;
pub use look::{colour, icon};
#[doc(inline)]
pub use oag_ext_abi::track::{Kind, TRACK_LEN, prop_key};
#[doc(inline)]
pub use oag_ext_abi::{
    ABI_WORD, Aim, Anchor, BLAST_RADIUS_STEP, Colour, Command, Cue, Distance, Effect, Event,
    HudElement, HudPlace, IO_LEN, Icon, MAX_BLAST_POWER, MAX_BLAST_RADIUS, MAX_CRAFTS,
    MAX_EMITS_PER_TICK, MAX_HUD_EXTRA, MAX_HUD_ITEMS, MAX_HUD_SHAKE, MAX_HUD_TEXT, MAX_POINT_COORD,
    MAX_POINT_EFFECTS_PER_TICK, MAX_PROBE_RADIUS, MAX_SPEED_FACTOR, MAX_STATE_BYTES,
    MAX_STUN_SECONDS, MAX_THRUST_FACTOR, MAX_TRANSIT_TICKS, ModName, Pickup, Pose, RaceInfo,
    RaceMode, Rgba, SPEED_TO_KMH, Slot, SoundMode, TICKS_PER_SECOND, TRACK_SENDER, ViewUpdate,
    Warning, WarningIcon, WarningSide, Weapon, WeatherKind, channel_key,
};
pub use random::{chance, random, random_below, random_unit};
pub use reply::{Refused, Reply};
pub use track::{Entity, Track};

use oag_ext_abi::Sections;

/// A simulation mod: one call per race tick.
///
/// Two rules the buffer hides:
///
/// - **The instance is fresh every tick.** Nothing in the module's own memory survives
///   from one call to the next; only [`Extension::State`] does, which the host owns,
///   hashes, snapshots and rolls back with the race.
/// - **Events are one tick late.** What happened during tick `n` (a wall contact, a
///   fire press) reaches the call of tick `n + 1`; the commands a call sends act on the
///   tick it is called for.
pub trait Extension {
    /// What survives between ticks: a [`blob!`] struct. Its length is the module's
    /// `oag_state_len`; a manifest `state_bytes`, if written, must equal it.
    type State: Blob;

    /// One tick: read `obs`, update `state`, send commands through `reply`.
    fn tick(obs: &Observation<'_>, state: &mut Self::State, reply: &mut Reply<'_>);

    /// Whether the module runs in `race`, asked once before the race is built. Answer `false`
    /// and the module is not loaded for that race at all: no `tick`, no fuel, no state, no
    /// pickup kind, none of its HUD, sounds, effects or shaders, and the race is not modded on
    /// its account. The default runs in every race.
    ///
    /// Pure: it sees only `race`, in a fresh instance with the module's usual fuel; nothing it
    /// does is kept. A call that traps or runs out of fuel leaves the module out of the race
    /// too, so decide from the description alone.
    fn wants_race(race: &RaceInfo) -> bool {
        let _ = race;
        true
    }
}

/// One grid slot that holds a craft this tick. Only an [`Observation`] hands one out,
/// so a command taking a `&Craft` cannot name an empty slot. A view: each accessor
/// reads its field from the buffer, so a craft costs nothing until it is asked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Craft<'a> {
    slot: Slot,
    record: &'a [u8; oag_ext_abi::CRAFT_LEN],
    tracking: &'a [u8; oag_ext_abi::TRACKING_LEN],
    /// The craft section from `CRAFTS_AT` on, where the aiming matrix is.
    records: &'a [u8],
}

impl Craft<'_> {
    fn read(&self) -> oag_ext_abi::Craft {
        oag_ext_abi::Craft::decode(self.record)
    }

    /// Its grid slot.
    #[must_use]
    pub fn slot(&self) -> Slot {
        self.slot
    }

    /// A person flies it (else the AI).
    #[must_use]
    pub fn is_person(&self) -> bool {
        self.read().person
    }

    /// A person flying it holds the fire button this tick.
    #[must_use]
    pub fn fire_held(&self) -> bool {
        self.read().fire_held
    }

    /// Racing: past the start, not wrecked, not respawning.
    #[must_use]
    pub fn is_racing(&self) -> bool {
        self.read().racing
    }

    /// The craft's Shield is running: a weapon hit this tick is absorbed.
    #[must_use]
    pub fn is_shielded(&self) -> bool {
        self.read().shielded
    }

    /// The craft is in a `transit`: out of the world until its `transit-end`.
    #[must_use]
    pub fn in_transit(&self) -> bool {
        self.read().in_transit
    }

    /// The lap being driven, 1-based, saturating at 255.
    #[must_use]
    pub fn lap(&self) -> u8 {
        self.read().lap
    }

    /// The laps the race ends after; 0 when it has no target. The craft is on its final
    /// lap when `laps_target() > 0 && lap() == laps_target()`.
    #[must_use]
    pub fn laps_target(&self) -> u8 {
        self.read().laps_target
    }

    /// The energy pool.
    #[must_use]
    pub fn shield(&self) -> f32 {
        self.read().shield
    }

    /// The pool's maximum: the bound of a [`Reply::shield_delta`].
    #[must_use]
    pub fn shield_max(&self) -> f32 {
        self.read().shield_max
    }

    /// The body's speed, km/h.
    #[must_use]
    pub fn speed_kmh(&self) -> f32 {
        self.read().speed_kmh
    }

    /// The body's speed, track units a second: what a distance along the circuit
    /// ([`Self::progress`], a [`Distance`]) is flown at. Over
    /// [`TICKS_PER_SECOND`] it is the units a tick.
    #[must_use]
    pub fn speed(&self) -> f32 {
        self.speed_kmh() / oag_ext_abi::SPEED_TO_KMH
    }

    /// Its distance along the circuit from the start line, units, in `0..course_length`;
    /// `None` before its first course fix. A craft on the grid behind the line reads just
    /// under a lap, not a negative number ([`lap::gap`] gives the short way to a place).
    /// Divide by [`Observation::course_length`] for a share of the lap.
    #[must_use]
    pub fn progress(&self) -> Option<f32> {
        oag_ext_abi::Tracking::decode(self.tracking).progress
    }

    /// Its place in the field, 1-based, as the HUD shows it.
    #[must_use]
    pub fn place(&self) -> u8 {
        oag_ext_abi::Tracking::decode(self.tracking).place
    }

    /// Where the craft in `target` sits in this craft's own frame: how far ahead, to the right
    /// and above, quantised ([`Aim`]). Zero for itself and for a slot holding no craft (check
    /// [`Observation::craft`] first) and for a slot past the eight the matrix covers. Use
    /// [`Aim::in_cone`] for "in front within some range and roughly in sight".
    #[must_use]
    pub fn aim_at(&self, target: Slot) -> Aim {
        oag_ext_abi::read_aim(self.records, self.slot.index(), target.index())
    }

    fn pose(&self) -> Option<oag_ext_abi::Pose> {
        Sections::pose_record(self.records, self.slot).map(oag_ext_abi::Pose::decode)
    }

    /// Its world position, as the simulation holds it at the end of the tick the call follows.
    #[must_use]
    pub fn position(&self) -> [f32; 3] {
        self.pose().unwrap_or_default().position
    }

    /// Its heading: the unit vector along its forward axis.
    #[must_use]
    pub fn forward(&self) -> [f32; 3] {
        self.pose().unwrap_or_default().forward
    }

    /// Its up axis: a unit vector.
    #[must_use]
    pub fn up(&self) -> [f32; 3] {
        self.pose().unwrap_or_default().up
    }

    /// Its linear velocity, units a second. Its length over [`Self::speed`]'s is 1.
    #[must_use]
    pub fn velocity(&self) -> [f32; 3] {
        self.pose().unwrap_or_default().velocity
    }

    /// What it holds.
    #[must_use]
    pub fn pickup(&self) -> Pickup {
        self.read().pickup
    }
}

/// One tick's observation: the tick, the crafts on the grid, the events since the last
/// call. Nothing is decoded until asked for.
#[derive(Debug)]
pub struct Observation<'a> {
    head: &'a [u8],
    records: &'a [u8],
    active: u32,
    track: &'a [u8],
}

impl<'a> Observation<'a> {
    fn read(head: &'a [u8], records: &'a [u8], track: &'a [u8]) -> Self {
        Self {
            head,
            records,
            active: Sections::active(head),
            track,
        }
    }

    /// The race's track: its pads, its triggers and their properties. The same every
    /// tick of a race.
    #[must_use]
    pub fn track(&self) -> Track<'a> {
        Track::new(self.track)
    }

    /// The length of one lap, units; 0 when the race has no course.
    #[must_use]
    pub fn course_length(&self) -> f32 {
        Sections::course_length(self.head)
    }

    /// The title raced, as `title!("wipeout-hd")`'s key (the lowercased hyphenated name a
    /// manifest's `titles` uses); 0 when the host does not say.
    #[must_use]
    pub fn title(&self) -> u32 {
        Sections::title(self.records)
    }

    /// The player's `n`-th pick among the mod's own choice rows, as the index in that
    /// row's list (0 for the first value, for a row with none and past the fourth). What
    /// it may steer is the row's `scope`: a `sim` row's pick (the default) is simulation
    /// input, in the state hash and the LAN fingerprint; a `view` row's reads its default
    /// in the simulation call and the device's own pick only in the call whose outputs are
    /// drawn, so use a `view` row for what is drawn only.
    #[must_use]
    pub fn option(&self, n: usize) -> u8 {
        Sections::option(self.records, n)
    }

    /// The world tick.
    #[must_use]
    pub fn tick(&self) -> u64 {
        Sections::tick(self.head)
    }

    /// The craft in `slot`, if the slot holds one.
    #[must_use]
    pub fn craft(&self, slot: Slot) -> Option<Craft<'a>> {
        if self.active & slot.bit() == 0 {
            return None;
        }
        let record = Sections::craft_record(self.records, slot)?;
        let tracking = Sections::tracking_record(self.records, slot)?;
        Some(Craft {
            slot,
            record,
            tracking,
            records: self.records,
        })
    }

    /// Every slot holding a craft, in slot order.
    pub fn crafts(&self) -> impl Iterator<Item = Craft<'a>> + '_ {
        Slot::all().filter_map(|slot| self.craft(slot))
    }

    /// What happened since the last call, in engine order. A kind this SDK does not
    /// know is skipped.
    pub fn events(&self) -> impl Iterator<Item = Event> + '_ {
        (0..Sections::event_count(self.head))
            .filter_map(|i| Sections::event_record(self.head, i).and_then(Event::decode))
    }
}

/// One call of `E`'s tick over a whole I/O buffer: what the `tick` export runs. Returns
/// the export's status: 0, or 1 when the host's state length is not `E::State`'s
/// (the host faults the module on it).
#[doc(hidden)]
pub fn run<E: Extension>(io: &mut [u8; IO_LEN], track: &[u8]) -> u32 {
    let sections = Sections::split(io);
    let bytes = <E::State as Blob>::BYTES;
    if Sections::state_len(sections.head) != bytes {
        return 1;
    }
    let Some(blob) = sections.state.get_mut(..bytes) else {
        return 1;
    };
    let observation = Observation::read(sections.head, sections.crafts, track);
    let mut state = E::State::from_bytes(blob);
    let track = observation.track();
    let mut reply = Reply::new(sections.reply, track.speed_pads(), track.routes());
    E::tick(&observation, &mut state, &mut reply);
    state.to_bytes(blob);
    reply.finish();
    0
}

/// `E`'s answer to the race a whole I/O buffer describes: what the `oag_wants_race` export
/// returns. A buffer whose mode this SDK does not know is a race the module cannot judge, and
/// skipped.
#[doc(hidden)]
pub fn ask<E: Extension>(io: &[u8; IO_LEN]) -> u32 {
    match RaceInfo::read(io) {
        Some(race) if E::wants_race(&race) => oag_ext_abi::RUN,
        _ => oag_ext_abi::SKIP,
    }
}

/// The I/O buffer and the exports' bodies on wasm32.
#[cfg(target_arch = "wasm32")]
#[doc(hidden)]
#[allow(unsafe_code)]
pub mod wasm {
    use super::{Extension, IO_LEN, TRACK_LEN};

    static mut IO: [u8; IO_LEN] = [0; IO_LEN];
    static mut TRACK: [u8; TRACK_LEN] = [0; TRACK_LEN];

    /// `oag_io`: the buffer's address in linear memory.
    #[must_use]
    pub fn io_address() -> u32 {
        core::ptr::addr_of!(IO) as u32
    }

    /// `oag_track`: the track region's address in linear memory.
    #[must_use]
    pub fn track_address() -> u32 {
        core::ptr::addr_of!(TRACK) as u32
    }

    /// `oag_wants_race`.
    pub fn wants_race<E: Extension>() -> u32 {
        // SAFETY: as in `tick`: one thread, no other reference to `IO` during the call.
        let io = unsafe { &*core::ptr::addr_of!(IO) };
        super::ask::<E>(io)
    }

    /// `tick`.
    pub fn tick<E: Extension>() -> u32 {
        // SAFETY: wasm32 has one thread and these are the only references to `IO` and
        // `TRACK` made during a call; the host writes both only between calls.
        let io = unsafe { &mut *core::ptr::addr_of_mut!(IO) };
        let track = unsafe { &*core::ptr::addr_of!(TRACK) };
        super::run::<E>(io, track)
    }
}

/// Exports `E` as the module's extension: `oag_abi`, `oag_io`, `oag_track`, `oag_state_len`,
/// `oag_wants_race`, `tick` and the panic handler (`unreachable`, which the host turns into a fault),
/// all only on wasm32.
#[macro_export]
macro_rules! export {
    ($extension:ty) => {
        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        pub extern "C" fn oag_abi() -> u32 {
            $crate::ABI_WORD
        }

        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        pub extern "C" fn oag_io() -> u32 {
            $crate::wasm::io_address()
        }

        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        pub extern "C" fn oag_track() -> u32 {
            $crate::wasm::track_address()
        }

        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        pub extern "C" fn oag_state_len() -> u32 {
            <<$extension as $crate::Extension>::State as $crate::Blob>::BYTES as u32
        }

        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        pub extern "C" fn oag_wants_race() -> u32 {
            $crate::wasm::wants_race::<$extension>()
        }

        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        pub extern "C" fn tick() -> u32 {
            $crate::wasm::tick::<$extension>()
        }

        #[cfg(all(target_arch = "wasm32", not(test)))]
        #[panic_handler]
        fn panic(_: &::core::panic::PanicInfo<'_>) -> ! {
            ::core::arch::wasm32::unreachable()
        }
    };
}

#[cfg(test)]
mod tests;
