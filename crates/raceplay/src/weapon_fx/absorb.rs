//! The `WO_WEAPON_ABSORB` burst's schedule, for the desktop's view and a port alike: which
//! locators of a hull burst, when each starts, and the running instances kept on them.
//! `crate::absorb` is the desktop's side of an absorb (hull overlay, HD's shell).
//!
//! # Recovered, per title
//!
//! - **Pulse** (`Ship_PlayAbsorbFeedback`, `0x08840640`): the effect once per
//!   `Ship Collision Fx` node the hull carries, up to ten, node `i` delayed
//!   `i * 0.1` seconds. The node list is `Ship_GatherCollisionFxNodes`
//!   (`0x0883ea50`), a depth-first walk of the live hull model for that one
//!   class; the delay is `DAT_08abf564`, which the particle node spawner
//!   (`FUN_08916200`) moves into the node's `+0xb8` and its update
//!   (`FUN_08915cdc`) counts down before the system first runs. The node is
//!   the system's parent, so a burst rides the hull. See
//!   `docs/ghidra/functions/psp-pulse-usa/shield.md`.
//! - **Pure** (`FUN_08925e20`): the same loop over the same class, eight
//!   nodes instead of ten. See
//!   `docs/ghidra/functions/psp-pure-usa/rocket-and-collision-fx.md`.
//! - **Wipeout HD** (`FUN_000d9398`): a different class and a different
//!   shape. Six `absorb` locators (`oag_vex::vex::CLASS_ABSORB`), fired as
//!   three mirrored pairs - slots 0 and 5, then 1 and 4, then 2 and 3 - at
//!   `0.0`, `0.2` and `0.4` seconds, and only when all six are authored. See
//!   `docs/ghidra/functions/ps3-hdfury-eu/absorb-feedback.md`.
//! - **2048 and Omega** take HD's shape by inheritance: every hull ships the same six `absorb`
//!   locators and the effect file, and the trigger site is unread.
//!
//! # What is ours
//!
//! Severity `1.0`: `ShipCollisionFx_Trigger` never writes its severity field
//! for the absorb kind, so the effect plays as authored. And a burst's
//! emitter frame is world up rather than the locator's live one, which
//! [`psys::Stage`] does for every effect it plays - measured harmless here:
//! `WO_WEAPON_ABSORB`'s two emitters are a full-sphere radial spray and a
//! zero-speed ring, neither of which reads the frame.

use oag_core::math::Vec3;
use oag_fx::psys;
use oag_title::Burst;

use crate::SimRace;
use crate::hull_pose::model_matrix_of;

/// The burst `title` plays on an absorb, off its [`oag_title::Effects`] table:
/// `None` for a title whose absorb path is unread, which then plays nothing. Keyed on the title
/// the craft comes from - the same footing `ViewSetup::shield_palette` is chosen on.
#[must_use]
pub fn absorb_burst_for(title: &oag_title::Title) -> Option<Burst> {
    title
        .effect_on(oag_title::Trigger::ShieldAbsorb)
        .and_then(|spec| spec.burst)
}

/// One scheduled `WO_WEAPON_ABSORB` instance.
#[derive(Debug, Clone, Copy)]
struct Pending {
    /// The absorbing craft.
    slot: usize,
    /// Index into that craft's anchors.
    node: usize,
    /// Seconds before it starts - the node's own `+0xb8`.
    delay: f32,
    /// The instance once started.
    playing: Option<psys::Playing>,
}

/// Every scheduled and running absorb burst of a race.
#[derive(Debug, Clone, Default)]
pub(crate) struct AbsorbBursts {
    /// The title's burst, `None` where its absorb path is unread.
    pub(crate) burst: Option<Burst>,
    /// Each slot's locators, model space.
    pub(crate) anchors: Vec<Vec<Vec3>>,
    pending: Vec<Pending>,
    /// How many instances have ever started, for tests.
    pub(crate) started: u32,
}

impl AbsorbBursts {
    /// Nothing scheduled, for a title's `burst` on hulls with `anchors`.
    #[cfg(feature = "view")]
    pub(crate) fn new(burst: Option<Burst>, anchors: Vec<Vec<Vec3>>) -> Self {
        Self {
            burst,
            anchors,
            ..Self::default()
        }
    }

    /// Schedules `slot`'s burst, one instance a locator the title's shape takes.
    pub(crate) fn schedule(&mut self, slot: usize) {
        let Some(burst) = self.burst else {
            return;
        };
        let nodes = self.anchors.get(slot).map_or(0, Vec::len);
        for (node, delay) in burst.schedule(nodes) {
            self.pending.push(Pending {
                slot,
                node,
                delay,
                playing: None,
            });
        }
    }

    /// The locator `node` of `slot`, model space.
    #[cfg(feature = "view")]
    pub(crate) fn anchor(&self, slot: usize, node: usize) -> Option<Vec3> {
        self.anchors.get(slot)?.get(node).copied()
    }

    /// The running instances whose craft `keep` takes.
    #[cfg(feature = "view")]
    pub(crate) fn playing_on(&self, keep: impl Fn(usize) -> bool) -> Vec<psys::Playing> {
        self.pending
            .iter()
            .filter(|burst| keep(burst.slot))
            .filter_map(|burst| burst.playing)
            .collect()
    }

    /// Counts every scheduled burst down, starts the ones that are due, and keeps every
    /// started one on its locator. Call before [`psys::Stage::advance`], so a burst started
    /// this tick emits this tick from where its locator is now. `started` hears each instance
    /// as it starts, with its craft, locator and place.
    pub(crate) fn advance(
        &mut self,
        core: &SimRace,
        stage: &mut psys::Stage,
        effect: Option<&std::sync::Arc<psys::Effect>>,
        mut started: impl FnMut(usize, usize, Vec3),
    ) {
        let dt = core.sim.dt;
        let (anchors, count) = (&self.anchors, &mut self.started);
        self.pending.retain_mut(|burst| {
            let ship = &core.sim.world.ships[burst.slot];
            let local = anchors.get(burst.slot).and_then(|a| a.get(burst.node));
            let (true, Some(local)) = (ship.in_world(), local) else {
                if let Some(playing) = burst.playing {
                    stage.detach(playing);
                }
                return false;
            };
            // `FUN_08915cdc`: a positive delay is spent before the system runs at all, one
            // frame's worth at a time.
            if burst.delay > 0.0 {
                burst.delay -= dt;
                return true;
            }
            let at = model_matrix_of(ship).transform_point3(*local);
            match burst.playing {
                // Riding rather than fired: the original parents the system to the locator,
                // so the emitters ride the hull for as long as they run. Only a stage with
                // every slot attached refuses it.
                None => {
                    let Some(effect) = effect else {
                        return false;
                    };
                    burst.playing = stage.play_riding(effect, at, 1.0);
                    if burst.playing.is_some() {
                        *count += 1;
                        started(burst.slot, burst.node, at);
                    }
                    burst.playing.is_some()
                }
                Some(playing) if stage.is_emitting(playing) => {
                    stage.follow(playing, at);
                    true
                }
                // Done emitting: hand the slot back and let the last particles finish where
                // they are. Kept while they live, so a view can still leave them out.
                Some(playing) => {
                    stage.detach(playing);
                    stage.is_running(playing)
                }
            }
        });
    }
}
