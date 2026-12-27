//! The speed class names a circuit family prints instead of the rungs' own.
//!
//! 2048's circuits are raced in its D, C, B, A and A+ classes, in 2048 and in Omega; HD and Fury
//! circuits keep VENOM to PHANTOM. Only what is shown changes: a stored class, a record key, a
//! replay, a network message and the command line keep the rung's own name
//! (`docs/ghidra/functions/ps4-omega-eu/track-selection.md`, "What a screen calls a class").

/// What one rung is called on a circuit family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassName {
    /// The rung as a setting, a record key and a replay hold it.
    pub rung: &'static str,
    /// The disc's own string table id.
    pub id: &'static str,
    /// The English shown when the disc's table lacks the id.
    pub english: &'static str,
}

/// The names of the rungs on every circuit whose folder starts with [`Self::circuits`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassNames {
    /// The leading part of a circuit's track path (either slash, any case).
    pub circuits: &'static str,
    /// The names, one per rung.
    pub names: &'static [ClassName],
}

const fn name(rung: &'static str, id: &'static str, english: &'static str) -> ClassName {
    ClassName { rung, id, english }
}

impl ClassNames {
    /// 2048's five, slowest first: the discs' `Speed_Class_*_0` strings.
    pub const WIPEOUT_2048: &'static [ClassName] = &[
        name("VENOM", "Speed_Class_D_0", "D CLASS"),
        name("FLASH", "Speed_Class_C_0", "C CLASS"),
        name("RAPIER", "Speed_Class_B_0", "B CLASS"),
        name("PHANTOM", "Speed_Class_A_0", "A CLASS"),
        name("SUPERPHANTOM", "Speed_Class_A_Plus_0", "A+ CLASS"),
    ];
}

/// What `rungs` call `class` on `circuit` (its folder or a file in it), or `None` where the
/// rung keeps its own name.
#[must_use]
pub fn class_name(
    rungs: &'static [ClassNames],
    circuit: &str,
    class: &str,
) -> Option<&'static ClassName> {
    let norm = |path: &str| path.replace('/', "\\").to_ascii_lowercase();
    let circuit = norm(circuit);
    rungs
        .iter()
        .find(|family| circuit.starts_with(&norm(family.circuits)))?
        .names
        .iter()
        .find(|name| name.rung.eq_ignore_ascii_case(class.trim()))
}

impl super::RaceDefaults {
    /// [`class_name`] by this title's [`Self::class_names`].
    #[must_use]
    pub fn class_name(&self, circuit: &str, class: &str) -> Option<&'static ClassName> {
        class_name(self.class_names, circuit, class)
    }
}
