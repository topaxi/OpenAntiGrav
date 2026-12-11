//! Where Wipeout Pure keeps the data its campaign is made of.
//!
//! One entry names the circuits, leagues and tournaments and the `<Unlock>`
//! rows that gate them; each circuit's medal figures sit in its own
//! `stats.xml` beside the `location` that entry gives. Read by
//! `oag_tables::pure_campaign`; the page is `docs/formats/pure-campaign.md`.
//! Identical on the EU and USA pressings.

/// The plugin definition: every `PI_Track`, `PI_League`, `PI_Tournament` and
/// `PI_Team`. The same entry `oag_pure::hashes` resolves the circuit list from.
pub const DEFINITION_ENTRY: &str = r"Data\Plugins\PI001\Definition.xml";

/// The class gate: a fresh profile's `Class Selection` offers Vector and Venom, and each later
/// class opens on any medal in the `Championship` tournament (the language table's Ascension) at
/// the class before (`docs/formats/pure-campaign.md`, "The class gate"; confidence 95).
pub const CLASS_GATE: oag_title::ClassGate = oag_title::ClassGate {
    at_start: &["Vector", "Venom"],
    opened_by: "Championship",
};

/// What the main menu's campaign row says on Pure: the original's top row is
/// `Single Player` (`Skin.xml`'s `Main Menu`), the chain this project's
/// `RACE CAMPAIGN` row replaces.
pub const MAIN_ROW: oag_title::MainRow = oag_title::MainRow {
    label: oag_title::Wording {
        id: "OAG_MENU_SINGLE_PLAYER",
        text: "SINGLE PLAYER",
    },
    subtitle: oag_title::Wording {
        id: "Text->Main Menu->Mode->Single Player",
        text: "Arcade, tournaments, time trials and Zone, class by class",
    },
};

/// The distance between two rows of Pure's `Main Menu`, `Single Player`, `Class
/// Selection` and the screens after them, in the PSP's 272-line grid: 36 px in a
/// PPSSPP window drawn at 2x (a fresh profile, 2026-10-12). The screens' `<Menu>`
/// widgets author a scale and a position and no pitch.
pub const CHAIN_ROW_PITCH: u16 = 18;
