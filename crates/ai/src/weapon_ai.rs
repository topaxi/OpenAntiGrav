//! When an opponent fires the forward weapon it is holding: the original's own
//! law.
//!
//! `WeaponAi_Update` (`0x08851550`) and `WeaponAi_DecideFireOrAbsorb`
//! (`0x088518b4`) decide this in Wipeout Pulse; this module is that decision,
//! fire and absorb, for the weapons the forward setup (`0x088508d4`) builds,
//! the Shield (`0x08850cc8`) and the Mine and Bomb (`0x08850b7c`, `0x08850ac4`).
//! Every constant and branch is read off `BOOT.BIN`, see
//! `docs/ghidra/functions/psp-pulse-usa/weapon-ai.md` for addresses and
//! confidence. What is **chosen** is said so where it happens, with no score.
//!
//! # The law
//!
//! A craft holding a forward weapon rolls once a tick, as the original does:
//! `AiManager_Update` calls every `WeaponAi_Update` once a world step, and its
//! quarter-second gate opens once and stays open. The chance is a rate from
//! a five-entry table, indexed by how close the nearest craft ahead and behind
//! are, times the weapon's authored `useAgainstPlayer` or `useAgainstAI`
//! (`Data\XML\WeaponAIstats.xml`), times five in an Eliminator. HD's differences
//! (a per-step scale, the `AllWeapons` row, authored Eliminator scales) are
//! the [`Law`] a title hands in. Nothing fires
//! before 0.8 s held. An **aimed** weapon (anything leaving the nose as a shot
//! or beam) also needs a craft in its predicted path ([`target_in_path`]); a roll
//! with nothing there arms a three-second window in which a target that appears
//! gets a second, flat chance. The Quake is not aimed: the roll alone.
//!
//! # Not covered
//!
//! - **The Turbo**: its setup is read, and this project's own gate decides instead
//!   (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`, "The Turbo has no gate in
//!   the original").
//!
//! # The Cannon
//!
//! A decision to fire reaches a request bit nothing dispatches. The Cannon fires
//! while the controls' held byte is non-zero. On Pulse nothing writes that byte for an AI
//! craft: [`cannon_trigger_held`]. Omega's weapon AI writes it itself, holding it for
//! [`TRIGGER_TICKS`] after a passed fire ([`Law::cannon_held_by_decision`],
//! [`WeaponAi::hold_trigger`]). The absorb half of the decision works on the Cannon as on
//! any other forward weapon.
//!
//! # The Shield
//!
//! `WeaponAi_ScoreShield` (`0x08850cc8`) is the [`Setup::Shield`] arm: the
//! same decision, not aimed, working on the player ahead and behind, with the
//! absorb index from the craft's own shield tiers alone and the fire index
//! [`SHIELD_FIRE_INDEX`] for a craft whose heap words read non-zero
//! ([`HEAP_WORDS_FROM_SLOT`]), zero otherwise.
//!
//! # Ticks, not seconds
//!
//! [`WeaponAi`] sits on the craft in the world snapshot beside
//! [`crate::Driver`], so it is integers and stays `Eq`: the original's two `f32`
//! clocks (`+0x2c` held, `+0x54` wait) become tick counts at 60 Hz.

use oag_core::math::Vec3;

/// `g_weapon_ai_rate` (`0x08ab0eac`): the per-decision rate, by fire index.
///
/// Read out of the image, confidence 80. Index 0 is **exactly zero**: outside
/// an Eliminator an opponent with nobody close ahead never fires.
pub const RATE: [f32; 5] = [0.0, 0.0005, 0.002, 0.008, 0.05];

/// `g_weapon_ai_rate_eliminator` (`0x08ab0ec0`), the table modes 8 and `0x12`
/// read instead. Confidence 80.
pub const RATE_ELIMINATOR: [f32; 5] = [0.001, 0.002, 0.01, 0.02, 0.1];

/// How long a weapon is held before the fire roll may succeed: `+0x2c > 0.8`.
/// `+0x2c` gains `dt` per decision, so at 60 Hz that is 48 ticks, strictly: the
/// 49th.
pub const HOLD_TICKS: u32 = 48;

/// The window an aimed weapon arms when its roll finds nothing in the path:
/// `+0x54 = 3.0`, counted down by `dt` at the top of every call.
pub const WAIT_TICKS: u32 = 180;

/// Along-track gap inside which the craft ahead raises the fire index by three
/// and the craft behind lowers it by one (`0x088508d4`, `0x08850d34`).
pub const CLOSE: f32 = 100.0;

/// The player counts as a target for a forward weapon inside this gap ahead,
/// which picks `useAgainstPlayer` over `useAgainstAI`.
pub const PLAYER_AHEAD: f32 = 150.0;

/// The predicted-path test's horizon, in seconds: a closest approach later than
/// this is no target (`0x41a00000` at `0x0885109c`).
pub const PATH_HORIZON: f32 = 20.0;

/// The miss allowed per unit the shot has flown to the closest approach
/// (`0x3e19999a` at `0x08851080`): a cone of about eight and a half degrees.
pub const PATH_SLOPE: f32 = 0.15;

/// And the miss allowed at no distance at all (`0x40800000` at `0x088510ac`).
pub const PATH_FLOOR: f32 = 4.0;

/// The `useAgainst*` multiplier in an Eliminator (`0x08851b10..5c`).
pub const ELIMINATOR_USE: f32 = 5.0;

/// How long a weapon is held before an absorb roll may succeed:
/// `+0x2c > 0.2`, at 60 Hz 12 ticks, strictly.
pub const ABSORB_HOLD_TICKS: u32 = 12;

/// Held longer than this, the absorb index rises by one: `+0x2c > 15.0`
/// (`0x088508d4`).
pub const ITCHY_TICKS: u32 = 15 * 60;

/// No craft ahead inside this gap raises the absorb index by one
/// (`0x088508d4`: `gap_ahead == 0 || gap_ahead > 300`).
pub const NOTHING_AHEAD: f32 = 300.0;

/// The player counts as a target for a weapon that also works behind
/// (`+0x51`, the Shield) inside this gap behind (`self->0x60 > -200`).
pub const PLAYER_BEHIND: f32 = 200.0;

/// The Shield's fire index (`+0x38`) for a craft whose heap words read
/// non-zero ([`Situation::heap_words`]). `WeaponAi_ScoreShield` (`0x08850cc8`)
/// stores `2` when `+0x4c` or `+0x44` is non-zero and otherwise leaves the
/// reset `0`, which outside an Eliminator rates `0`: never raised
/// (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`, "The Shield setup,
/// read live"). HD's setup has the same shape (`0x000fc198`).
pub const SHIELD_FIRE_INDEX: usize = 2;

/// What the forward setup adds to the fire index with nobody inside [`CLOSE`]
/// ahead, for a craft whose `+0x44` reads non-zero (`0x0885096c`).
pub const HEAP_WORD_FIRE_STEP: i32 = 2;

/// Pulse's first slot whose two heap words read non-zero.
///
/// Nothing in the image writes `+0x44` or `+0x4c` (confidence 90). On PPSSPP
/// racers 0 and 1 sit on a block the race load zero-fills and racers 2 to 6
/// on stale `FEData.wad` bytes, in every session read (75; a real PSP's heap
/// is not read, 60). Racer `i` is our slot `i + 1`, so slots 1 and 2 read zero
/// and slots 3 on read non-zero. Slot 0 is the player racer, which has no
/// weapon-AI object in a single race; an AI-flown slot 0 (the attract demo)
/// reading zero is chosen, the demo's heap not read. With several people the
/// split stays by slot index, also chosen
/// (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`, "Wired per slot"). The Quake's coin flip and the Bomb and Mine terms read the
/// words' values, which follow the boot path, and are not ported.
pub const HEAP_WORDS_FROM_SLOT: usize = 3;

/// How long a passed fire holds the use button, ticks: the original's `0.7` s
/// (`docs/ghidra/functions/ps4-omega-eu/opponent-cannon.md`). The pass that clears it is the
/// forty-third or forty-second by the original's accumulated `f32` clock, so one tick of a
/// burst, **chosen, not measured**.
pub const TRIGGER_TICKS: u8 = 42;

/// The share of opponents whose Cannon trigger reads held for a whole race.
///
/// The controls record's fire-held byte (`+0x16`) is heap the game never writes for an AI
/// craft: non-zero empties a Cannon as soon as it is taken, zero never fires a round. The
/// share is the one read on PPSSPP
/// (`docs/ghidra/functions/psp-pulse-usa/cannon-quake-leachbeam.md`, "The held byte,
/// read live"); a real PSP's heap is not read. Which craft get which changes from race to
/// race there, so it is a draw here.
pub const CANNON_HELD_SHARE: f32 = 40.0 / 63.0;

/// Whether the opponent whose driver was seeded `seed` holds its Cannon's trigger, for the
/// whole race.
#[must_use]
pub fn cannon_trigger_held(seed: u32) -> bool {
    crate::noise::roll(seed, 0, CANNON_STREAM) < CANNON_HELD_SHARE
}

/// Which per-weapon setup builds the two indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    /// `WeaponAi_ScoreForwardWeapon` (`0x088508d4`): the forward weapons and
    /// the Quake; works on the player ahead.
    Forward,
    /// `WeaponAi_ScoreShield` (`0x08850cc8`): works ahead and behind,
    /// [`SHIELD_FIRE_INDEX`], the shield tiers alone on the absorb index.
    Shield,
    /// `WeaponAi_ScoreMine` (`0x08850b7c`) and `WeaponAi_ScoreBomb` (`0x08850ac4`), the
    /// same code: works on the player behind, the shield tiers alone on the absorb index.
    Behind,
}

/// `FUN_088509e4`'s shield tiers: the absorb index rises by one for each of
/// these the craft's own shield is at or below (`> 80` none, `< 20` four).
/// Read off Pulse at confidence 80; HD, 2048 and Omega inherit them on their
/// own shield scale, unmeasured there.
pub const SHIELD_TIERS: [f32; 4] = [80.0, 60.0, 40.0, 20.0];

/// What a craft does with its held weapon this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Keeps holding it.
    Hold,
    /// Fires it (`craft+0x15`).
    Fire,
    /// Absorbs it into its shield (`craft+0x17`).
    Absorb,
}

/// One craft's weapon-AI clocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponAi {
    /// Ticks the current pickup has been held, `0` with an empty slot (`+0x2c`).
    pub held_ticks: u32,
    /// Ticks left on the window an aimed weapon armed when its roll found no
    /// target (`+0x54`); `0` when none is open.
    pub wait_ticks: u32,
    /// Ticks the use button stays held after a passed fire, `0` when it is up
    /// ([`Law::cannon_held_by_decision`]).
    pub trigger: u8,
}

/// A weapon's two `useAgainst*` multipliers, out of `WeaponAIstats.xml`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Odds {
    /// While the player is inside [`PLAYER_AHEAD`].
    pub use_against_player: f32,
    /// Otherwise.
    pub use_against_ai: f32,
    /// `absorb`, the absorb roll's multiplier (`stats[0x10]`).
    pub absorb: f32,
}

impl Odds {
    /// Multiplies every term by one: no `AllWeapons` row.
    pub const IDENTITY: Self = Self {
        use_against_player: 1.0,
        use_against_ai: 1.0,
        absorb: 1.0,
    };
}

/// What an Eliminator does to the use and absorb odds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EliminatorTerms {
    /// Pulse's: `use *= `[`ELIMINATOR_USE`], the absorb index forced to zero and
    /// the absorb odds left alone (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`).
    Pulse,
    /// HD's `EliminatorAIStats` scales for the race's difficulty
    /// (`docs/ghidra/functions/ps3-hdfury-eu/weapon-ai-fire.md`): `use *= use_scale`,
    /// `absorb *= absorb_scale`, the absorb index as the setup gives it.
    Authored {
        /// `easy`/`medium`/`hardUseScale`, the race's tier.
        use_scale: f32,
        /// `easy`/`medium`/`hardAbsorbScale`, the race's tier.
        absorb_scale: f32,
    },
}

/// The per-title terms of the decision: what differs between Pulse's law and
/// HD's (`WeaponAi_DecideFireOrAbsorb`, `0x000f9a18`). Resolved by the caller
/// from the title's data and the race's difficulty, so this crate reads no title.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Law {
    /// Multiplies every table rate on fire, absorb and the early-out: HD's
    /// `k = dt * 30`, `0.5` at 60 Hz. Pulse has no such term.
    pub step_scale: f32,
    /// The `AllWeapons` row, multiplied into every weapon's odds.
    pub all_weapons: Odds,
    /// The Eliminator's terms.
    pub eliminator: EliminatorTerms,
    /// Multiplies the fire odds picked from the weapon's `useAgainst*` row, before the
    /// Eliminator's term. `1.0` in an ordinary race; the attract demo doubles it
    /// (`docs/ghidra/functions/psp-pulse-usa/weapon-ai.md`, "The decision").
    pub use_scale: f32,
    /// The first slot whose weapon-AI object reads `+0x44` and `+0x4c`
    /// non-zero ([`Situation::heap_words`]); every slot from here on does.
    pub heap_words_from_slot: usize,
    /// The weapon AI holds the use button itself after a fire, and a Cannon fires off it:
    /// [`WeaponAi::hold_trigger`]. Where it does not, the held byte is the one nothing writes
    /// ([`cannon_trigger_held`]) (`docs/ghidra/functions/ps4-omega-eu/opponent-cannon.md`).
    pub cannon_held_by_decision: bool,
}

impl Law {
    /// Pulse's: no step scale, no `AllWeapons` row, `use *= 5` in an Eliminator.
    pub const PULSE: Self = Self {
        step_scale: 1.0,
        all_weapons: Odds::IDENTITY,
        eliminator: EliminatorTerms::Pulse,
        use_scale: 1.0,
        heap_words_from_slot: HEAP_WORDS_FROM_SLOT,
        cannon_held_by_decision: false,
    };

    /// Whether `slot`'s weapon-AI object reads its two heap words non-zero.
    #[must_use]
    pub fn heap_words(&self, slot: usize) -> bool {
        slot >= self.heap_words_from_slot
    }
}

/// What the decision reads this tick, measured by the caller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Situation {
    /// The setup that builds the indices.
    pub setup: Setup,
    /// The weapon is aimed (`+0x58`): it waits for [`target_in_path`].
    pub aimed: bool,
    /// The race is an Eliminator: [`RATE_ELIMINATOR`], a fire index of at least
    /// one, and [`ELIMINATOR_USE`].
    pub eliminator: bool,
    /// Along-track gap to the nearest craft ahead, if any (`+0x3c`).
    pub gap_ahead: Option<f32>,
    /// Along-track gap to the nearest craft behind, positive, if any (`+0x40`).
    pub gap_behind: Option<f32>,
    /// Signed along-track gap to the player, positive ahead (`+0x60`).
    pub player_gap: Option<f32>,
    /// [`target_in_path`] found a craft (`+0x52 == 0`).
    pub target_in_path: bool,
    /// The craft's weapon-AI object reads `+0x44` and `+0x4c` non-zero
    /// ([`Law::heap_words`]): the forward setup's [`HEAP_WORD_FIRE_STEP`] and
    /// the Shield's [`SHIELD_FIRE_INDEX`].
    pub heap_words: bool,
    /// The craft's own shield pool, which `FUN_088509e4` tiers.
    pub shield: f32,
    /// This weapon's row of `WeaponAIstats.xml`.
    pub odds: Odds,
    /// The title's terms.
    pub law: Law,
}

impl Situation {
    /// The fire index (`+0x38`) a forward weapon's setup builds, clamped.
    ///
    /// `0x088508d4`: three for a craft inside [`CLOSE`] ahead, otherwise
    /// [`HEAP_WORD_FIRE_STEP`] with [`Self::heap_words`], less one for a craft
    /// inside [`CLOSE`] behind. The Shield's is [`SHIELD_FIRE_INDEX`] with the
    /// heap words and `0` without. The Mine's and Bomb's is one, two more for a craft
    /// inside [`CLOSE`] behind and one more for a craft inside [`NOTHING_AHEAD`] ahead;
    /// their term on the value of the heap word `+0x4c` is not ported
    /// ([`HEAP_WORDS_FROM_SLOT`]). The Eliminator raises a zero to one (`0x08851a8c`).
    #[must_use]
    pub fn fire_index(&self) -> usize {
        let inside = |gap: Option<f32>, reach: f32| gap.is_some_and(|gap| gap > 0.0 && gap < reach);
        let index: i32 = match self.setup {
            Setup::Shield if self.heap_words => SHIELD_FIRE_INDEX as i32,
            Setup::Shield => 0,
            Setup::Behind => {
                1 + 2 * i32::from(inside(self.gap_behind, CLOSE))
                    + i32::from(inside(self.gap_ahead, NOTHING_AHEAD))
            }
            Setup::Forward => {
                let ahead = if inside(self.gap_ahead, CLOSE) {
                    3
                } else if self.heap_words {
                    HEAP_WORD_FIRE_STEP
                } else {
                    0
                };
                ahead - i32::from(inside(self.gap_behind, CLOSE))
            }
        };
        let index = index.clamp(0, 4);
        if self.eliminator && index == 0 {
            1
        } else {
            index as usize
        }
    }

    /// The absorb index (`+0x34`) a forward weapon's setup builds for a
    /// weapon held `held_ticks`, clamped: one per [`SHIELD_TIERS`] the shield
    /// is at or below, one past [`ITCHY_TICKS`] held, one with nobody inside
    /// [`NOTHING_AHEAD`]. Pulse's Eliminator forces it to zero (`0x08851a8c`).
    /// The Shield's, the Mine's and the Bomb's setups add the tiers alone.
    #[must_use]
    pub fn absorb_index(&self, held_ticks: u32) -> usize {
        if self.eliminator && self.law.eliminator == EliminatorTerms::Pulse {
            return 0;
        }
        let mut index = SHIELD_TIERS
            .iter()
            .filter(|&&tier| self.shield <= tier)
            .count();
        if self.setup != Setup::Forward {
            return index.min(4);
        }
        if held_ticks > ITCHY_TICKS {
            index += 1;
        }
        if self
            .gap_ahead
            .is_none_or(|gap| gap <= 0.0 || gap > NOTHING_AHEAD)
        {
            index += 1;
        }
        index.min(4)
    }

    /// The chance an absorb roll succeeds this tick, the long way as
    /// [`Self::fire_chance`] is.
    #[must_use]
    pub fn absorb_chance(&self, held_ticks: u32) -> f32 {
        let rate = self.law.step_scale * self.rates()[self.absorb_index(held_ticks)];
        let mut odds = self.odds.absorb * self.law.all_weapons.absorb;
        if self.eliminator
            && let EliminatorTerms::Authored { absorb_scale, .. } = self.law.eliminator
        {
            odds *= absorb_scale;
        }
        if rate == 0.0 || odds == 0.0 {
            return 0.0;
        }
        1.0 / ((1.0 / rate) * (1.0 / odds))
    }

    /// The table this race reads.
    #[must_use]
    pub fn rates(&self) -> &'static [f32; 5] {
        if self.eliminator {
            &RATE_ELIMINATOR
        } else {
            &RATE
        }
    }

    /// The chance a fire roll succeeds this tick.
    ///
    /// Computed the original's long way, `1 / ((1 / rate) * (1 / use))`, which
    /// is not the same function as `rate * use` in `f32`.
    #[must_use]
    pub fn fire_chance(&self) -> f32 {
        let rate = self.law.step_scale * self.rates()[self.fire_index()];
        let works_ahead = self.setup != Setup::Behind;
        let works_behind = self.setup != Setup::Forward;
        let player_in_reach = self.player_gap.is_some_and(|gap| {
            (works_ahead && gap > 0.0 && gap < PLAYER_AHEAD)
                || (works_behind && gap < 0.0 && gap > -PLAYER_BEHIND)
        });
        let mut odds = if player_in_reach {
            self.odds.use_against_player * self.law.all_weapons.use_against_player
        } else {
            self.odds.use_against_ai * self.law.all_weapons.use_against_ai
        };
        odds *= self.law.use_scale;
        if self.eliminator {
            odds *= match self.law.eliminator {
                EliminatorTerms::Pulse => ELIMINATOR_USE,
                EliminatorTerms::Authored { use_scale, .. } => use_scale,
            };
        }
        if rate == 0.0 {
            return 0.0;
        }
        1.0 / ((1.0 / rate) * (1.0 / odds))
    }
}

impl WeaponAi {
    /// Presses the use button for [`TRIGGER_TICKS`]: the weapon AI's fire exit sets the press
    /// and the held byte together.
    pub fn hold_trigger(&mut self) {
        self.trigger = TRIGGER_TICKS;
    }

    /// Whether the use button is held this tick.
    #[must_use]
    pub fn trigger_held(&self) -> bool {
        self.trigger > 0
    }

    /// The head of a pass while the button is held: counts it down, lets it go when the weapon
    /// has gone, and says whether this pass makes no decision. Call it after [`Self::tick`].
    pub fn skips_for_held_trigger(&mut self, holding: bool) -> bool {
        if self.trigger == 0 {
            return false;
        }
        self.trigger = if holding { self.trigger - 1 } else { 0 };
        true
    }

    /// Advances both clocks one tick; call it every tick, holding or not. The
    /// wait counts down first, as `+0x54` does at the top of `WeaponAi_Update`;
    /// an empty slot resets the held count.
    pub fn tick(&mut self, holding: bool) {
        self.wait_ticks = self.wait_ticks.saturating_sub(1);
        self.held_ticks = if holding {
            self.held_ticks.saturating_add(1)
        } else {
            0
        };
    }

    /// What to do this tick. Call after [`Self::tick`].
    ///
    /// `early`, `roll` and `absorb` are three independent draws in `0..1`: the
    /// open window's flat [`RATE`]`[4]` chance, the fire roll and the absorb
    /// roll, which is only drawn on when the fire roll fails or the hold is
    /// not met.
    pub fn decide(
        &mut self,
        situation: &Situation,
        early: f32,
        roll: f32,
        absorb: f32,
    ) -> Decision {
        // The window an earlier roll opened: a target now in the path gets the
        // table's top rate, whatever the hold time and the odds.
        if situation.aimed
            && self.wait_ticks != 0
            && situation.target_in_path
            && early < situation.law.step_scale * situation.rates()[4]
        {
            self.wait_ticks = 0;
            return Decision::Fire;
        }
        if roll >= situation.fire_chance() || self.held_ticks <= HOLD_TICKS {
            if absorb < situation.absorb_chance(self.held_ticks)
                && self.held_ticks > ABSORB_HOLD_TICKS
            {
                return Decision::Absorb;
            }
            return Decision::Hold;
        }
        if !situation.aimed || situation.target_in_path {
            return Decision::Fire;
        }
        self.wait_ticks = WAIT_TICKS;
        Decision::Hold
    }
}

/// The noise stream [`WeaponAi::decide_for`] draws the window's chance from.
const EARLY_STREAM: u32 = 6;

/// And the fire roll's: a stream of its own, so the two are not one coin.
const FIRE_STREAM: u32 = 7;

/// And the absorb roll's.
const ABSORB_STREAM: u32 = 8;

/// And [`cannon_trigger_held`]'s, drawn once at phase zero.
const CANNON_STREAM: u32 = 9;

impl WeaponAi {
    /// [`Self::decide`] with both draws from `driver`'s own noise this tick,
    /// never the world's generator (see `crate::noise::roll`).
    pub fn decide_for(&mut self, driver: &crate::Driver, situation: &Situation) -> Decision {
        let early = crate::noise::roll(driver.seed, driver.phase, EARLY_STREAM);
        let roll = crate::noise::roll(driver.seed, driver.phase, FIRE_STREAM);
        let absorb = crate::noise::roll(driver.seed, driver.phase, ABSORB_STREAM);
        self.decide(situation, early, roll, absorb)
    }
}

/// A craft as the predicted-path test sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    pub position: Vec3,
    /// World velocity, units a second.
    pub velocity: Vec3,
}

/// Whether a shot fired now along `forward` at `speed` passes close enough to
/// any of `others` to be worth firing: `WeaponAi_FindTargetInPath`
/// (`0x08850edc`).
///
/// Everything is first laid into the shooter's plane (normal `up`), keeping each
/// vector's length. A craft counts when the closest approach between the shot
/// and it, each on a straight line, lies within [`PATH_HORIZON`] seconds and the
/// miss is under [`PATH_SLOPE`] times the shot's travel plus [`PATH_FLOOR`].
///
/// `speed` is the weapon's authored per-class figure **as authored**: the
/// original does not divide it by 3.6 here, where its launchers do. No walls: a
/// craft round a corner is a target if the straight line passes it.
#[must_use]
pub fn target_in_path(
    position: Vec3,
    up: Vec3,
    forward: Vec3,
    speed: f32,
    others: impl IntoIterator<Item = Mover>,
) -> bool {
    let shot = flatten(up, forward * speed);
    for other in others {
        let at = flatten(up, other.position - position) + position;
        let velocity = flatten(up, other.velocity);
        let gap = flatten(up, at - position);
        let closing = flatten(up, velocity - shot);
        let t = -gap.dot(closing) / closing.dot(closing);
        // Both comparisons false on a NaN, as the original's `c.le.s`/`c.lt.s`
        // pair is: a craft moving exactly with the shot is no target.
        if t > 0.0 && t < PATH_HORIZON {
            let miss = (gap + closing * t).length();
            let flown = ((position + shot * t) - position).length();
            if miss < flown * PATH_SLOPE + PATH_FLOOR {
                return true;
            }
        }
    }
    false
}

/// `v` laid into the plane with normal `up`, keeping its length (`0x0885058c`).
fn flatten(up: Vec3, v: Vec3) -> Vec3 {
    let length = v.dot(v).sqrt();
    let laid = v - up * v.dot(up);
    let laid_length = laid.dot(laid).sqrt();
    if laid_length < 1e-8 {
        laid
    } else {
        laid * (length / laid_length)
    }
}

#[cfg(test)]
mod tests;
