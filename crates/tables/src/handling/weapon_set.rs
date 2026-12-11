//! `<BespokeStats><WeaponSet/>`: which weapons a craft may be handed.
//!
//! Only 2048's and Omega's own five teams author it. The executable constructs the set
//! all-on and each attribute the file writes sets (`"true"`) or clears (anything else) its
//! own weapon, so an attribute left out, or a file with no element, keeps the weapon
//! (`docs/ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md`, "The craft gate before the
//! grant").

use crate::fexml::Node;
use crate::weapons::Weapon;

/// The attributes the reader knows, in the order of the bits they write.
const ATTRIBUTES: [(&str, Weapon); 11] = [
    ("rocket", Weapon::Rocket),
    ("missile", Weapon::Missile),
    ("quake", Weapon::Quake),
    ("turbo", Weapon::Turbo),
    ("shield", Weapon::Shield),
    ("cannon", Weapon::Cannon),
    ("autopilot", Weapon::Autopilot),
    ("plasma", Weapon::Plasma),
    ("bomb", Weapon::Bomb),
    ("mine", Weapon::Mine),
    ("leechbeam", Weapon::LeachBeam),
];

/// The weapons whose presence lets an offensive pad answer a craft.
const OFFENSIVE: [Weapon; 5] = [
    Weapon::Rocket,
    Weapon::Missile,
    Weapon::Quake,
    Weapon::Cannon,
    Weapon::Plasma,
];

/// The weapons whose presence lets a defensive pad answer a craft. The LeachBeam is not one
/// of them, though a defensive pad does hand it out.
const DEFENSIVE: [Weapon; 5] = [
    Weapon::Turbo,
    Weapon::Shield,
    Weapon::Autopilot,
    Weapon::Bomb,
    Weapon::Mine,
];

/// One craft's weapon set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WeaponSet {
    /// A bit per [`ATTRIBUTES`] row, set when the file cleared that weapon.
    cleared: u16,
}

impl WeaponSet {
    pub(super) const ELEMENT: &'static str = "WeaponSet";

    /// A set holding everything but `weapons`.
    #[must_use]
    pub fn without(weapons: &[Weapon]) -> Self {
        let cleared = ATTRIBUTES
            .iter()
            .enumerate()
            .filter(|(_, (_, named))| weapons.contains(named))
            .fold(0, |cleared, (bit, _)| cleared | (1 << bit));
        Self { cleared }
    }

    /// Whether the craft may be handed `weapon`. A weapon no attribute names is always held.
    #[must_use]
    pub fn holds(self, weapon: Weapon) -> bool {
        ATTRIBUTES
            .iter()
            .position(|&(_, named)| named == weapon)
            .is_none_or(|bit| self.cleared & (1 << bit) == 0)
    }

    /// Whether an offensive pad answers this craft.
    #[must_use]
    pub fn has_offensive(self) -> bool {
        OFFENSIVE.iter().any(|&weapon| self.holds(weapon))
    }

    /// Whether a defensive pad answers this craft.
    #[must_use]
    pub fn has_defensive(self) -> bool {
        DEFENSIVE.iter().any(|&weapon| self.holds(weapon))
    }

    pub(super) fn from_node(node: &Node) -> Self {
        let mut cleared = 0;
        for (bit, (attribute, _)) in ATTRIBUTES.iter().enumerate() {
            if node.value(attribute).is_some_and(|v| v.trim() != "true") {
                cleared |= 1 << bit;
            }
        }
        Self { cleared }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(xml: &str) -> WeaponSet {
        let root = crate::fexml::parse(xml);
        WeaponSet::from_node(&root.children[0])
    }

    #[test]
    fn a_written_attribute_sets_or_clears_and_an_absent_one_keeps_the_weapon() {
        let set = parse(r#"<WeaponSet rocket="false" missile="true" quake="no"/>"#);
        assert!(!set.holds(Weapon::Rocket));
        assert!(set.holds(Weapon::Missile));
        assert!(!set.holds(Weapon::Quake));
        assert!(set.holds(Weapon::Shield));
        assert!(set.holds(Weapon::Repulser));
    }

    #[test]
    fn a_craft_with_no_element_holds_everything() {
        let set = WeaponSet::default();
        assert!(Weapon::ALL.into_iter().all(|w| set.holds(w)));
        assert!(set.has_offensive() && set.has_defensive());
    }

    #[test]
    fn the_leach_beam_alone_does_not_open_a_defensive_pad() {
        let set = parse(
            r#"<WeaponSet turbo="false" shield="false" autopilot="false" bomb="false" mine="false"/>"#,
        );
        assert!(set.holds(Weapon::LeachBeam));
        assert!(!set.has_defensive());
        assert!(set.has_offensive());
    }
}
