//! `handlingstats.xml`: every ship-handling tunable the game reads at runtime.
//!
//! Ship handling is **data, not code**: one file per team at
//! `Data\Ships\<Team>\handlingstats.xml` in `Data.wad` holds the whole
//! parameter set (five camera rigs, airbrake animation, hull dimensions, the
//! four front-end bars, then one `<Class>` block per speed class). The physics
//! code defines the *shape* of the model; these files supply every constant.
//!
//! ```text
//! <Handling>
//!   <Stats team="...">
//!     <InternalCamera/> <BackwardCamera/> <BonnetCamera/>
//!     <ExternalCameraFar/> <ExternalCameraClose/>
//!     <AirbrakeGraphics/> <Misc/> <FE/>
//!     <Class name="VENOM|FLASH|RAPIER|PHANTOM">
//!       <Engine/> <Brakes/> <Turning/> <Airbrake/>
//!       <Antigrav/> <Physical/> <pitch/>
//!     </Class>            x4
//!   </Stats>
//! </Handling>
//! ```
//!
//! # A second file with the same root element
//!
//! `Handling_ParseStats` (`0x0883a2f0`) has **two** callers:
//!
//! - `0x088c291c` builds `%s\handlingstats.xml` per team, the schema above.
//! - `0x0894f6a8` passes [`GLOBAL_ENTRY`], `Data\XML\HandlingStats.xml`, once at
//!   system-root creation.
//!
//! The parser walks `<Handling>` for `<Stats>` *and* `<Global>` (handed to
//! `Xml_ReadGlobalSettings`, `0x0883a970`), which carries engine-wide statics:
//! Zone mode's speed law, speed-pad and weapon-pad tunables, per-class gravity,
//! the start boost, three camera pitch modifiers.
//!
//! **Measured**: `which_top_level_elements_handlingstats_carries` reads all
//! sixteen per-team files (eight teams on each of PSP and PS2) and every one
//! holds `<Stats>` only. So [`parse`] does not look for `<Global>`;
//! [`global_from_blob`] does. Only `<Zone>`, and `<SpeedupPads>` and
//! `<GravityMul>` under `<GlobalClass>`, are decoded; the rest is named on
//! [`Global`] and `docs/ghidra/functions/psp-pulse-usa/engine.md`.
//!
//! The files are [shortened XML](crate::fexml); [`from_blob`] expands and parses.
//!
//! # Nothing here defaults
//!
//! Every element and attribute the schema lists is **required**, and a missing
//! one is an [`Error`], not a zero: a `mass` quietly arriving as `0.0` produces
//! a ship that behaves oddly and reads as a tuning bug. `"nan"` and `"inf"`,
//! which `f32`'s parser accepts, are rejected too.
//!
//! The `<Class>` blocks go into a fixed-length array indexed by [`SpeedClass`]:
//! a fifth block, a duplicate, an unknown name and a missing one are each a
//! distinct error, and no map iteration order can reach the simulation.
//!
//! # No values live here
//!
//! Per `docs/architecture/adr/0006-no-copyrighted-content.md` this module
//! describes the schema only; the numbers are read from the player's own disc,
//! and test fixtures use invented values. Pulse's eight-team roster moved to
//! `oag_pulse::race::TEAMS` (2026-09-01) as an ADR-0022 title fact.
//!
//! Evidence and confidence: `docs/formats/handling-stats.md`; the subset the
//! force law consumes: `oag_physics::Handling`.

use std::fmt;

use crate::fexml::{self, Node};

mod global;

pub use global::{
    AiShipKill, Collision, ForeignGlobalClass, GLOBAL_ENTRY, Global, GravityMul, Special,
    SpeedupPads, StartBoost, WeaponPad, global_from_blob, parse_global,
};

/// A speed class: a name a title's `handlingstats.xml` authors, as data.
///
/// **A class is its authored name, not a variant of a four-wide enum.** The
/// discs author more than four of them - Pure a fifth `VECTOR` under Venom,
/// 2048 a `SUPERPHANTOM` above Phantom - and a closed enum could name neither
/// without inventing a slot in tables the other titles do not have. A value of
/// this type is an index into [`Self::KNOWN`], the names any measured title
/// authors in one slowest-first order; a title's own ladder is the subset its
/// files carry (`oag_title::SpeedClasses`), and a lookup goes by the name.
///
/// # What is still four wide, and why
///
/// Pulse's census rungs [`Self::ALL`] (`VENOM`..`PHANTOM`) are the four every
/// per-class table in the engine was measured on: the lap counts, the
/// global handling blocks, the AI tables, the weapon speeds. [`Self::slot`]
/// is a rung's place in those four-wide tables and is `None` for a rung the
/// census never covered - which is how a table says "unmeasured for this
/// class" instead of inventing a fifth entry.
///
/// The type orders by [`Self::KNOWN`]'s position, slowest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpeedClass {
    rank: u8,
}

impl SpeedClass {
    /// Pure's fifth rung, under Venom.
    pub const VECTOR: Self = Self { rank: 0 };
    /// Slowest of Pulse's four.
    pub const VENOM: Self = Self { rank: 1 };
    /// Second of Pulse's four.
    pub const FLASH: Self = Self { rank: 2 };
    /// Third of Pulse's four.
    pub const RAPIER: Self = Self { rank: 3 };
    /// Fastest of Pulse's four.
    pub const PHANTOM: Self = Self { rank: 4 };
    /// 2048's rung above Phantom, spelled `SUPERPHANTOM` in its files.
    pub const SUPER_PHANTOM: Self = Self { rank: 5 };

    /// Every rung any measured title authors, slowest first, spelled as the
    /// XML spells them. A later file may extend this list; nothing indexes a
    /// fixed table by a position in it.
    pub const KNOWN: [Self; 6] = [
        Self::VECTOR,
        Self::VENOM,
        Self::FLASH,
        Self::RAPIER,
        Self::PHANTOM,
        Self::SUPER_PHANTOM,
    ];

    /// The four rungs every per-class table was measured on, slowest first.
    /// [`Self::slot`] is the position in this list.
    pub const ALL: [Self; 4] = [Self::VENOM, Self::FLASH, Self::RAPIER, Self::PHANTOM];

    const NAMES: [&'static str; 6] = [
        "VECTOR",
        "VENOM",
        "FLASH",
        "RAPIER",
        "PHANTOM",
        "SUPERPHANTOM",
    ];

    /// The `name` attribute the XML uses.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        Self::NAMES[usize::from(self.rank)]
    }

    /// Parses the XML's `name` attribute, case-insensitively, for any rung a
    /// measured title authors.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::KNOWN
            .into_iter()
            .find(|class| class.as_str().eq_ignore_ascii_case(name))
    }

    /// Like [`Self::named`] but only for the four census rungs: a name outside
    /// [`Self::ALL`] is `None`. For a caller whose table is four wide and has
    /// no entry for a fifth.
    #[must_use]
    pub fn census(name: &str) -> Option<Self> {
        Self::named(name).filter(|class| class.slot().is_some())
    }

    /// [`Self::slot`] for a caller whose class already came through
    /// [`Self::census`] or [`Self::ALL`].
    ///
    /// # Panics
    ///
    /// On a rung outside [`Self::ALL`]; such a caller should ask [`Self::slot`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self.slot() {
            Some(slot) => slot,
            None => panic!("a rung outside SpeedClass::ALL has no slot in the census tables"),
        }
    }

    /// Where this rung sits in the four-wide census tables, `None` for a rung
    /// outside [`Self::ALL`].
    #[must_use]
    pub const fn slot(self) -> Option<usize> {
        match self.rank {
            1..=4 => Some(self.rank as usize - 1),
            _ => None,
        }
    }
}

impl fmt::Display for SpeedClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Something wrong with a `handlingstats.xml` document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The blob could not be expanded out of its shortened form.
    Expand(fexml::Error),
    /// A required element is absent.
    MissingElement {
        /// The element that was looked for.
        element: &'static str,
    },
    /// A required attribute is absent. Never defaulted: see the module docs.
    MissingAttribute {
        element: &'static str,
        attribute: &'static str,
    },
    /// An attribute is present but not a finite number (unparseable, or `NaN`/
    /// infinity, which the simulation must not see).
    NotANumber {
        element: &'static str,
        attribute: &'static str,
        value: String,
    },
    /// A `<Class name>` that is not one of the four speed classes.
    UnknownClass {
        /// What was found.
        name: String,
    },
    /// Two `<Class>` blocks claim the same speed class.
    DuplicateClass {
        /// The class named twice.
        class: SpeedClass,
    },
    /// One of the four speed classes has no `<Class>` block.
    MissingClass {
        /// The class with no block.
        class: SpeedClass,
    },
    /// Two `<GlobalClass>` blocks claim the same speed class.
    DuplicateGlobalClass {
        /// The class named twice.
        class: SpeedClass,
    },
    /// One of the four speed classes has no `<GlobalClass>` block.
    MissingGlobalClass {
        /// The class with no block.
        class: SpeedClass,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Expand(e) => write!(f, "expanding shortened XML: {e}"),
            Self::MissingElement { element } => write!(f, "no <{element}> element"),
            Self::MissingAttribute { element, attribute } => {
                write!(f, "<{element}> has no {attribute} attribute")
            }
            Self::NotANumber {
                element,
                attribute,
                value,
            } => write!(
                f,
                "<{element}> {attribute}=\"{value}\" is not a finite number"
            ),
            Self::UnknownClass { name } => write!(f, "unknown speed class \"{name}\""),
            Self::DuplicateClass { class } => write!(f, "two <Class> blocks named {class}"),
            Self::MissingClass { class } => write!(f, "no <Class> block for {class}"),
            Self::DuplicateGlobalClass { class } => {
                write!(f, "two <GlobalClass> blocks named {class}")
            }
            Self::MissingGlobalClass { class } => write!(f, "no <GlobalClass> block for {class}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Expand(e) => Some(e),
            _ => None,
        }
    }
}

impl From<fexml::Error> for Error {
    fn from(value: fexml::Error) -> Self {
        Self::Expand(value)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

mod cameras;
mod names;
mod pilot_assist;
mod speed_pad;
mod weapon_set;

pub use cameras::{AirbrakeGraphics, BonnetCamera, Camera, ExternalCamera};
pub use names::{SHIP_DIR, entry_name, entry_name_in};
pub use pilot_assist::{Assist, PilotAssist, SteerAssist};
pub use speed_pad::SpeedPad;
pub use weapon_set::WeaponSet;

/// Hull dimensions and the shield pool. `<Misc/>`. Per ship, shared by all four
/// `<Class>` blocks.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Misc {
    /// Hull height, and so the box half-extent used for contact generation.
    pub height: f32,
    /// Hull length. Also sets where the two hover probes sit.
    pub length: f32,
    /// Shield pool. **A bulk default for all three difficulty slots**; see
    /// [`Misc::shield_for`].
    pub shield: f32,
    /// Shield pool on easy, overriding [`Self::shield`] for that slot.
    pub easyshield: Option<f32>,
    /// Shield pool on medium. **No shipped file authors it**; the PS2 parser
    /// accepts it, so this does.
    pub mediumshield: Option<f32>,
    /// Shield pool on the hard skill level. Also authored nowhere.
    pub hardshield: Option<f32>,
    /// Hull width.
    pub width: f32,
    /// Fore/aft mass bias.
    pub weight_distribution: Option<f32>,
}

impl Misc {
    const ELEMENT: &'static str = "Misc";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            height: number(node, e, "height")?,
            length: number(node, e, "length")?,
            shield: number(node, e, "shield")?,
            easyshield: optional_number(node, e, "easyshield")?,
            mediumshield: optional_number(node, e, "mediumshield")?,
            hardshield: optional_number(node, e, "hardshield")?,
            width: number(node, e, "width")?,
            weight_distribution: optional_number(node, e, "weight_distribution")?,
        })
    }

    /// The pool for a skill level, `0` easy through `2` hard.
    ///
    /// **Three slots, not two.** `HandlingXml_ParseMisc` (`0x0014db08` in PS2
    /// `SCES_547.48`) writes the three to `0x84`/`0x88`/`0x8c` and plain `shield`
    /// to all three; PSP `Ship_SetShield` indexes that range as `0x84 + skill *
    /// 4`. Writer on one binary, reader on the other: confidence 88,
    /// `docs/ghidra/functions/psp-pulse-usa/shield.md`.
    ///
    /// Out-of-range skill clamps to hard: the index comes from a race option and
    /// the original reads three words whatever is in it.
    #[must_use]
    pub fn shield_for(&self, skill: u8) -> f32 {
        match skill {
            0 => self.easyshield.unwrap_or(self.shield),
            1 => self.mediumshield.unwrap_or(self.shield),
            _ => self.hardshield.unwrap_or(self.shield),
        }
    }
}

/// Zone mode's speed law and reward. `<Zone start increment recharge/>`.
///
/// Under `<Handling><Global>`, a sibling of `<Stats>`. `Handling_ParseStats`
/// (`0x0883a2f0`) dispatches `<Global>` to `Xml_ReadGlobalSettings`
/// (`0x0883a970`), where these are read. Confidence **84**.
///
/// The speeds land in `g_autospeed_base` (`0x08b36be0`) and `g_autospeed_step`
/// (`0x08b36be4`); `Ship_UpdateEngine`'s four-corner branch reads `base + step *
/// (float)(uint32)zone`. `recharge` goes to `0x08b34360` and is added to the
/// shield when a zone is completed without contact.
///
/// **Global despite living in a per-team file.** All eight teams carry a copy
/// and nothing makes them agree; a disagreement is a fact worth surfacing, not
/// averaging.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Zone {
    /// The target speed at zone zero.
    pub start: f32,
    /// Added to that target for every zone survived.
    pub increment: f32,
    /// Shield restored for a zone completed with no contact.
    pub recharge: f32,
}

impl Zone {
    const ELEMENT: &'static str = "Zone";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            start: number(node, e, "start")?,
            increment: number(node, e, "increment")?,
            recharge: number(node, e, "recharge")?,
        })
    }
}

/// The four bars on the ship-select screen. `<FE speed thrust handling shield/>`.
///
/// **Presentation only**: nothing in the simulation may read them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fe {
    pub speed: f32,
    pub thrust: f32,
    pub handling: f32,
    pub shield: f32,
}

impl Fe {
    const ELEMENT: &'static str = "FE";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            speed: number(node, e, "speed")?,
            thrust: number(node, e, "thrust")?,
            handling: number(node, e, "handling")?,
            shield: number(node, e, "shield")?,
        })
    }
}

/// How far and how fast the cockpit view and the drawn hull lean into a steer.
/// `<Tilt internalSpeed internalAmount shipSpeed shipAmount/>`.
///
/// Wipeout HD's `<Stats>` authors it (and 2048's and Omega's); Pulse and Pure do not, their
/// gains being code literals. HD's parser (`0x000c596c`-`0x000c5ab0`) stores the four at the
/// team block's `+0x10` (`internalAmount`), `+0x14` (`internalSpeed`), `+0x18` (`shipAmount`)
/// and `+0x1c` (`shipSpeed`); read live as `[1.4, 7.0, 1.4, 6.0]` on Feisar.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tilt {
    /// The cockpit view's follower rate, per second.
    pub internal_speed: f32,
    /// The cockpit view's gain on the stick.
    pub internal_amount: f32,
    /// The drawn hull's follower rate, per second.
    pub ship_speed: f32,
    /// The drawn hull's gain on the stick.
    pub ship_amount: f32,
}

impl Tilt {
    const ELEMENT: &'static str = "Tilt";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            internal_speed: number(node, e, "internalSpeed")?,
            internal_amount: number(node, e, "internalAmount")?,
            ship_speed: number(node, e, "shipSpeed")?,
            ship_amount: number(node, e, "shipAmount")?,
        })
    }
}

/// `<BespokeStats><Weapons number_of_rockets number_of_mines .../></BespokeStats>`: the craft's
/// own weapon counts.
///
/// 2048 and Omega author it per craft (Agility 2 rockets and 4 mines, Speed 1 and 3); Pulse,
/// Pure and HD do not (their executables carry neither attribute string). The values are
/// kept as written: the executable truncates and clamps them
/// (`oag_weapons::armament::CraftArmament::from_authored`), and an attribute the file leaves out
/// stays `None` so the default is the reader's, not the parser's.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Weapons {
    /// `number_of_rockets`, absent on a craft that fires the default volley.
    pub number_of_rockets: Option<f32>,
    /// `number_of_mines`, absent on a craft that lays the default cluster.
    pub number_of_mines: Option<f32>,
    /// `gift_cannon_time`: seconds between the heavy Cannon rounds a craft is handed with no
    /// pad (2048 and Omega's Qirex prototype alone).
    pub gift_cannon_time: Option<f32>,
    /// `can_absorb`: `false` for a craft whose absorb pays nothing (2048 and Omega's Auricom
    /// prototype). The executable reads it as a string compare against `"true"`, so any other
    /// written value is `false`; an attribute left out is `None` and the craft absorbs.
    pub can_absorb: Option<bool>,
    /// `weapon_damage_multiplier`: scales the damage this craft's weapons do to another craft
    /// (0.8 to 0.95 on four of 2048's prototypes); left out, `1`.
    pub weapon_damage_multiplier: Option<f32>,
    /// `weapon_slow_down_multiplier`: scales the slowdown this craft takes from weapon hits
    /// (`0` on Auricom's prototype); left out, `1`.
    pub weapon_slow_down_multiplier: Option<f32>,
    /// `weapon_blast_force_multiplier`: scales the push this craft takes from a blast (`0` on
    /// Auricom's prototype); left out, `1`.
    pub weapon_blast_force_multiplier: Option<f32>,
}

impl Weapons {
    const ELEMENT: &'static str = "Weapons";
    /// The element the line sits in: `<Stats><BespokeStats><Weapons/></BespokeStats></Stats>`.
    const PARENT: &'static str = "BespokeStats";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            number_of_rockets: optional_number(node, e, "number_of_rockets")?,
            number_of_mines: optional_number(node, e, "number_of_mines")?,
            gift_cannon_time: optional_number(node, e, "gift_cannon_time")?,
            can_absorb: node.value("can_absorb").map(|v| v.trim() == "true"),
            weapon_damage_multiplier: optional_number(node, e, "weapon_damage_multiplier")?,
            weapon_slow_down_multiplier: optional_number(node, e, "weapon_slow_down_multiplier")?,
            weapon_blast_force_multiplier: optional_number(
                node,
                e,
                "weapon_blast_force_multiplier",
            )?,
        })
    }
}

/// Engine response. `<Engine accelcap amount falloff gain turbo/>`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Engine {
    /// Ceiling on accumulated acceleration.
    pub accelcap: f32,
    /// Thrust magnitude.
    pub amount: f32,
    /// Per-second decay of the thrust ramp.
    pub falloff: f32,
    /// Per-second rise of the thrust ramp.
    pub gain: f32,
    /// Turbo multiplier.
    pub turbo: f32,
}

impl Engine {
    const ELEMENT: &'static str = "Engine";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            accelcap: number(node, e, "accelcap")?,
            amount: number(node, e, "amount")?,
            falloff: number(node, e, "falloff")?,
            gain: number(node, e, "gain")?,
            turbo: number(node, e, "turbo")?,
        })
    }
}

/// Braking response. `<Brakes amount falloff gain/>`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Brakes {
    /// Brake magnitude.
    pub amount: f32,
    /// Per-second decay of the brake ramp.
    pub falloff: f32,
    /// Per-second rise of the brake ramp.
    pub gain: f32,
}

impl Brakes {
    const ELEMENT: &'static str = "Brakes";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            amount: number(node, e, "amount")?,
            falloff: number(node, e, "falloff")?,
            gain: number(node, e, "gain")?,
        })
    }
}

/// Steering response. `<Turning amount falloff gain/>`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Turning {
    /// Yaw authority.
    pub amount: f32,
    /// Per-second decay of the steering ramp.
    pub falloff: f32,
    /// Per-second rise of the steering ramp.
    pub gain: f32,
}

impl Turning {
    const ELEMENT: &'static str = "Turning";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            amount: number(node, e, "amount")?,
            falloff: number(node, e, "falloff")?,
            gain: number(node, e, "gain")?,
        })
    }
}

/// Airbrake response. `<Airbrake amount drag falloff gain turn slidegrip sideshift/>`.
///
/// All seven names were recovered twice independently, from this XML and from
/// the parameter block at `+0xd8` in the PSP executable.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Airbrake {
    /// A lateral force gain, **not** a drag, despite the name.
    pub amount: f32,
    /// Feeds the forward slide term.
    pub drag: f32,
    /// Per-second decay toward the analog input.
    pub falloff: f32,
    /// Per-second rise toward the analog input.
    pub gain: f32,
    /// Feeds body-local angular acceleration directly.
    pub turn: f32,
    /// Percent of lateral grip retained at full airbrake.
    pub slidegrip: f32,
    /// One-shot lateral impulse.
    pub sideshift: Option<f32>,
}

impl Airbrake {
    const ELEMENT: &'static str = "Airbrake";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            amount: number(node, e, "amount")?,
            drag: number(node, e, "drag")?,
            falloff: number(node, e, "falloff")?,
            gain: number(node, e, "gain")?,
            turn: number(node, e, "turn")?,
            slidegrip: number(node, e, "slidegrip")?,
            sideshift: optional_number(node, e, "sideshift")?,
        })
    }
}

/// Antigravity and suspension.
/// `<Antigrav grip_air grip_ground landing_rebound rebound rebound_jump_time ride_height/>`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Antigrav {
    /// Lateral grip coefficient while airborne.
    pub grip_air: f32,
    /// Lateral grip coefficient while grounded.
    pub grip_ground: f32,
    /// Replaces [`Self::rebound`] for a short window after touchdown.
    pub landing_rebound: f32,
    /// Scales suspension damping only, never the spring.
    pub rebound: f32,
    /// Unused by the recovered force law; carried because the XML has it.
    pub rebound_jump_time: f32,
    /// The raycast length for the hover probes. **Not a target height**: it
    /// never appears in the force law; the settled height is emergent.
    pub ride_height: f32,
}

impl Antigrav {
    const ELEMENT: &'static str = "Antigrav";

    /// Reads the block, taking the two attributes a classless file may leave out from
    /// `unauthored` when it is given; without it every attribute is required.
    fn from_node_or(node: &Node, unauthored: Option<Unauthored>) -> Result<Self> {
        let e = Self::ELEMENT;
        let or = |attribute: &'static str, fallback: Option<f32>| match fallback {
            Some(value) => Ok(optional_number(node, e, attribute)?.unwrap_or(value)),
            None => number(node, e, attribute),
        };
        Ok(Self {
            grip_air: number(node, e, "grip_air")?,
            grip_ground: number(node, e, "grip_ground")?,
            landing_rebound: or(
                "landing_rebound",
                unauthored.map(|block| block.landing_rebound),
            )?,
            rebound: number(node, e, "rebound")?,
            rebound_jump_time: or(
                "rebound_jump_time",
                unauthored.map(|block| block.rebound_jump_time),
            )?,
            ride_height: number(node, e, "ride_height")?,
        })
    }
}

/// What a title's engine holds for the `<Antigrav>` attributes a classless file leaves out.
///
/// Wipeout HD's `Data\Ships\Zone\handlingstats.xml` authors no `landing_rebound` and no
/// `rebound_jump_time`; HD's block reader then leaves the stats block's constructed values in
/// place. The numbers are the title's, so the caller passes them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unauthored {
    /// `<Antigrav landing_rebound>` where the file has none.
    pub landing_rebound: f32,
    /// `<Antigrav rebound_jump_time>` where the file has none.
    pub rebound_jump_time: f32,
}

/// Mass and the three gravity values.
/// `<Physical flight_gravity mass normal_gravity track_gravity/>`.
///
/// Names also recovered twice: the PSP block at `+0xf8` holds `normal_gravity`,
/// `flight_gravity`, `track_gravity` in that order.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Physical {
    /// Gravity applied while airborne.
    pub flight_gravity: f32,
    /// Ship mass.
    pub mass: f32,
    /// Gravity along world down.
    pub normal_gravity: f32,
    /// Gravity along the track's own up axis, which makes inversions work.
    pub track_gravity: f32,
}

impl Physical {
    const ELEMENT: &'static str = "Physical";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            flight_gravity: number(node, e, "flight_gravity")?,
            mass: number(node, e, "mass")?,
            normal_gravity: number(node, e, "normal_gravity")?,
            track_gravity: number(node, e, "track_gravity")?,
        })
    }
}

/// Pitch response. `<pitch pitch_air pitch_ground pitch_damping antigrav_height_adjust/>`.
///
/// The element name is lower case on PSP and capitalised on PS2, the only
/// element the releases spell differently. Lookup is case-insensitive.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pitch {
    /// Pitch authority while airborne.
    pub pitch_air: f32,
    /// Pitch authority while grounded.
    pub pitch_ground: f32,
    /// Pitch rate damping.
    pub pitch_damping: f32,
    /// Offset applied to the hover target height.
    pub antigrav_height_adjust: f32,
}

impl Pitch {
    const ELEMENT: &'static str = "pitch";

    fn from_node(node: &Node) -> Result<Self> {
        let e = Self::ELEMENT;
        Ok(Self {
            pitch_air: number(node, e, "pitch_air")?,
            pitch_ground: number(node, e, "pitch_ground")?,
            pitch_damping: number(node, e, "pitch_damping")?,
            antigrav_height_adjust: number(node, e, "antigrav_height_adjust")?,
        })
    }
}

/// One speed class's worth of tunables: a whole `<Class>` block.
///
/// Not `Copy`: [`Self::raw_name`] carries a rung with no enum variant (Pure
/// ships a fifth class below Pulse's slowest).
#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    /// Which of Pulse's four this is, or `None` for a rung outside that ladder.
    pub name: Option<SpeedClass>,
    /// The `name` attribute as written; the only handle on a rung [`SpeedClass`]
    /// cannot name.
    pub raw_name: String,
    /// `<Engine/>`.
    pub engine: Engine,
    /// `<Brakes/>`.
    pub brakes: Brakes,
    /// `<Turning/>`.
    pub turning: Turning,
    /// `<Airbrake/>`.
    pub airbrake: Airbrake,
    /// `<Antigrav/>`.
    pub antigrav: Antigrav,
    /// `<Physical/>`.
    pub physical: Physical,
    /// `<pitch/>`, when the file authors one.
    ///
    /// **`None` on Pure, which omits it from every `<Class>` on both pressings**
    /// (`crates/pure/tests/handling_schema_ground_truth.rs`). A block a file does
    /// not author is a fact about that file; `Option` states it rather than
    /// returning a zeroed struct that reads like authored data.
    ///
    /// Unlike `fe`, this is **not** presentation: it feeds `oag_physics::Pitch`.
    /// What a ship with no pitch does is not decided here:
    /// `oag_gameplay::handling::handling_for` substitutes a stand-in and says
    /// which, because a number is a claim about a *title*. See [ADR-0022].
    ///
    /// [ADR-0022]: https://github.com/topaxi/OpenAntiGrav/blob/main/docs/architecture/adr/0022-title-packages.md
    pub pitch: Option<Pitch>,
    /// `<Assist/>`, 2048's per-ship Pilot Assist (its Normal level), `None` where
    /// the file authors none (Pulse, Pure, HD).
    pub assist: Option<Assist>,
}

impl Class {
    const ELEMENT: &'static str = "Class";

    fn from_node(name: SpeedClass, node: &Node) -> Result<Self> {
        Self::parse(Some(name), name.as_str(), node)
    }

    /// A `<Class>` block whose `name` is outside [`SpeedClass`].
    fn from_node_named(raw_name: &str, node: &Node) -> Result<Self> {
        Self::parse(None, raw_name, node)
    }

    /// The blocks a classless `<Stats>` authors directly, as the class `raw_name`.
    fn parse_classless(raw_name: &str, stats: &Node, unauthored: Unauthored) -> Result<Self> {
        let name = SpeedClass::census(raw_name);
        Self::parse_or(name, raw_name, stats, Some(unauthored))
    }

    fn parse(name: Option<SpeedClass>, raw_name: &str, node: &Node) -> Result<Self> {
        Self::parse_or(name, raw_name, node, None)
    }

    fn parse_or(
        name: Option<SpeedClass>,
        raw_name: &str,
        node: &Node,
        unauthored: Option<Unauthored>,
    ) -> Result<Self> {
        Ok(Self {
            name,
            raw_name: raw_name.to_string(),
            engine: Engine::from_node(child(node, Engine::ELEMENT)?)?,
            brakes: Brakes::from_node(child(node, Brakes::ELEMENT)?)?,
            turning: Turning::from_node(child(node, Turning::ELEMENT)?)?,
            airbrake: Airbrake::from_node(child(node, Airbrake::ELEMENT)?)?,
            antigrav: Antigrav::from_node_or(child(node, Antigrav::ELEMENT)?, unauthored)?,
            physical: Physical::from_node(child(node, Physical::ELEMENT)?)?,
            // Absent from every Pure `<Class>`. A *malformed* one still fails:
            // `transpose` propagates a parse error, so a typo cannot pass as an
            // older schema.
            pitch: node
                .children_named(Pitch::ELEMENT)
                .next()
                .map(Pitch::from_node)
                .transpose()?,
            assist: Assist::from_class(node)?,
        })
    }
}

/// One team's whole `handlingstats.xml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    /// The `<Stats team>` attribute, as written.
    pub team: String,
    /// `<InternalCamera/>`: the cockpit view.
    pub internal_camera: Camera,
    /// `<BackwardCamera/>`: the look-behind view.
    pub backward_camera: Camera,
    /// `<BonnetCamera/>`.
    pub bonnet_camera: BonnetCamera,
    /// `<ExternalCameraFar/>`.
    pub external_camera_far: ExternalCamera,
    /// `<ExternalCameraClose/>`.
    pub external_camera_close: ExternalCamera,
    /// `<AirbrakeGraphics/>`.
    pub airbrake_graphics: AirbrakeGraphics,
    /// `<Misc/>`, shared by all four classes.
    pub misc: Misc,
    /// `<FE/>`: the ship-select bars, when the file has them.
    ///
    /// `None` on Pure, which omits the element. Presentation only. Found by
    /// pointing the parser at a real Pure file; the full delta is in
    /// `docs/formats/pure-status.md` and
    /// `crates/pure/tests/handling_schema_ground_truth.rs`.
    pub fe: Option<Fe>,
    /// `<Tilt/>`: the steering lean's gains, when the file authors them (HD, 2048, Omega).
    pub tilt: Option<Tilt>,
    /// `<BespokeStats><Weapons/>`: the craft's rocket and mine counts, when the file authors the
    /// element (2048 and Omega's own five teams).
    pub weapons: Option<Weapons>,
    /// `<BespokeStats><WeaponSet/>`: what the craft may be handed; everything where the file
    /// authors none.
    pub weapon_set: WeaponSet,
    /// `<BespokeStats><SpeedPad/>`: the pad counter only 2048's Feisar prototype authors.
    pub speed_pad: Option<SpeedPad>,
    /// `<BespokeStats><Misc eliminator_flip_time/>`: how long this craft's Eliminator half turn
    /// takes, seconds. `None` where the file authors none, which leaves the title's default
    /// (`docs/ghidra/functions/ps3-hdfury-eu/eliminator-flip.md`, "Per title").
    pub eliminator_flip_time: Option<f32>,
    /// `<BespokeStats><Misc camera_shake_multiplier/>`: what the craft multiplies every camera
    /// shake's size by. `None` where the file authors none, which is `1`
    /// (`docs/ghidra/functions/vita-2048-eu-v104/camera-shake.md`).
    pub camera_shake_multiplier: Option<f32>,
    /// `<BespokeStats><Misc immovability>`: how little a craft is moved by a craft that hits it
    /// (Omega's Qirex `0.4`), `None` where the file authors none (read as `0`)
    /// (`docs/ghidra/functions/ps4-omega-eu/craft-pair-contact.md`).
    pub immovability: Option<f32>,
    /// `<BespokeStats><Misc regenerate_health>`: shield per second a craft regains while racing,
    /// `None` where the file authors none (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`).
    pub regenerate_health: Option<f32>,
    /// `<BespokeStats><Airbrakes auto_airbrakes>`: the airbrake a person's craft gets from full
    /// steer, percent, `None` where the file authors none
    /// (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`).
    pub auto_airbrakes: Option<f32>,
    /// `<BespokeStats><Misc auto_thrust>`: a person's craft holds full thrust by itself.
    pub auto_thrust: bool,
    /// `<ManualShieldStats life_time/>`: how long this craft's Shield pickup runs in
    /// 2048's own events, seconds. `None` where the file authors none
    /// (`docs/ghidra/functions/vita-2048-eu-v104/shield.md`, "How long a pickup's Shield lasts").
    pub shield_life_time: Option<f32>,
    /// The `<Class>` blocks, in ladder order, slowest first.
    ///
    /// Look one up with [`Self::class`], which matches on name; indexing by
    /// `SpeedClass as usize` would pick the wrong block in a file whose ladder is
    /// not Pulse's.
    ///
    /// A `Vec` because Pure ships **five** classes, one below Pulse's slowest
    /// (`docs/formats/pure-status.md`). Order is built in ladder order, never
    /// from a hasher; the count is the file's business, so [`Self::class`]
    /// returns an `Option`. Every Pulse file yields four, checkable with
    /// [`Self::has_pulse_class_ladder`].
    pub classes: Vec<Class>,
}

impl Stats {
    /// The block for one of Pulse's four speed classes, if this file has it.
    ///
    /// `None` where the ladder does not reach that far: a different generation
    /// of the format, not a broken file.
    #[must_use]
    pub fn class(&self, class: SpeedClass) -> Option<&Class> {
        self.classes.iter().find(|block| block.name == Some(class))
    }

    /// The block for a rung named as the document spells it, case-insensitively.
    ///
    /// For ladders that are not Pulse's: [`Self::class`] cannot ask for Pure's
    /// `VECTOR` (below `VENOM`, in every race team's file), which is parsed and
    /// kept (see [`Class::raw_name`]). It answers for Pulse's four identically,
    /// since [`Class::from_node`] writes the canonical [`SpeedClass::as_str`]
    /// spelling into `raw_name`.
    ///
    /// `None` means **this file does not author that rung**, not an invitation to
    /// fall back on a neighbour.
    #[must_use]
    pub fn class_named(&self, name: &str) -> Option<&Class> {
        self.classes
            .iter()
            .find(|block| block.raw_name.eq_ignore_ascii_case(name))
    }

    /// The rungs this file authors, in ladder order, as a readable list, for
    /// when [`Self::class_named`] returns `None`: a message naming only the
    /// missing rung sends the reader to the wrong file.
    #[must_use]
    pub fn ladder(&self) -> String {
        self.classes
            .iter()
            .map(|block| block.raw_name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Whether this file carries exactly Pulse's four-class ladder (every Pulse
    /// file does; Pure's carry five).
    #[must_use]
    pub fn has_pulse_class_ladder(&self) -> bool {
        self.classes.len() == SpeedClass::ALL.len()
    }
}

/// Reads an **already expanded** `handlingstats.xml`; use [`from_blob`] for raw
/// archive bytes.
pub fn parse(expanded: &str) -> Result<Stats> {
    parse_with(expanded, None)
}

/// Reads a **classless** `handlingstats.xml`, one whose `<Stats>` authors the per-class blocks
/// (`Engine`, `Brakes`, `Turning`, `Airbrake`, `Antigrav`, `Physical`, `Pitch`) directly, as
/// the one class `class`. The Zone files every title ships are this shape. `unauthored` fills
/// the `<Antigrav>` attributes the file leaves out.
pub fn parse_classless(expanded: &str, class: &str, unauthored: Unauthored) -> Result<Stats> {
    parse_with(expanded, Some((class, unauthored)))
}

/// [`parse_classless`] over an archive blob, expanding it first if needed.
pub fn from_blob_classless(data: &[u8], class: &str, unauthored: Unauthored) -> Result<Stats> {
    if fexml::is_fexml(data) {
        parse_classless(&fexml::expand(data)?, class, unauthored)
    } else {
        parse_classless(
            std::str::from_utf8(data).map_err(|_| fexml::Error::NotText)?,
            class,
            unauthored,
        )
    }
}

fn parse_with(expanded: &str, classless: Option<(&str, Unauthored)>) -> Result<Stats> {
    let root = fexml::parse(expanded);
    let handling = descendant(&root, "Handling").ok_or(Error::MissingElement {
        element: "Handling",
    })?;
    let stats = child(handling, "Stats")?;

    Ok(Stats {
        team: stats
            .value("team")
            .ok_or(Error::MissingAttribute {
                element: "Stats",
                attribute: "team",
            })?
            .trim()
            .to_string(),
        internal_camera: Camera::from_node(child(stats, "InternalCamera")?, "InternalCamera")?,
        backward_camera: Camera::from_node(child(stats, "BackwardCamera")?, "BackwardCamera")?,
        bonnet_camera: BonnetCamera::from_node(child(stats, BonnetCamera::ELEMENT)?)?,
        external_camera_far: ExternalCamera::from_node(
            child(stats, "ExternalCameraFar")?,
            "ExternalCameraFar",
        )?,
        external_camera_close: ExternalCamera::from_node(
            child(stats, "ExternalCameraClose")?,
            "ExternalCameraClose",
        )?,
        airbrake_graphics: AirbrakeGraphics::from_node(child(stats, AirbrakeGraphics::ELEMENT)?)?,
        misc: Misc::from_node(child(stats, Misc::ELEMENT)?)?,
        fe: match stats.children_named(Fe::ELEMENT).next() {
            Some(node) => Some(Fe::from_node(node)?),
            None => None,
        },
        tilt: match stats.children_named(Tilt::ELEMENT).next() {
            Some(node) => Some(Tilt::from_node(node)?),
            None => None,
        },
        weapons: match stats
            .children_named(Weapons::PARENT)
            .find_map(|parent| parent.children_named(Weapons::ELEMENT).next())
        {
            Some(node) => Some(Weapons::from_node(node)?),
            None => None,
        },
        weapon_set: stats
            .children_named(Weapons::PARENT)
            .find_map(|parent| parent.children_named(WeaponSet::ELEMENT).next())
            .map_or_else(WeaponSet::default, WeaponSet::from_node),
        speed_pad: match stats
            .children_named(Weapons::PARENT)
            .find_map(|parent| parent.children_named(SpeedPad::ELEMENT).next())
        {
            Some(node) => Some(SpeedPad::from_node(node)?),
            None => None,
        },
        eliminator_flip_time: match stats
            .children_named(Weapons::PARENT)
            .find_map(|parent| parent.children_named(Misc::ELEMENT).next())
        {
            Some(node) => optional_number(node, Misc::ELEMENT, "eliminator_flip_time")?,
            None => None,
        },
        camera_shake_multiplier: match stats
            .children_named(Weapons::PARENT)
            .find_map(|parent| parent.children_named(Misc::ELEMENT).next())
        {
            Some(node) => optional_number(node, Misc::ELEMENT, "camera_shake_multiplier")?,
            None => None,
        },
        immovability: match stats
            .children_named(Weapons::PARENT)
            .find_map(|parent| parent.children_named(Misc::ELEMENT).next())
        {
            Some(node) => optional_number(node, Misc::ELEMENT, "immovability")?,
            None => None,
        },
        regenerate_health: match stats
            .children_named(Weapons::PARENT)
            .find_map(|parent| parent.children_named(Misc::ELEMENT).next())
        {
            Some(node) => optional_number(node, Misc::ELEMENT, "regenerate_health")?,
            None => None,
        },
        auto_airbrakes: match stats
            .children_named(Weapons::PARENT)
            .find_map(|parent| parent.children_named("Airbrakes").next())
        {
            Some(node) => optional_number(node, "Airbrakes", "auto_airbrakes")?,
            None => None,
        },
        // A string compare against `"true"`, as `can_absorb`'s.
        auto_thrust: stats
            .children_named(Weapons::PARENT)
            .find_map(|parent| parent.children_named(Misc::ELEMENT).next())
            .and_then(|node| node.value("auto_thrust"))
            .is_some_and(|value| value.trim() == "true"),
        shield_life_time: match stats.children_named("ManualShieldStats").next() {
            Some(node) => optional_number(node, "ManualShieldStats", "life_time")?,
            None => None,
        },
        classes: match classless {
            Some((class, unauthored)) => vec![Class::parse_classless(class, stats, unauthored)?],
            None => classes(stats)?,
        },
    })
}

/// Reads an archive blob, expanding it first if needed.
///
/// PSP stores the file as [shortened XML](crate::fexml) with a per-file `<code>`
/// dictionary; PS2 stores plain text beginning `<?xml`, which expanding would
/// fail on. [`fexml::is_fexml`] tells them apart from the leading bytes
/// (`docs/formats/fexml.md`), so callers pass no flag.
pub fn from_blob(data: &[u8]) -> Result<Stats> {
    if fexml::is_fexml(data) {
        parse(&fexml::expand(data)?)
    } else {
        parse(std::str::from_utf8(data).map_err(|_| fexml::Error::NotText)?)
    }
}

/// Collects the `<Class>` blocks, one pass over what the document has, so an
/// extra block, a duplicate and an unknown name are each caught.
fn classes(stats: &Node) -> Result<Vec<Class>> {
    let mut found: [Option<Class>; 4] = [None, None, None, None];
    // Blocks whose `name` is not one of Pulse's four. Pure's fifth class lives
    // here: an unrecognised rung is a different ladder, not a corrupt file.
    let mut extra: Vec<Class> = Vec::new();

    for node in stats.children_named(Class::ELEMENT) {
        let name = node.value("name").ok_or(Error::MissingAttribute {
            element: Class::ELEMENT,
            attribute: "name",
        })?;
        let name = name.trim();
        let Some(class) = SpeedClass::census(name) else {
            extra.push(Class::from_node_named(name, node)?);
            continue;
        };

        let slot = &mut found[class.index()];
        if slot.is_some() {
            return Err(Error::DuplicateClass { class });
        }
        *slot = Some(Class::from_node(class, node)?);
    }

    // A file naming *some* of Pulse's ladder must name all of it; one naming
    // none is another generation's ladder and is kept whole.
    let named = found.iter().filter(|slot| slot.is_some()).count();
    if named == 0 {
        return Ok(extra);
    }
    // Reported in `ALL` order so the message does not depend on document order.
    for class in SpeedClass::ALL {
        if found[class.index()].is_none() {
            return Err(Error::MissingClass { class });
        }
    }

    let mut out: Vec<Class> = found
        .into_iter()
        .map(|class| class.expect("every slot filled above"))
        .collect();
    // Extra rungs follow the recognised ladder so `SpeedClass`'s discriminant
    // stays a valid index into the front.
    out.extend(extra);
    Ok(out)
}

/// The first child element with this name, or a typed error.
fn child<'a>(parent: &'a Node, element: &'static str) -> Result<&'a Node> {
    parent
        .children_named(element)
        .next()
        .ok_or(Error::MissingElement { element })
}

/// The first element with this name anywhere in the tree.
///
/// [`fexml::parse`] returns a synthetic `#document` root, and real files have
/// been seen with and without a wrapper around `<Handling>`.
fn descendant<'a>(node: &'a Node, name: &str) -> Option<&'a Node> {
    if node.name.eq_ignore_ascii_case(name) {
        return Some(node);
    }
    node.children.iter().find_map(|c| descendant(c, name))
}

/// An attribute a *later* schema added, so its absence is a fact about the
/// file's generation, not a defect.
///
/// `Ok(None)` only when the attribute is absent; a present unparseable value is
/// still an error.
fn optional_number(
    node: &Node,
    element: &'static str,
    attribute: &'static str,
) -> Result<Option<f32>> {
    if node.value(attribute).is_none() {
        return Ok(None);
    }
    number(node, element, attribute).map(Some)
}

/// Reads one attribute as a finite `f32`. `"nan"` and `"inf"` parse but are
/// rejected, or they would surface later as a state hash that will not reproduce.
fn number(node: &Node, element: &'static str, attribute: &'static str) -> Result<f32> {
    let raw = node
        .value(attribute)
        .ok_or(Error::MissingAttribute { element, attribute })?;

    let bad = || Error::NotANumber {
        element,
        attribute,
        value: raw.to_string(),
    };
    let parsed: f32 = raw.trim().parse().map_err(|_| bad())?;
    if parsed.is_finite() {
        Ok(parsed)
    } else {
        Err(bad())
    }
}

#[cfg(test)]
mod tests;
