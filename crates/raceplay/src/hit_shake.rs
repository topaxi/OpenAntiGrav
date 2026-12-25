//! What a weapon's hit does to the struck person's view. The camera that arms it is drawn
//! (`crate::hit_sparks`); the rules are load data every build carries.

use oag_tables::weapons::{HitShake, Weapon, WeaponStats};

/// `Camera_ArmShake`'s magnitude and duration on a weapon hit, as `Ship_Damage`
/// passes them (`0x3f19999a` twice).
const WEAPON_HIT_SHAKE: HitShake = HitShake {
    amount: 0.6,
    seconds: 0.6,
};

/// The title's and the field's say on a weapon hit's camera shake.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitShakeRules {
    /// [`oag_title::weapons::Weapons::leach_hit_shakes`].
    pub leach_shakes: bool,
    /// Each slot's craft's `camera_shake_multiplier`, `1` where it authors none.
    pub craft_scale: [f32; oag_gameplay::MAX_SHIPS],
}

impl Default for HitShakeRules {
    fn default() -> Self {
        Self {
            leach_shakes: true,
            craft_scale: [1.0; oag_gameplay::MAX_SHIPS],
        }
    }
}

impl HitShakeRules {
    /// `title`'s rule, with the player's file's factor on every slot `others` gives none
    /// (a slot that flies the player's tuning).
    pub(super) fn of(
        title: &oag_title::Title,
        player: &oag_tables::handling::Stats,
        others: &[Option<f32>],
    ) -> Self {
        let player = player.camera_shake_multiplier.unwrap_or(1.0);
        Self {
            leach_shakes: title.weapons.leach_hit_shakes.value,
            craft_scale: std::array::from_fn(|slot| {
                others.get(slot).copied().flatten().unwrap_or(player)
            }),
        }
    }
}

impl HitShakeRules {
    /// The size and length a hit by `weapon` arms off `table`, before the craft's
    /// [`Self::craft_scale`], or `None` for no shake.
    ///
    /// A table that authors shakes answers for the weapons it names; one it leaves out, and every
    /// weapon under a table that authors none, gets the program's literal, and so does a hit whose
    /// weapon is not known. A LeachBeam shakes nothing where the title's program steps over its
    /// kind.
    #[must_use]
    pub fn shake(&self, table: Option<&WeaponStats>, weapon: Option<Weapon>) -> Option<HitShake> {
        if weapon == Some(Weapon::LeachBeam) && !self.leach_shakes {
            return None;
        }
        let authored = weapon.and_then(|weapon| table.and_then(|table| table.hit_shake(weapon)));
        Some(authored.unwrap_or(WEAPON_HIT_SHAKE))
    }
}
