//! The last link: from a cue to the waveforms it plays.
//!
//! [`Bank::sounds`](super::Bank::sounds) walks the *whole* command table, which
//! does not say what `SPEEDUPPAD` sounds like. A cue owns a **contiguous run**
//! of that table; this module finds it.
//!
//! # The rule
//!
//! ```text
//! first command = *(u32 *)(cue + 0x08) / 8
//! command count =  *(u8 *)(cue + 0x04)
//! ```
//!
//! `Scream_StepCommandList` (`0x0898efd8`) reads the cue's `+0x08` as a
//! *pointer*, steps it 8 bytes per command, and ends the list when the program
//! counter passes `*(i8 *)(cue + 4) - 1`. SCREAM fixes the field up from a file
//! offset at load, so on disc it is a **byte offset into the command table,
//! biased by nothing**: dividing by [`COMMAND_LEN`](super::COMMAND_LEN) is the
//! whole of it.
//!
//! That base was picked by enumeration: of seven candidate readings run
//! against every bank on both discs, only this one lands every cue inside the
//! command table. See `docs/formats/psp-audio.md`.
//!
//! # Why the runs tiling is the evidence
//!
//! The cues of a bank partition its command table **exactly** (no gap, no
//! overlap, ending on the last command) on all 83 banks across the PSP and PS2
//! discs. Nothing states that, and a wrong base or stride cannot produce it.
//!
//! The five exceptions have a count of zero and `+0x08` reading `0xfffffff8`.
//! `Scream_StartSound` (`0x0898f864`) refuses them (its `cue + 0x04` must be
//! non-zero), so the runtime's own gate excludes them. See [`Cue::plays`].
//!
//! # What this still returns the whole set for
//!
//! **Which** of a cue's waveforms plays. 623 of the 1,282 playable cues bind
//! one; `.COLLISIONS` binds fifteen. The choosing opcode (`0x19`) is decoded
//! and corroborated on HD and PSP (`docs/ghidra/functions/psp-pulse-usa/sound.md`'s
//! `Scream_OpAlternate`): a random draw per play that never repeats the
//! previous pick. `oag_sound::sfx::Banks::pick` implements it;
//! [`Bank::cue_sounds`] returns the whole set in command order because the
//! draw is a *runtime* choice the caller makes on every play.

use super::{Bank, COMMAND_LEN, CUE_LEN, Sound};

/// The descriptor block's version word on a Wipeout 2048 bank.
const HASHED_VERSION: u32 = 5;

/// Where a hashed name table's first record sits in the name block.
const HASHED_FIRST: usize = 0x14;

const HASHED_ENTRY_LEN: usize = 16;

/// The hash a Vita bank's name table is keyed by: FNV-1, **seeded with zero**.
///
/// `h = h * 0x01000193 ^ byte` per byte, from `h = 0`, not FNV's offset basis.
/// `FUN_81352b9c` on the v1.04 executable hashes names this way. The 32 names
/// of the engine tables and weapons bank, checked against `shipHD.bnk`,
/// `Ship_NGP_Zone.bnk` and `Weapons_NGP.bnk`, all land on a record whose cue is
/// the one the `xfship_*.xfx` layers play.
#[must_use]
pub fn name_hash(name: &str) -> u32 {
    name.bytes()
        .fold(0u32, |h, b| h.wrapping_mul(0x0100_0193) ^ u32::from(b))
}

/// [`Cue::flags`]: the cue has an instance limit.
pub const LIMITED: u16 = 0x08;
/// [`Cue::flags`]: at the limit, the quietest copy is cut.
pub const CUT_QUIETEST: u16 = 0x10;
/// [`Cue::flags`]: at the limit, the oldest copy is cut.
pub const CUT_OLDEST: u16 = 0x20;

/// How many copies of a cue may sound at once, and which gives way to one more.
///
/// Counted over the whole game, not per emitter: every live handler that plays this cue
/// record and is not already stopping
/// (`docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstanceLimit {
    /// The most copies at once. Zero refuses every start.
    pub copies: i8,
    /// Whether the quietest copy may be cut, which goes before [`Self::cut_oldest`].
    pub cut_quietest: bool,
    /// Whether the oldest copy may be cut. With neither, a start at the limit is refused.
    pub cut_oldest: bool,
}

/// How the player of a bank applies its cues' [`InstanceLimit`]s. Not a field of the file: the
/// routines differ by build (`docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md`,
/// "The other titles").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitRule {
    /// The quietest copy gives way only to a strictly louder newcomer.
    pub quietest_needs_louder: bool,
    /// A copy that is stopping still counts.
    pub counts_stopping: bool,
    /// A child cue's own limit is asked when its parent starts it.
    pub children_asked: bool,
}

impl LimitRule {
    /// The Vita's routine, which every [hashed](super::Bank::is_hashed) bank is played by.
    pub const VITA: Self = Self {
        quietest_needs_louder: false,
        counts_stopping: false,
        children_asked: true,
    };
}

/// A cue: one playable sound, and the run of commands that plays it.
///
/// Reached by index from the name table ([`Bank::sound_names`]) or by name
/// through [`Bank::cue_named`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cue {
    /// Index into the bank's 12-byte cue table.
    pub index: u16,
    /// Index of this cue's first command in the command table.
    pub first_command: usize,
    /// How many commands the cue owns, from `+0x04`.
    ///
    /// Zero means the runtime will not play it - see [`Cue::plays`].
    pub commands: usize,
    /// The cue's `+0x06` flags word.
    ///
    /// [`LIMITED`], [`CUT_QUIETEST`] and [`CUT_OLDEST`] say what its instance limit
    /// does ([`Cue::instance_limit`]). `0x4000` is set on every play, and `0x2` ends the
    /// cue's own earlier copies before it starts; the rest is unread, so this is the raw word.
    pub flags: u16,
    /// The cue's `+0x05` as stored, one signed byte: how many copies may sound at once.
    /// Read only where [`Self::flags`] has [`LIMITED`]; see [`Cue::instance_limit`].
    pub copies: i8,
    /// The cue's `+0x08` as stored, before the division.
    ///
    /// Kept so a survey can see the `0xfffffff8` an empty cue carries without
    /// re-reading the table.
    pub raw: u32,
    /// The cue's own authored volume, `+0x00`, one signed byte.
    ///
    /// `Scream_StartSound` (`0x0898f864`) reads it as the fallback for the
    /// voice's `+0xc` field (the term `Scream_PanVolumePair` (`0x08995a9c`)
    /// squares) when the caller passes `-1`, as every traced call site does
    /// (PPSSPP breakpoint on `Scream_StartSound`: 20/20 hits read `-1`; the
    /// voice's `+0xc` matched this byte on every hit). See
    /// `docs/ghidra/functions/psp-pulse-usa/positional-audio.md`'s
    /// "`Scream_PanVolumePair`'s four terms".
    ///
    /// **The `-1..=-5` sentinel codes documented there are not decoded.** All
    /// 582 cues on the 36 PSP USA banks read `20..=127`, so a bank using a
    /// sentinel would read this field wrong rather than erroring.
    pub volume: i8,
    /// The record's volume group, `+0x01`. On Wipeout 2048 the byte is the group a voice's
    /// level is multiplied by: `userN` of the title's `ParameterMaps` is group `N + 2`, `1` is
    /// music, and `0` follows the effects slider alone
    /// (`docs/ghidra/functions/vita-2048-eu-v104/group-volumes.md`). Other titles' playback
    /// ignores it.
    pub group: u8,
}

impl Cue {
    /// Whether `Scream_StartSound` would play this cue at all: `cue + 0x04` must
    /// be non-zero, and `Scream_StepCommandList` ends the list at `count - 1`.
    /// Five cues on the two discs have a zero count and `0xfffffff8` at `+0x08`.
    #[must_use]
    pub fn plays(&self) -> bool {
        self.commands > 0
    }

    /// The cue's instance limit, or `None` where the record does not set [`LIMITED`] and
    /// any number of copies may sound.
    #[must_use]
    pub fn instance_limit(&self) -> Option<InstanceLimit> {
        (self.flags & LIMITED != 0).then_some(InstanceLimit {
            copies: self.copies,
            cut_quietest: self.flags & CUT_QUIETEST != 0,
            cut_oldest: self.flags & CUT_OLDEST != 0,
        })
    }

    /// The half-open range of command indices this cue owns.
    #[must_use]
    pub fn range(&self) -> std::ops::Range<usize> {
        self.first_command..self.first_command + self.commands
    }
}

impl Bank<'_> {
    /// The cue at `index`, or `None` past [`Bank::cue_count`](Bank).
    /// The run is **not** bounds-checked against the command table here, so a
    /// cue that overruns can be seen; [`Bank::cue_sounds`] filters. Every cue on
    /// both discs is in range.
    #[must_use]
    pub fn cue(&self, index: u16) -> Option<Cue> {
        let at = usize::from(index) * CUE_LEN;
        let record = self.cues.get(at..)?.get(..CUE_LEN)?;
        let raw = self.order.u32(record, 0x08);
        Some(Cue {
            index,
            // The count gates whether the offset means anything: an empty
            // cue's `0xfffffff8` divides to an index nothing reads.
            first_command: raw as usize / COMMAND_LEN,
            commands: usize::from(record[0x04]),
            flags: self.order.u16(record, 0x06),
            copies: record[0x05] as i8,
            raw,
            volume: record[0x00] as i8,
            group: record[0x01],
        })
    }

    /// A hash of the bank's cue table, which tells one bank's cues from another's by index: a
    /// Vita bank need not carry a name ([`Bank::name`] is empty on `Weapons_NGP.bnk` and
    /// `Ship_NGP.bnk`).
    #[must_use]
    pub fn cue_table_hash(&self) -> u32 {
        self.cues
            .iter()
            .fold(0u32, |h, &b| h.wrapping_mul(0x0100_0193) ^ u32::from(b))
    }

    /// Every cue in the bank, in table order.
    #[must_use]
    pub fn cues(&self) -> Vec<Cue> {
        (0..self.cue_count).filter_map(|i| self.cue(i)).collect()
    }

    /// The cue a name resolves to, exactly as `Scream_FindSoundInBank` would.
    /// The comparison is the runtime's 16-byte `memcmp`, so the name is matched
    /// whole and **`"COLLISIONS"` does not find `".COLLISIONS"`**. The leading
    /// dot marks a child sound in SCREAM's error strings; stripping it would
    /// resolve a name the original rejects.
    ///
    /// A Vita bank ([`Bank::is_hashed`]) keys its table by [`name_hash`] and has
    /// no 16-byte names, so this finds nothing there on purpose:
    /// [`Bank::cue_named_or_hashed`] serves the one caller whose hashed binding
    /// is measured. Resolving every 2048 cue by hash played cues with unchecked
    /// triggers (a perfect-lap announcement mid-lap, and noise; 2026-10-05).
    #[must_use]
    pub fn cue_named(&self, name: &str) -> Option<Cue> {
        self.sound_names()
            .into_iter()
            .find(|entry| entry.name == name)
            .and_then(|entry| self.cue(entry.cue))
    }

    /// [`Bank::cue_named`], and on a [hashed](Bank::is_hashed) bank the cue
    /// whose name hashes to `name` by [`name_hash`].
    ///
    /// Only the crossfade engine uses this; its hashed names are checked
    /// against the cues the `xfship_*.xfx` layers play.
    #[must_use]
    pub fn cue_named_or_hashed(&self, name: &str) -> Option<Cue> {
        if self.is_hashed() {
            return self.cue_by_hash(name_hash(name)).and_then(|c| self.cue(c));
        }
        self.cue_named(name)
    }

    /// Whether the name table is keyed by [`name_hash`] rather than by name.
    /// True when the descriptor block's version word (`+0x04`) is `5`: every
    /// Wipeout 2048 bank (`Ship_NGP`, `Ship_NGP_Zone`, `shipHD`, `Weapons_NGP`,
    /// all measured) and no PSP, PS2 or PS3 bank, where it is `3`.
    #[must_use]
    pub fn is_hashed(&self) -> bool {
        self.table_hashed || self.order.u32(self.block, 4) == HASHED_VERSION
    }

    /// The cue whose name hashes to `hash`, on a [hashed](Bank::is_hashed) bank.
    /// The table is [`Bank::cue_count`] records of [`HASHED_ENTRY_LEN`] bytes
    /// from `+0x14` of the name block: `{u32 hash, u16 bucket, u16 next, u16 cue, u16}`.
    /// The u16 after the hash is the hash **bucket** (`hash % cue_count`, the
    /// chain head's slot), not the cue; the cue is the u16 at `+8` of the entry
    /// (record `+0xc`), as `Scream_FindCueByName`'s lookup (`FUN_813529f2` on the
    /// v1.04 Vita executable) returns it. Reading the bucket as the cue was this
    /// reader's mistake until 2026-11-02: it put three unrelated names on one cue
    /// and left a third of the cues unnamed, in `speech.bnk` and every other
    /// bank (`docs/formats/2048-audio.md`). The scan is linear and ignores the
    /// collision chain `next`: an exact 32-bit match is the lookup.
    #[must_use]
    pub fn cue_by_hash(&self, hash: u32) -> Option<u16> {
        if !self.is_hashed() || self.flags & super::HAS_NAME_TABLE == 0 {
            return None;
        }
        let block = self.block.get(self.name_offset as usize..)?;
        (0..usize::from(self.cue_count)).find_map(|n| {
            let at = HASHED_FIRST + n * HASHED_ENTRY_LEN;
            let entry = block.get(at..at + HASHED_ENTRY_LEN)?;
            let cue = self.order.u16(entry, 8);
            (self.order.u32(entry, 0) == hash && cue < self.cue_count).then_some(cue)
        })
    }

    /// The spelled names a [hashed](Bank::is_hashed) bank keeps beside its
    /// hashes, each with the hash its record carries.
    ///
    /// The name block's records are 16 bytes from `+0x10` (`{u32 name offset,
    /// u32 hash, u16 bucket, u16 next, u16 cue, u16}`, [`Bank::cue_by_hash`] reading
    /// the same table four bytes in) and the string pool starts at the offset
    /// the block's `+0x0c` gives, NUL-terminated names at each record's offset.
    /// Not every record has a name: a record whose offset leaves the pool, or
    /// whose bytes are not text, is skipped, so this is the names the bank
    /// spells and not every cue it holds.
    ///
    /// `(name, cue, hash)`. Empty on a bank that is not hashed.
    #[must_use]
    pub fn hashed_names(&self) -> Vec<(String, u16, u32)> {
        if !self.is_hashed() || self.flags & super::HAS_NAME_TABLE == 0 {
            return Vec::new();
        }
        let Some(block) = self.block.get(self.name_offset as usize..) else {
            return Vec::new();
        };
        let Some(pool) = block.get(self.order.u32(block, 0x0c) as usize..) else {
            return Vec::new();
        };
        (0..usize::from(self.cue_count))
            .filter_map(|n| {
                let entry = block.get(HASHED_FIRST - 4 + n * HASHED_ENTRY_LEN..)?;
                let entry = entry.get(..HASHED_ENTRY_LEN)?;
                let text = pool.get(self.order.u32(entry, 0) as usize..)?;
                let end = text.iter().position(|&b| b == 0)?;
                let name = std::str::from_utf8(&text[..end]).ok()?;
                (!name.is_empty()).then(|| {
                    (
                        name.to_string(),
                        self.order.u16(entry, 12),
                        self.order.u32(entry, 4),
                    )
                })
            })
            .collect()
    }

    /// The waveforms a cue's commands bind, in command order.
    /// Empty for a cue that [does not play](Cue::plays) and for one whose
    /// commands all bind nothing - 242 of the 1,282 playable cues on the two
    /// discs, which run some of the 41 unread opcodes. Some bind a waveform one
    /// level down by playing another cue; see [`Bank::cue_tree_sounds`].
    ///
    /// **All of them, not the one that would sound**: the selection opcode is a
    /// runtime draw, see the module docs.
    #[must_use]
    pub fn cue_sounds(&self, cue: &Cue) -> Vec<Sound> {
        if !cue.plays() {
            return Vec::new();
        }
        let range = cue.range();
        self.sounds()
            .into_iter()
            .filter(|sound| range.contains(&sound.command))
            .collect()
    }

    /// A waveform's PS-ADPCM bytes, or `None` if its span leaves the section.
    #[must_use]
    pub fn waveform(&self, sound: &Sound) -> Option<&[u8]> {
        self.waveforms
            .get(sound.offset as usize..)?
            .get(..sound.length as usize)
    }
}
