//! The predicting side: a client racing ahead of the server and correcting itself.
//!
//! [ADR-0069](../../../docs/architecture/adr/0069-remote-craft-are-predicted-in-one-timeline-and-corrected-on-a-threshold.md)'s
//! shape, built:
//!
//! - **One present timeline.** The race the player sees runs ahead of the server:
//!   the own craft on this machine's real input, every other person's craft on the
//!   last input the server confirmed for them (held, so no new press or release).
//! - **A confirmed timeline beside it.** The server sends the inputs it applied
//!   and the state hash it reached ([`crate::wire`]); the client applies the same
//!   inputs to its copy of the server's state and checks the hash on every tick.
//!   The copy is the client's own deterministic re-run, so it costs no state on the
//!   wire, and a hash that disagrees is a determinism bug or different content
//!   ([`Stats::hash_mismatches`]), never a misprediction.
//! - **Correct on a threshold.** When a confirmed tick arrives, the craft as the
//!   client predicted them at that tick are compared with the confirmed ones; if any
//!   is further than [`THRESHOLD`] away, the present is rebuilt from the confirmed
//!   state by replaying the ticks since (`Race::reconcile_observed`), and a remote
//!   person's craft glides onto the result in the picture only (`Race::reconcile`'s
//!   smoothing). Under the threshold nothing is replayed.
//!
//! **A mixed room** seats another title of the family, whose copy of the circuit parts from the
//! server's within a tick. There the server sends the race's state with each record: the
//! confirmed timeline runs the same inputs, stops only at a tick whose state is here, and
//! takes that state, so where it stops it is the server's bit for bit and there is no hash to
//! check. Everything after that, the threshold included, is as above
//! (`docs/architecture/adr/0130-a-mixed-room-sends-the-servers-state.md`).
//!
//! The two timelines share one `Race`: the confirmed state is swapped in, stepped
//! with `Race::tick_sim_only` and swapped out again, so keeping it costs the ticks
//! themselves and no copy of the state.
//!
//! # Chosen, not measured
//!
//! - [`THRESHOLD`]: 1 world unit, ADR-0069's figure.
//! - [`LEAD_TARGET`], [`LEAD_LOW`], [`LEAD_HIGH`], [`ADJUST_COOLDOWN`]: how far ahead
//!   of the server the client keeps its input, and how it steers there (one extra
//!   or one skipped tick at a time; `steering` for a client that fell behind).
//! - [`MAX_WINDOW`]: how far the present may run ahead of the last confirmed tick
//!   before the client stops and waits (a stalled link). The host counts on it too.
//! - [`INPUT_REDUNDANCY`]: how many of its newest inputs each datagram repeats.

use crate::sentences;
use std::collections::{BTreeMap, VecDeque};

use oag_core::math::Vec3;
use oag_gameplay::input::{Button, Input};
use oag_gameplay::{InputSnapshot, MAX_SHIPS, PlayerInputs};
use oag_raceplay::{Race, RaceSim};

use web_time::{Duration, Instant};

mod silence;
mod states;
mod steering;
pub use silence::{RoomWord, SILENT_AFTER};
use steering::{Speed, Steering};

use crate::host::MAX_WINDOW;
use crate::link::Link;
use crate::stats::PathStats;
use crate::weapon_sync;
use crate::wire::board::Board;
use crate::wire::{Confirmed, Control, Datagram, Held, PROTOCOL, Pick, RaceParams, TickRecord};

/// A craft further than this from where the server has it forces a correction.
/// World units; a craft is about 13 long. Chosen, not measured (ADR-0069).
pub const THRESHOLD: f32 = 1.0;

/// A correction moved the client's own craft when it moved it more than this many world
/// units (a hundredth of a craft's width): below it is float noise from the replay.
pub const OWN_MOVED: f32 = 0.05;

/// The lead the client steers toward: ticks of its input the server holds beyond
/// the tick it is about to run. Chosen.
pub const LEAD_TARGET: i16 = 2;
/// Below this the client runs an extra tick. Chosen.
pub const LEAD_LOW: i16 = 1;
/// Above this the client skips a tick. Chosen.
pub const LEAD_HIGH: i16 = 5;
/// Ticks between two adjustments, so a report the round trip has made stale is
/// not acted on twice. Chosen: 200 ms.
pub const ADJUST_COOLDOWN: u32 = 12;
/// Inputs per datagram: this tick's and the seven before. Chosen.
pub const INPUT_REDUNDANCY: usize = 8;
/// How long a gap stays open before it is asked for again: the host ignores a request within
/// [`crate::host::RESEND_INTERVAL`] of the last one it answered. Chosen: twice that.
const RESEND_AGAIN: Duration = Duration::from_secs(2);

/// The room takes only titles that hold a family's content, and somebody in it lacks it: the
/// refusal a player reads in their own language.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("refused: this race takes only titles with the content of {family:?}")]
pub struct LacksContent {
    /// The family (`oag_title::cross_play::CrossPlay::family`).
    pub family: String,
}

/// What the server told this client when it was seated.
#[derive(Debug, Clone, PartialEq)]
pub struct Welcome {
    /// The grid slot this client flies.
    pub seat: usize,
    /// The race to load.
    pub params: RaceParams,
    /// The tick-0 hash to reproduce.
    pub fingerprint: u64,
    /// The server's `RaceSim::circuit_hash`.
    pub circuit: u64,
    /// The server's `RaceSim::rules_hash`, reproduced instead where the circuits differ.
    pub rules: u64,
}

/// Where the client is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Hello sent, no welcome yet.
    Joining,
    /// Welcomed; loading the race.
    Loading,
    /// Loaded and ready; waiting for the start.
    Ready,
    /// The clock is running.
    Racing,
    /// A new link has said hello to a race already running; waiting for the welcome and the
    /// start ([`Client::reconnect`]).
    Reconnecting,
    /// The link closed under a race the server has not ended, and why: the seat may still be
    /// held for this client, so [`crate::redial::Redial`] dials again. The race stands still.
    Lost(String),
    /// Over, and why.
    Over(String),
}

/// Counts since [`Client::take_stats`] was last asked, for a log line a second.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stats {
    /// Ticks predicted (the present advanced).
    pub predicted: u32,
    /// Ticks confirmed (the server's state advanced here).
    pub confirmed: u32,
    /// Confirmed ticks whose hash matched the server's.
    pub hash_matches: u32,
    /// Confirmed ticks whose hash did not. Always a bug or different content.
    pub hash_mismatches: u32,
    /// States of the server's taken, in a mixed room; one that cannot be taken counts as a
    /// mismatch.
    pub states_adopted: u32,
    /// Corrections made (the threshold crossed).
    pub corrections: u32,
    /// Ticks replayed by those corrections.
    pub replayed: u32,
    /// The largest distance a correction moved a craft, in world units.
    pub largest_pop: f32,
    /// The largest prediction error seen at a confirmed tick, corrected or not.
    pub largest_error: f32,
    /// The prediction error (the farthest any craft was from the server's) summed over
    /// [`Self::error_count`] confirmed ticks: the mean the largest hides.
    pub error_sum: f32,
    /// See [`Self::error_sum`].
    pub error_count: u32,
    /// The greatest distance a correction moved this client's own craft, the one its camera
    /// follows.
    pub own_pop_max: f32,
    /// Corrections that moved this client's own craft by more than [`OWN_MOVED`].
    pub own_moved: u32,
    /// Steps the client waited because the present was [`MAX_WINDOW`] ahead.
    pub stalls: u32,
    /// Extra ticks run and ticks skipped to steer the lead.
    pub sped_up: u32,
    /// See [`Self::sped_up`].
    pub slowed_down: u32,
    /// The lead the server last reported.
    pub lead: i16,
    /// Weapon sounds a correction started late, because its replay was where they first showed.
    pub late_cues: u32,
    /// Blasts a correction started late, at their age.
    pub late_blasts: u32,
    /// The greatest age, in ticks, of anything started late.
    pub late_oldest: u32,
    /// Present tick less confirmed tick, at the last step.
    pub window: u32,
    /// Datagrams lost in a row past the redundancy, recovered by a resend.
    pub resends: u32,
    /// Milliseconds from sending a tick's input to that tick coming back confirmed,
    /// summed over [`Self::confirm_count`] ticks. The round trip plus the server's
    /// input buffer.
    pub confirm_sum_ms: f32,
    /// See [`Self::confirm_sum_ms`].
    pub confirm_count: u32,
    /// The change between consecutive confirm times, summed over
    /// [`Self::jitter_count`] pairs.
    pub jitter_sum_ms: f32,
    /// See [`Self::jitter_sum_ms`].
    pub jitter_count: u32,
    /// Confirmed ticks whose weapon digest differed from what was predicted
    /// (`weapon_sync::digest`), whether or not a correction followed.
    pub weapon_mismatches: u32,
    /// Corrections made for a weapon difference alone, the craft within the threshold.
    pub weapon_corrections: u32,
    /// Shots a correction put into the present that it did not have: a missile popping
    /// into view.
    pub shots_appeared: u32,
    /// Shots a correction took out of the present: a missile undone.
    pub shots_vanished: u32,
    /// Shots the present held for the first time at the end of a step, whoever fired them.
    pub first_seen: u32,
    /// The greatest age in ticks of a shot when the present first held it: how far into its
    /// flight a shot is when the player first sees it. Bounded by [`FIRST_SEEN_CAP`].
    pub first_seen_latest: u32,
    /// Shots the present held, lost and holds again: a prediction ended one the server still
    /// has (a mine tripped, a rocket landed on the guessed timeline only) and a correction
    /// put it back.
    pub restored: u32,
    /// The most ticks a restored shot was missing from the present.
    pub restored_gap_max: u32,
    /// Corrections that took shield off this client's own craft: a dodge undone.
    pub own_hit_added: u32,
    /// Corrections that gave shield back to it: a predicted hit undone.
    pub own_hit_removed: u32,
}

/// One person's connection to a server, and the two timelines.
pub struct Client {
    link: Box<dyn Link>,
    phase: Phase,
    silence: silence::Silence,
    welcome: Option<Welcome>,
    /// This machine's copy of the circuit differs from the server's, so it takes the
    /// server's states ([`Self::follows`]).
    other_circuit: bool,
    room: Option<crate::wire::online::Snapshot>,
    /// The confirmed state, `None` while it is swapped into the race.
    confirmed: Option<RaceSim>,
    /// The world tick the confirmed state is at.
    confirmed_tick: u32,
    /// The server's final board, once its `End` carried one.
    final_board: Option<Board>,
    confirmed_edges: Vec<Input>,
    pending: BTreeMap<u32, TickRecord>,
    /// The server's states, in a mixed room.
    states: states::States,
    /// This machine's inputs from the confirmed tick on: (tick, wire, as applied).
    own: VecDeque<(u32, Held, InputSnapshot)>,
    own_edges: Input,
    /// Where every craft was predicted to be after each tick, and the digest of its weapon state
    /// (`weapon_sync::digest`): (world tick, poses, digest).
    predicted: VecDeque<(u32, [Vec3; MAX_SHIPS], u64)>,
    /// Each person's last confirmed input, what their craft is predicted on.
    remote_last: Vec<Held>,
    lead: Option<i16>,
    /// The lead reported with the newest record and the tick after that record, not yet acted on.
    reported: Option<(i16, u32)>,
    steering: Steering,
    /// The gap last asked for and when.
    resend_asked: Option<(u32, Instant)>,
    bot: Option<oag_ai::Driver>,
    /// Whether the end state has been set from the confirmed one ([`Self::step`]).
    settled: bool,
    /// The newest confirmed tick's retired seats, applied to the present too: the game asks
    /// the present whether the race is finished, and a leaver's craft must not hold that open.
    retired: u8,
    /// Whether the results board has been taken from the confirmed state.
    board_confirmed: bool,
    stats: Stats,
    /// When each own input still awaiting its confirmation was sent: (tick, time).
    sent_at: VecDeque<(u32, Instant)>,
    /// The last confirm time, for the jitter.
    last_confirm_ms: Option<f32>,
    /// Whether a weapon difference alone corrects the present ([`Self::set_weapon_trigger`]).
    weapon_trigger: bool,
    /// Ticks the bot has held its current pickup ([`Self::bot_input`]).
    bot_held_for: u32,
    /// The hand the bot's stick goes through (`--net-bot-hand`), when it has one.
    bot_hand: Option<oag_raceplay::hand::Hand>,
    /// The shots the present has held: what [`Stats::first_seen_latest`] and
    /// [`Stats::restored`] are measured against.
    shown: Vec<Sighted>,
    /// The shots the confirmed state has held: where a shot's age at first sight is read,
    /// the tick the server fired it on.
    fired: Vec<Sighted>,
    /// The watch on a player host ([`Self::guard`]).
    #[cfg(not(target_arch = "wasm32"))]
    watch: Option<crate::fair::Watch>,
}

/// The most ticks into its flight a shot can be when the present first holds it: the widest
/// the present runs ahead of the confirmed state ([`MAX_WINDOW`]), the confirmed tick the shot
/// was fired in, and the two ticks a step may predict after its correction
/// (`docs/networking/README.md`, "A shot's first appearance").
pub const FIRST_SEEN_CAP: u32 = MAX_WINDOW + 3;

/// A shot one of the two timelines has held.
#[derive(Debug, Clone, Copy)]
struct Sighted {
    shot: weapon_sync::Shot,
    /// The tick the timeline first held it at.
    first: u32,
    /// The tick the timeline last held it at.
    last: u32,
}

/// Ticks a shot a timeline no longer holds is remembered: longer than any correction leaves
/// one missing, so a shot put back is never counted as first seen.
const HELD_KEPT_TICKS: u32 = 600;

/// Ticks a bot holds a pickup before it fires it. Chosen, not measured.
const BOT_FIRE_AFTER: u32 = 20;

fn positions(sim: &RaceSim) -> [Vec3; MAX_SHIPS] {
    std::array::from_fn(|slot| sim.world.ships[slot].physics.body.position)
}

/// A held input as a prediction applies it: held since before, no new edges.
fn held_on(held: Held) -> InputSnapshot {
    let mut edges = Input::new();
    edges.begin_frame(held.buttons);
    held.snapshot(&mut edges)
}

impl Client {
    /// Says hello on `link`, as `name`.
    pub fn connect(link: Box<dyn Link>, name: &str) -> Self {
        Self::connect_as(link, name, "")
    }

    /// Says hello on `link`, as `name`, asking to fly `pick` (no team: the host's choice).
    pub fn connect_as<'a>(link: Box<dyn Link>, name: &str, pick: impl Into<Pick<'a>>) -> Self {
        Self::connect_seat(link, name, pick, "")
    }

    /// Says hello on `link` with the seat `token` a lobby handed this person, which seats
    /// it where the lobby put it whatever order the race's clients arrive in.
    pub fn connect_seat<'a>(
        mut link: Box<dyn Link>,
        name: &str,
        pick: impl Into<Pick<'a>>,
        token: &str,
    ) -> Self {
        let pick = pick.into();
        link.send_control(&Control::Hello {
            protocol: PROTOCOL,
            name: name.to_string(),
            team: pick.team.to_string(),
            livery: pick.livery.to_string(),
            title: pick.title.to_string(),
            family: pick.family.to_string(),
            token: token.to_string(),
            flies: pick.flies.to_vec(),
            chooses: pick.chooses,
        });
        Self {
            link,
            phase: Phase::Joining,
            silence: Default::default(),
            welcome: None,
            other_circuit: false,
            room: None,
            confirmed: None,
            confirmed_tick: 0,
            final_board: None,
            confirmed_edges: Vec::new(),
            pending: BTreeMap::new(),
            states: states::States::default(),
            own: VecDeque::new(),
            own_edges: Input::new(),
            predicted: VecDeque::new(),
            remote_last: Vec::new(),
            lead: None,
            reported: None,
            steering: Steering::default(),
            resend_asked: None,
            bot: None,
            board_confirmed: false,
            retired: 0,
            settled: false,
            stats: Stats::default(),
            sent_at: VecDeque::new(),
            last_confirm_ms: None,
            weapon_trigger: true,
            bot_held_for: 0,
            bot_hand: None,
            shown: Vec::new(),
            fired: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            watch: None,
        }
    }

    /// Holds the host to the race the lobby issued (`params`, `crate::fair::params_hash`), to
    /// the checkpoints a player host signs with `host_key` (all zero for a server), and signs
    /// this client's inputs with `signer` in a player-hosted race
    /// (`docs/architecture/adr/0092-a-player-hosted-race-is-a-room-whose-owner-runs-the-race-host.md`,
    /// "The anti-cheat path"). Call before the welcome.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn guard(
        &mut self,
        params: [u8; 32],
        host_key: [u8; 32],
        signer: Option<std::sync::Arc<crate::online::hostkey::PlayerKey>>,
    ) {
        self.watch = Some(crate::fair::Watch::new(params, host_key, signer));
    }

    /// The case against the host for the lobby, once this client has one; once only.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn take_report(&mut self) -> Option<crate::fair::Proof> {
        self.watch.as_mut()?.take_report()
    }

    /// Makes this client lie to the lobby (tests only): from `tick` on, it claims the first
    /// input of its own that is not a repeat was forged, though it sent it.
    #[cfg(all(feature = "test-cheats", not(target_arch = "wasm32")))]
    pub fn lie_from(&mut self, tick: u32) {
        if let Some(watch) = &mut self.watch {
            watch.lie_from(tick);
        }
    }

    /// What the watch on the host has seen ([`Self::guard`]).
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn watch_stats(&self) -> crate::fair::WatchStats {
        self.watch
            .as_ref()
            .map(crate::fair::Watch::stats)
            .unwrap_or_default()
    }

    /// Takes the seat back on a new `link` after the old one closed: says hello with the seat
    /// `token`, keeps the confirmed state and the race, and asks the server for the ticks it
    /// lacks. The server hands the craft back through the Autopilot countdown at a tick of
    /// its choosing and both ends reach the same hash there (`docs/networking/server-roadmap.md`,
    /// "V1: survive the network"). The race itself is the caller's to keep: a client whose
    /// process restarted builds a fresh one and calls [`Self::connect_seat`] instead.
    pub fn reconnect(&mut self, mut link: Box<dyn Link>, name: &str, team: &str, token: &str) {
        link.send_control(&Control::Hello {
            protocol: PROTOCOL,
            name: name.to_string(),
            team: team.to_string(),
            // A reseat keeps the race's params, so there is nothing left to pick.
            livery: String::new(),
            title: String::new(),
            family: String::new(),
            token: token.to_string(),
            flies: Vec::new(),
            chooses: false,
        });
        self.link = link;
        self.phase = Phase::Reconnecting;
        self.settled = false;
        self.resend_asked = None;
        self.lead = None;
        self.reported = None;
        self.sent_at.clear();
    }

    /// Whether a difference in weapon state alone corrects the present, with every craft within
    /// the threshold. On by default; off reproduces the position-only trigger, which is the
    /// baseline ADR-0071 measures against.
    pub fn set_weapon_trigger(&mut self, on: bool) {
        self.weapon_trigger = on;
    }

    /// Where the client is.
    #[must_use]
    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// The welcome, once it has come.
    #[must_use]
    pub fn welcome(&self) -> Option<&Welcome> {
        self.welcome.as_ref()
    }

    /// The LAN lobby's room as it was last told, `None` from any other host.
    #[must_use]
    pub fn room(&self) -> Option<&crate::wire::online::Snapshot> {
        self.room.as_ref()
    }

    /// Tells a LAN lobby this person's pick, ready or taken back.
    pub fn pick<'a>(&mut self, pick: impl Into<Pick<'a>>, ready: bool) {
        let pick = pick.into();
        self.link.send_lobby(&crate::wire::online::Message::Ready {
            team: pick.team.to_string(),
            livery: pick.livery.to_string(),
            ready,
            assist: 0,
        });
    }

    /// Reads the link until the welcome arrives. `Err` for a refusal or a closed
    /// link; `Ok(None)` while waiting.
    ///
    /// # Errors
    ///
    /// The server refused, or the link closed.
    pub fn poll_welcome(&mut self) -> anyhow::Result<Option<Welcome>> {
        while let Some(bytes) = self.link.recv_reliable() {
            // A LAN lobby's room, told in the online lobby's words (their tags are apart).
            if let Ok(crate::wire::online::Message::Room(room)) =
                crate::wire::online::Message::decode(&bytes)
            {
                self.room = Some(room);
                continue;
            }
            match Control::decode(&bytes)? {
                Control::Welcome {
                    seat,
                    params,
                    fingerprint,
                    circuit,
                    rules,
                } => {
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(Err(reason)) = self
                        .watch
                        .as_mut()
                        .map(|watch| watch.check_welcome(&params))
                    {
                        log::warn!("net: {reason}");
                        self.link.send_control(&Control::End {
                            reason: reason.clone(),
                            board: Board::default(),
                        });
                        return Err(anyhow::anyhow!(reason));
                    }
                    let welcome = Welcome {
                        seat: usize::from(seat),
                        params,
                        fingerprint,
                        circuit,
                        rules,
                    };
                    self.welcome = Some(welcome.clone());
                    self.phase = Phase::Loading;
                    return Ok(Some(welcome));
                }
                Control::Reject { reason } => {
                    return Err(anyhow::anyhow!(sentences::refused(reason)));
                }
                Control::LacksContent { family } => return Err(LacksContent { family }.into()),
                other => log::warn!("net: unexpected before the welcome: {other:?}"),
            }
        }
        if let Some(why) = self.link.closed() {
            return Err(anyhow::anyhow!("{}: {why}", crate::ended::LINK_CLOSED));
        }
        Ok(None)
    }

    /// Hands over the loaded race: checks its tick-0 state against the server's,
    /// marks this machine's seat on it, and tells the server it is ready.
    ///
    /// # Errors
    ///
    /// No welcome yet, or the race starts in a different state from the server's
    /// (different content or options), which is refused here rather than raced.
    pub fn ready(&mut self, race: &mut Race) -> anyhow::Result<()> {
        let welcome = self
            .welcome
            .clone()
            .ok_or_else(|| anyhow::anyhow!("ready before the welcome"))?;
        // A mixed room adopts the server's state whatever the circuits say.
        // A follower reports nothing, so a player host is followed only to a copy a release has.
        self.other_circuit = !crate::race::mixed(&welcome.params)
            && race.core.sim.circuit_hash() != welcome.circuit
            && (!self.player_hosted()
                || crate::race::known_circuit(&welcome.params, welcome.circuit));
        let (ours, theirs) = if self.other_circuit {
            (race.core.sim.rules_hash(), welcome.rules)
        } else {
            (
                crate::race::fingerprint(race, &welcome.params),
                welcome.fingerprint,
            )
        };
        let refusal = if self.other_circuit && !welcome.params.mods.is_empty() {
            // The sent state carries none of a module's own.
            Some(self.other_pressing().to_string())
        } else {
            (ours != theirs).then(|| {
                format!(
                    "this race starts at state {ours:#018x} and the server's at {theirs:#018x}: \
                     different content or options"
                )
            })
        };
        if let Some(reason) = refusal {
            self.link.send_control(&Control::End {
                reason: reason.clone(),
                board: Board::default(),
            });
            return Err(anyhow::anyhow!(reason));
        }
        if self.other_circuit {
            log::info!(
                "net: this copy of the circuit differs from the server's: following its state"
            );
        }
        // The first tick would learn the plans, and the server races on meanwhile: here the others
        // still wait for this machine. The host does the same (`Host::new`).
        race.core.ensure_speed_plans();
        let people = usize::from(welcome.params.people);
        race.set_seat(Some(welcome.seat));
        race.set_correction_every_craft(self.other_circuit);
        self.confirmed = Some(race.snapshot_sim());
        self.confirmed_tick = u32::try_from(race.core.sim.world.tick).unwrap_or(0);
        self.confirmed_edges = vec![Input::new(); people];
        self.remote_last = vec![Held::default(); people];
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(watch) = &mut self.watch {
            watch.start(welcome.seat, welcome.fingerprint, welcome.circuit);
        }
        self.link.send_control(&Control::Ready {
            fingerprint: ours,
            follows: self.other_circuit,
        });
        self.phase = Phase::Ready;
        Ok(())
    }

    /// Reads the link: the start, confirmed ticks, resends, the end.
    pub fn poll(&mut self) {
        self.poll_at(Instant::now());
    }

    /// Whether the running race has heard nothing for [`SILENT_AFTER`], as of the last read.
    #[must_use]
    pub fn silent(&self) -> bool {
        self.silence.silent()
    }

    /// How long the running race had heard nothing at the last read; zero when it is not
    /// running.
    #[must_use]
    pub fn quiet(&self) -> std::time::Duration {
        self.silence.quiet()
    }

    /// Treats the link as lost for `why`, to be redialled: the host of a silent link retires
    /// its seat and keeps quiet about it, so that the seat can be taken back.
    pub fn lose(&mut self, why: &str) {
        self.phase = Phase::Lost(why.to_string());
    }

    fn poll_at(&mut self, now: Instant) {
        let mut heard = false;
        while let Some(message) = self.link.recv_control() {
            heard = true;
            match message {
                Ok(Control::Start { lead_ticks }) => {
                    log::info!("net: the race starts (server lead {lead_ticks} ticks)");
                    self.phase = Phase::Racing;
                }
                Ok(Control::Welcome {
                    fingerprint, rules, ..
                }) if self.phase == Phase::Reconnecting => {
                    // The same race: say so, and the server answers with the start.
                    let follows = self.other_circuit;
                    self.link.send_control(&Control::Ready {
                        fingerprint: if follows { rules } else { fingerprint },
                        follows,
                    });
                }
                Ok(Control::Ticks(confirmed)) => self.stash(confirmed),
                Ok(Control::State(state)) => self.states.hear(state, self.confirmed_tick),
                #[cfg(not(target_arch = "wasm32"))]
                Ok(Control::Checkpoint {
                    ticks,
                    chain,
                    signature,
                }) => {
                    if let Some(watch) = &mut self.watch {
                        watch.checkpoint(crate::fair::Checkpoint {
                            ticks,
                            chain,
                            signature,
                        });
                    }
                }
                Ok(Control::End { reason, board }) => {
                    log::info!("net: the server ended the race: {reason}");
                    // Said back, so the host knows it may go.
                    self.link.send_control(&Control::End {
                        reason: String::new(),
                        board: Board::default(),
                    });
                    self.final_board = Some(board).filter(|board| !board.is_empty());
                    self.phase = Phase::Over(reason);
                }
                Ok(Control::Reject { reason }) => {
                    log::info!("net: the server ended the race: {reason}");
                    self.phase = Phase::Over(reason);
                }
                Ok(other) => log::warn!("net: unexpected {other:?}"),
                Err(e) => log::warn!("net: {e}"),
            }
        }
        while let Some(message) = self.link.recv() {
            heard = true;
            match message {
                Ok(Datagram::Confirmed { lead, confirmed }) => {
                    let heard = confirmed
                        .first
                        .saturating_add(u32::try_from(confirmed.ticks.len()).unwrap_or(0));
                    // Of those read at once, the newest speaks.
                    if self.reported.is_none_or(|(_, newest)| heard > newest) {
                        self.lead = Some(lead);
                        self.reported = Some((lead, heard));
                    }
                    self.stash(confirmed);
                }
                Ok(Datagram::State(state)) => self.states.hear(state, self.confirmed_tick),
                Ok(other) => log::warn!("net: unexpected {other:?}"),
                Err(e) => log::warn!("net: {e}"),
            }
        }
        if !matches!(self.phase, Phase::Over(_) | Phase::Lost(_))
            && let Some(why) = self.link.closed()
        {
            self.phase = Phase::Lost(sentences::connection_closed(why));
        }
        self.silence.read(self.phase == Phase::Racing, heard, now);
    }

    /// Whether nothing of the race is still to come from the server: it ended the race and all
    /// it confirmed has landed, or the link is gone.
    #[must_use]
    pub fn drained(&self) -> bool {
        match self.phase {
            Phase::Over(_) => self.settled,
            Phase::Lost(_) => true,
            _ => false,
        }
    }

    /// Ends the race on this end for `why`: a client that could not get its seat back.
    pub fn give_up(&mut self, why: &str) {
        self.phase = Phase::Over(why.to_string());
    }

    /// [`Self::give_up`] on a race whose link has nothing left to say (silent, lost, or ready
    /// and never started); whether it did. A link still delivering keeps its race, and a
    /// client that is still loading has not read its link yet.
    pub fn give_up_if_deaf(&mut self, why: &str) -> bool {
        let deaf = match self.phase {
            Phase::Ready | Phase::Lost(_) | Phase::Reconnecting => true,
            Phase::Racing => self.silent(),
            _ => false,
        };
        if deaf {
            self.give_up(why);
        }
        deaf
    }

    fn stash(&mut self, confirmed: Confirmed) {
        for (i, record) in confirmed.ticks.into_iter().enumerate() {
            let tick = confirmed
                .first
                .saturating_add(u32::try_from(i).unwrap_or(u32::MAX));
            if tick >= self.confirmed_tick {
                self.pending.entry(tick).or_insert(record);
            }
        }
    }

    /// What this machine's input is predicted as for slot `slot` this tick.
    fn inputs_for(&self, own: InputSnapshot) -> PlayerInputs {
        let seat = self.welcome.as_ref().map_or(0, |w| w.seat);
        let mut inputs = PlayerInputs::none();
        for (slot, held) in self.remote_last.iter().enumerate() {
            inputs.set(slot, if slot == seat { own } else { held_on(*held) });
        }
        inputs
    }

    /// Steps the client once per tick of the frame clock: reads the link, advances
    /// the confirmed state with whatever arrived (correcting the present when it
    /// must), then predicts 0, 1 or 2 ticks with `own` as this machine's input.
    /// Returns how many ticks it predicted, each one a drawn `Race::tick`.
    pub fn step(&mut self, race: &mut Race, own: &InputSnapshot) -> u32 {
        self.poll();
        if matches!(self.phase, Phase::Over(_)) {
            // What the server confirmed before it ended still lands, and the end state is the
            // confirmed one: a prediction that lagged or guessed another person's last
            // moments wrong must not leave the race short of the finish the server saw.
            self.advance_confirmed(race);
            if self.pending.is_empty()
                && let Some(confirmed) = &self.confirmed
                && (!self.settled || race.core.sim.world.tick != u64::from(self.confirmed_tick))
            {
                race.restore_sim(confirmed);
                self.settled = true;
            }
            return 0;
        }
        if self.phase != Phase::Racing {
            return 0;
        }
        self.advance_confirmed(race);
        let present = u32::try_from(race.core.sim.world.tick).unwrap_or(u32::MAX);
        self.stats.window = present.saturating_sub(self.confirmed_tick);
        if let Some((lead, heard)) = self.reported.take() {
            self.steering.hear(lead, present, heard);
        }
        let ticks = if self.stats.window >= MAX_WINDOW {
            self.stats.stalls += 1;
            self.steering.waits();
            0
        } else {
            match self.steering.speed(self.lead, present) {
                Speed::Keep => 1,
                Speed::Extra => {
                    self.stats.sped_up += 1;
                    2
                }
                Speed::Skip => {
                    self.stats.slowed_down += 1;
                    0
                }
            }
        };
        for _ in 0..ticks {
            self.predict(race, own);
        }
        self.note_shown(race);
        self.stats.lead = self.lead.unwrap_or(0);
        ticks
    }

    /// Counts the shots the present holds now that it never held before, and how long ago
    /// the server fired the oldest of them: the present after a step is what the next frame
    /// draws. A shot the confirmed state has not held yet is this machine's own prediction,
    /// shown at once.
    fn note_shown(&mut self, race: &Race) {
        let tick = u32::try_from(race.core.sim.world.tick).unwrap_or(u32::MAX);
        self.shown
            .retain(|held| held.last.saturating_add(HELD_KEPT_TICKS) >= tick);
        for shot in weapon_sync::shots(&race.core.sim) {
            if let Some(held) = self.shown.iter_mut().find(|held| held.shot.is(&shot)) {
                // A step predicts at most two ticks, so a longer absence is a shot put back.
                let gap = tick.saturating_sub(held.last);
                if gap > 2 {
                    self.stats.restored += 1;
                    self.stats.restored_gap_max = self.stats.restored_gap_max.max(gap);
                }
                held.last = tick;
                continue;
            }
            let fired = self.fired.iter().find(|held| held.shot.is(&shot));
            let age = fired.map_or(0, |held| tick.saturating_sub(held.first));
            self.stats.first_seen += 1;
            self.stats.first_seen_latest = self.stats.first_seen_latest.max(age);
            self.shown.push(Sighted {
                shot,
                first: tick,
                last: tick,
            });
        }
    }

    /// Notes the shots the confirmed state holds after one of its ticks.
    fn note_fired(&mut self, confirmed: &RaceSim) {
        let tick = u32::try_from(confirmed.world.tick).unwrap_or(u32::MAX);
        self.fired
            .retain(|held| held.last.saturating_add(HELD_KEPT_TICKS) >= tick);
        for shot in weapon_sync::shots(confirmed) {
            match self.fired.iter_mut().find(|held| held.shot.is(&shot)) {
                Some(held) => held.last = tick,
                None => self.fired.push(Sighted {
                    shot,
                    first: tick,
                    last: tick,
                }),
            }
        }
    }

    fn predict(&mut self, race: &mut Race, own: &InputSnapshot) {
        let tick = u32::try_from(race.core.sim.world.tick).unwrap_or(u32::MAX);
        let held = Held::of(own);
        let snapshot = held.snapshot(&mut self.own_edges);
        let inputs = self.inputs_for(snapshot);
        let paused = race.pause_recording();
        race.tick(&inputs);
        race.resume_recording(paused);
        self.own.push_back((tick, held, snapshot));
        self.sent_at.push_back((tick, Instant::now()));
        self.predicted.push_back((
            tick + 1,
            positions(&race.core.sim),
            weapon_sync::digest(&race.core.sim),
        ));
        self.stats.predicted += 1;
        let seat = self.welcome.as_ref().map_or(0, |w| w.seat);
        let from = self.own.len().saturating_sub(INPUT_REDUNDANCY);
        let first = self.own.get(from).map_or(tick, |(t, _, _)| *t);
        let inputs: Vec<Held> = self
            .own
            .iter()
            .skip(from)
            .map(|(_, held, _)| *held)
            .collect();
        #[cfg(not(target_arch = "wasm32"))]
        let signature = self
            .watch
            .as_mut()
            .and_then(|watch| watch.sign(first, &inputs));
        #[cfg(target_arch = "wasm32")]
        let signature = None;
        self.link.send(&Datagram::Inputs {
            seat: u8::try_from(seat).unwrap_or(0),
            first,
            inputs,
            signature,
        });
    }

    /// Applies every confirmed tick that has arrived in order, checks each hash,
    /// and corrects the present if the prediction at the newest one was off by more
    /// than [`THRESHOLD`].
    fn advance_confirmed(&mut self, race: &mut Race) {
        let start = self.confirmed_tick;
        if !self.pending.contains_key(&start) {
            self.ask_for_gap(start);
            return;
        }
        let mixed = self.follows();
        let until = if mixed {
            // Only as far as a state says where everybody is; the next one is a tick away,
            // unless the records stop short of every state that is here.
            let reachable = self.reachable();
            let Some(tick) = self.states.newest_whole(reachable) else {
                self.ask_for_gap(reachable);
                return;
            };
            tick
        } else {
            u32::MAX
        };
        let Some(confirmed) = self.confirmed.take() else {
            return;
        };
        let present = std::mem::replace(&mut race.core.sim, confirmed);
        let seat = self.welcome.as_ref().map_or(0, |w| w.seat);
        while self.confirmed_tick < until
            && let Some(record) = self.pending.remove(&self.confirmed_tick)
        {
            let mut inputs = PlayerInputs::none();
            for (slot, held) in record.inputs.iter().enumerate() {
                if let Some(edges) = self.confirmed_edges.get_mut(slot) {
                    inputs.set(slot, held.snapshot(edges));
                }
                if slot != seat
                    && let Some(last) = self.remote_last.get_mut(slot)
                {
                    *last = *held;
                }
            }
            crate::race::presence(race, record.retired);
            self.retired = record.retired;
            let matched = if mixed {
                self.adopt(race, &inputs, record.hash)
            } else {
                race.tick_confirmed(&inputs);
                race.core.sim.state_hash() == record.hash
            };
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(watch) = &mut self.watch {
                watch.confirmed(self.confirmed_tick, &record, matched);
            }
            if matched {
                self.stats.hash_matches += u32::from(!mixed);
            } else {
                self.stats.hash_mismatches += 1;
                if !mixed {
                    log::error!(
                        "net: state hash disagrees with the server's after tick {}: a \
                         determinism bug or different content{}",
                        self.confirmed_tick,
                        running_modules(race)
                    );
                }
            }
            self.note_confirmed(self.confirmed_tick);
            self.note_fired(&race.core.sim);
            self.confirmed_tick += 1;
            self.stats.confirmed += 1;
        }
        self.pending.retain(|&t, _| t >= self.confirmed_tick);
        // The board is the server's: taken again from the confirmed state the first
        // time it is finished (the prediction finished first and took its own).
        // A finish that held only while every seat was away is undone by a return, and the
        // board of the next one is taken again.
        if !race.core.sim.finished() {
            self.board_confirmed = false;
        } else if !self.board_confirmed {
            race.core.recapture_results();
            self.board_confirmed = true;
        }
        let confirmed = std::mem::replace(&mut race.core.sim, present);
        // The present follows the newest confirmed presence too, but the recording describes
        // the confirmed run alone.
        let paused = race.pause_recording();
        crate::race::presence(race, self.retired);
        race.resume_recording(paused);
        let now = self.confirmed_tick;
        while self.own.front().is_some_and(|(t, _, _)| *t < now) {
            self.own.pop_front();
        }
        while self.predicted.front().is_some_and(|(t, _, _)| *t < now) {
            self.predicted.pop_front();
        }
        let present_tick = u32::try_from(race.core.sim.world.tick).unwrap_or(0);
        if present_tick <= now {
            // The server is ahead of this client's present: take its state.
            race.restore_sim(&confirmed);
            self.own.clear();
            self.predicted.clear();
            self.confirmed = Some(confirmed);
            return;
        }
        let front = self.predicted.front().filter(|(t, _, _)| *t == now);
        let weapons_differ =
            front.is_some_and(|(_, _, digest)| *digest != weapon_sync::digest(&confirmed));
        let error = front.map_or(f32::INFINITY, |(_, predicted, _)| {
            let real = positions(&confirmed);
            let ships = usize::from(confirmed.world.ship_count).min(MAX_SHIPS);
            (0..ships)
                .map(|slot| (predicted[slot] - real[slot]).length())
                .fold(0.0, f32::max)
        });
        if error.is_finite() {
            self.stats.largest_error = self.stats.largest_error.max(error);
            self.stats.error_sum += error;
            self.stats.error_count += 1;
        }
        if weapons_differ {
            self.stats.weapon_mismatches += 1;
        }
        let by_weapons = weapons_differ && self.weapon_trigger && error <= THRESHOLD;
        if error > THRESHOLD || by_weapons {
            self.stats.weapon_corrections += u32::from(by_weapons);
            self.correct(race, &confirmed);
        } else {
            race.settle_presentation();
        }
        let late = race.take_late_report();
        self.stats.late_cues += late.cues;
        self.stats.late_blasts += late.blasts + late.shield_hits;
        self.stats.late_oldest = self.stats.late_oldest.max(late.oldest_age);
        self.confirmed = Some(confirmed);
    }

    /// Asks for the records from `missing` on the reliable stream when later ones are here, and
    /// again if the gap stays open.
    fn ask_for_gap(&mut self, missing: u32) {
        let gap = self
            .pending
            .keys()
            .next_back()
            .is_some_and(|&t| t > missing);
        let due = self
            .resend_asked
            .is_none_or(|(from, at)| from != missing || at.elapsed() >= RESEND_AGAIN);
        if gap && due {
            self.link.send_control(&Control::Resend { from: missing });
            self.resend_asked = Some((missing, Instant::now()));
            self.stats.resends += 1;
        }
    }

    /// Whether this client takes the server's state every tick: in a mixed room, and where its
    /// copy of the circuit differs from the server's.
    #[must_use]
    pub fn follows(&self) -> bool {
        self.other_circuit
            || self
                .welcome
                .as_ref()
                .is_some_and(|welcome| crate::race::mixed(&welcome.params))
    }

    /// Whether an online lobby issued this race to a player host.
    fn player_hosted(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.watch.as_ref().is_some_and(|w| w.player_hosted());
        #[cfg(target_arch = "wasm32")]
        return false;
    }

    /// The refusal a lobby gives for another pressing, naming who runs this race.
    fn other_pressing(&self) -> &'static str {
        #[cfg(not(target_arch = "wasm32"))]
        let server = self.watch.as_ref().is_some_and(|w| !w.player_hosted());
        #[cfg(target_arch = "wasm32")]
        let server = false;
        if server {
            sentences::PRESSING_SERVER
        } else {
            sentences::PRESSING_HOST
        }
    }

    /// The tick the confirmed state can reach on the records that are here without a gap.
    fn reachable(&self) -> u32 {
        let mut tick = self.confirmed_tick;
        for &next in self.pending.range(tick..).map(|(at, _)| at) {
            if next != tick {
                break;
            }
            tick += 1;
        }
        tick
    }

    /// Runs the confirmed tick and puts `race` where the server's state for it says, if that
    /// state came ([`Race::tick_adopting`]). False for a state this race cannot take.
    fn adopt(&mut self, race: &mut Race, inputs: &PlayerInputs, server_hash: u64) -> bool {
        let tick = self.confirmed_tick + 1;
        let state = self.states.take(tick);
        match race.tick_adopting(inputs, state.as_deref(), server_hash) {
            Ok(()) => {
                self.stats.states_adopted += u32::from(state.is_some());
                true
            }
            Err(why) => {
                log::error!("net: the server's state at tick {tick} is not this race's: {why}");
                false
            }
        }
    }

    /// Times how long the input for `tick` took to come back confirmed. A tick the
    /// client never predicted (the server was ahead) has no send time and is skipped.
    fn note_confirmed(&mut self, tick: u32) {
        while self.sent_at.front().is_some_and(|(t, _)| *t < tick) {
            self.sent_at.pop_front();
        }
        if let Some((t, sent)) = self.sent_at.front().copied()
            && t == tick
        {
            self.sent_at.pop_front();
            let ms = sent.elapsed().as_secs_f32() * 1000.0;
            self.stats.confirm_sum_ms += ms;
            self.stats.confirm_count += 1;
            if let Some(last) = self.last_confirm_ms {
                self.stats.jitter_sum_ms += (ms - last).abs();
                self.stats.jitter_count += 1;
            }
            self.last_confirm_ms = Some(ms);
        }
    }

    /// The transport's counters, see [`Link::path`].
    #[must_use]
    pub fn path(&self) -> Option<PathStats> {
        self.link.path()
    }

    /// Rebuilds the present from `confirmed` by replaying the ticks since.
    fn correct(&mut self, race: &mut Race, confirmed: &RaceSim) {
        let own: Vec<InputSnapshot> = self.own.iter().map(|(_, _, snapshot)| *snapshot).collect();
        let inputs: Vec<PlayerInputs> = own.iter().map(|o| self.inputs_for(*o)).collect();
        let mut replayed = VecDeque::with_capacity(inputs.len());
        let before = race.core.sim.clone();
        let reconciled = race.reconcile_observed(confirmed, inputs, |sim| {
            replayed.push_back((
                u32::try_from(sim.world.tick).unwrap_or(0),
                positions(sim),
                weapon_sync::digest(sim),
            ));
        });
        let seat = self.welcome.as_ref().map_or(0, |w| w.seat);
        let change = weapon_sync::change(&before, &race.core.sim, seat);
        self.stats.shots_appeared += change.appeared;
        self.stats.shots_vanished += change.vanished;
        self.stats.own_hit_added += u32::from(change.own_hit_added);
        self.stats.own_hit_removed += u32::from(change.own_hit_removed);
        self.predicted = replayed;
        self.stats.corrections += 1;
        self.stats.replayed += u32::try_from(reconciled.ticks).unwrap_or(u32::MAX);
        let pop = reconciled.pops.iter().copied().fold(0.0, f32::max);
        self.stats.largest_pop = self.stats.largest_pop.max(pop);
        let own_pop = reconciled.pops.get(seat).copied().unwrap_or(0.0);
        self.stats.own_pop_max = self.stats.own_pop_max.max(own_pop);
        self.stats.own_moved += u32::from(own_pop > OWN_MOVED);
    }

    /// This machine's input when it flies itself (`--net-bot`): what the player's
    /// own driver would do, as a pad would send it. Cross is held through the
    /// countdown, the way a player holds it.
    pub fn bot_input(&mut self, race: &mut Race) -> InputSnapshot {
        let seat = self.welcome.as_ref().map_or(0, |w| w.seat);
        let wants = race.core.autopilot_wants(seat, &mut self.bot);
        let gated = oag_race::RaceState::thrust_gated(race.core.sim.world.tick);
        if let Some(hand) = &mut self.bot_hand {
            let mut snapshot = hand.apply(wants, gated);
            let mut mask = snapshot.buttons.masks()[0];
            self.bot_held_for = if race.core.sim.world.ships[seat].pickup.weapon.is_some() {
                self.bot_held_for + 1
            } else {
                0
            };
            if self.bot_held_for == BOT_FIRE_AFTER + 7 * u32::try_from(seat).unwrap_or(0) {
                mask |= Button::Square.bit();
            }
            snapshot.buttons.begin_frame(mask);
            return snapshot;
        }
        let mut buttons = Input::new();
        let mut mask = if gated || wants.thrust > 0.5 {
            Button::Cross.bit()
        } else {
            0
        };
        // Fires what it holds after a pause that differs by seat, so the people of a race do
        // not all fire on one tick.
        self.bot_held_for = if race.core.sim.world.ships[seat].pickup.weapon.is_some() {
            self.bot_held_for + 1
        } else {
            0
        };
        if self.bot_held_for == BOT_FIRE_AFTER + 7 * u32::try_from(seat).unwrap_or(0) {
            mask |= Button::Square.bit();
        }
        buttons.begin_frame(mask);
        InputSnapshot {
            buttons,
            stick_x: wants.steer_x,
            stick_y: -wants.steer_y,
            airbrake_left: wants.airbrake_left,
            airbrake_right: wants.airbrake_right,
        }
        .sanitised()
    }

    /// Flies the bot's stick through a [`oag_raceplay::hand::Hand`] seeded with `seed`: the
    /// driver's wants as an analog thumb would send them. A verification aid, **chosen, not
    /// measured** (ADR-0069, condition 3).
    pub fn set_bot_hand(&mut self, seed: Option<u64>) {
        self.bot_hand = seed.map(oag_raceplay::hand::Hand::new);
    }

    /// Tells the server this client is leaving.
    pub fn leave(&mut self, reason: &str) {
        self.link.send_control(&Control::End {
            reason: reason.to_string(),
            board: Board::default(),
        });
    }

    /// The counts since the last call, and resets them (the lead and window kept).
    pub fn take_stats(&mut self) -> Stats {
        let stats = self.stats;
        self.stats = Stats {
            lead: stats.lead,
            window: stats.window,
            ..Stats::default()
        };
        stats
    }

    /// The server's final board, once the race ended with a result.
    #[must_use]
    pub fn final_board(&self) -> Option<&Board> {
        self.final_board.as_ref()
    }

    /// The race as the server has confirmed it, once this client is ready.
    #[must_use]
    pub fn confirmed(&self) -> Option<&RaceSim> {
        self.confirmed.as_ref()
    }

    /// The tick the confirmed state is at.
    #[must_use]
    pub fn confirmed_tick(&self) -> u32 {
        self.confirmed_tick
    }
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("phase", &self.phase)
            .field("confirmed_tick", &self.confirmed_tick)
            .finish_non_exhaustive()
    }
}

/// The mods whose modules the race runs, for a line about a race gone wrong; empty for none.
fn running_modules(race: &Race) -> String {
    let ids: Vec<String> = race
        .core
        .sim
        .extension_reports()
        .into_iter()
        .map(|r| match r.faulted {
            Some((tick, _)) => format!("{} (off since tick {tick})", r.mod_id),
            None => r.mod_id,
        })
        .collect();
    if ids.is_empty() {
        String::new()
    } else {
        format!(" (running the code of {})", ids.join(", "))
    }
}
