//! What colours a **weapon pad's light bars** at run time, as a title answers it.
//!
//! A pad's own texture paints its plate and its outline; the bars are the
//! `_ne` mask's alpha, added after the light as `mask * colour`
//! (`docs/rendering/pads.md`). Where `colour` comes from is the axis:
//!
//! - **Pulse and Pure paint no colour into the pad texture** and recolour the
//!   whole mesh instead, through a different path (`oag_mesh::weapon_pad`);
//!   nothing here applies to them.
//! - **HD overwrites the `.rcsmaterial`'s authored `W_Cycle` value every frame**
//!   with the pad object's own cycle vector (`WeaponPad_UpdateRefreshTimer`,
//!   `0x002e02b8`), measured on RPCS3: the program's inline constant read
//!   `{1.166, 0.033, 0, 1}` on one pad and `{1.656, 0.041, 0, 1}` on another of
//!   the same circuit whose material authors cyan.
//! - **2048 and Omega** write it per class of pad, read off the node's name.
//! - **Everything else** keeps the authored value, which is what the loader
//!   already binds.

/// How a title colours its weapon pads' light bars.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WeaponPadGlow {
    /// The material's authored `W_Cycle` value, unchanged: what every title
    /// had before HD's cycle was read, and what a title whose own pad code has
    /// not been read keeps.
    Authored,
    /// A per-pad cycle through keyframes while the pad is ready, and a flat
    /// colour while it cools down.
    Cycle(Cycle),
    /// A cycle per class of pad, the class read off the pad's node name: 2048 and Omega, whose
    /// pads are drawn with their circuit.
    ByClass(ClassCycles),
}

/// The three tables 2048's and Omega's weapon pads cycle through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassCycles {
    /// Node names holding `offensive`.
    pub offensive: Cycle,
    /// Node names holding `defensive`.
    pub defensive: Cycle,
    /// Every other node name.
    pub other: Cycle,
}

impl ClassCycles {
    /// The three cycles as offensive, defensive, other: the order a loader numbers its per-class
    /// glow entries in.
    #[must_use]
    pub const fn in_order(&self) -> [Cycle; 3] {
        [self.offensive, self.defensive, self.other]
    }

    /// What both executables hold, each read in its own (`docs/rendering/pads.md`,
    /// "2048 and Omega"): yellow, green and HD's red, three keys a second, `1/255`.
    pub const LINEAGE: Self = Self {
        offensive: lineage_cycle(&[
            [1952.0, 696.0, 48.0],
            [976.0, 348.0, 24.0],
            [244.0, 87.0, 6.0],
            [1952.0, 696.0, 48.0],
            [976.0, 348.0, 24.0],
            [244.0, 87.0, 6.0],
        ]),
        defensive: lineage_cycle(&[
            [0.0, 1072.0, 0.0],
            [0.0, 536.0, 0.0],
            [0.0, 134.0, 0.0],
            [0.0, 1072.0, 0.0],
            [0.0, 536.0, 0.0],
            [0.0, 134.0, 0.0],
        ]),
        other: lineage_cycle(&[
            [512.0, 16.0, 0.0],
            [256.0, 0.0, 0.0],
            [64.0, 0.0, 0.0],
            [512.0, 16.0, 0.0],
            [256.0, 0.0, 0.0],
            [64.0, 0.0, 0.0],
        ]),
    };
}

const fn lineage_cycle(keyframes: &'static [[f32; 3]]) -> Cycle {
    Cycle {
        keyframes,
        keys_per_second: 3.0,
        scale: 1.0 / 255.0,
        cooling: [0.025, 0.0, 0.01],
    }
}

/// HD's weapon-pad colour cycle: the numbers `WeaponPad_UpdateRefreshTimer`
/// reads, as that function reads them.
///
/// Per pad, while its refresh timer is at the floor: a position `t` advances
/// by `dt * keys_per_second`; the colour is the linear blend of the current
/// and the next keyframe (wrapping) at `t`, times `scale`; when `t` reaches
/// `1.0` the pad moves on to the next keyframe and `t` restarts. While the pad
/// cools down the cycle does not advance and the colour is `cooling`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cycle {
    /// The keyframes, as authored (`0..512`, not scaled).
    pub keyframes: &'static [[f32; 3]],
    /// Keyframes per second: `dt * 3.0` in the original.
    pub keys_per_second: f32,
    /// Multiplier applied to the blended keyframe: `1/255` in the original.
    pub scale: f32,
    /// The colour while the pad cools down, already scaled.
    pub cooling: [f32; 3],
}

impl Cycle {
    /// One pad's next position and colour after `gap` seconds: a ready pad
    /// advances by `gap * keys_per_second` and shows [`Self::colour`], a
    /// cooling pad stays where it is and shows [`Self::cooling`] - the
    /// original's two branches.
    #[must_use]
    pub fn step(&self, position: f32, ready: bool, gap: f32) -> (f32, [f32; 3]) {
        if ready {
            let next = position + gap * self.keys_per_second;
            (next, self.colour(next))
        } else {
            (position, self.cooling)
        }
    }

    /// The bar colour of one pad at `position` keyframes into its cycle.
    ///
    /// `position` counts from the first keyframe and wraps over the table, so
    /// `2.5` is halfway from the third keyframe to the fourth.
    #[must_use]
    pub fn colour(&self, position: f32) -> [f32; 3] {
        let keys = self.keyframes.len();
        if keys == 0 {
            return [0.0; 3];
        }
        let wrapped = position.rem_euclid(keys as f32);
        let from = (wrapped as usize).min(keys - 1);
        let t = wrapped - from as f32;
        let (a, b) = (self.keyframes[from], self.keyframes[(from + 1) % keys]);
        std::array::from_fn(|c| ((1.0 - t) * a[c] + t * b[c]) * self.scale)
    }
}

/// Which of a circuit's weapon pads a race arms, and what each class hands out: 2048 and Omega,
/// whose circuits author four pad sets (offensive, defensive and an elimination twin of each,
/// `oag_vex::pads::PadSet`) and whose events pick among them with `m_activeWeaponPads`
/// (`docs/gameplay/pickups.md`, "2048's pad sets").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponPadSets {
    /// The mask a race takes when no event authors one: the lobby's generated event writes `3`
    /// (both race sets) for a plain race of its first kind, as `GameMode_ArcadeRace` constructs
    /// (`docs/gameplay/pickups.md`, "2048's pad sets").
    pub race_mask: u8,
    /// The mask an Eliminator takes when no event authors one: the lobby's generated event writes
    /// `12` (both elimination sets) for every elimination, the value 24 of `SP.xml`'s 26
    /// Elimination events author.
    pub eliminator_mask: u8,
    /// Whether an Eliminator no event authors keeps the speed pads: the lobby's generated event
    /// writes `m_options = 5` for one (bit `0` switches them off) and `4` for a race.
    pub eliminator_speed_pads: bool,
    /// What an offensive pad's draw may hand out; every other weapon's weight leaves the roll.
    pub offensive: &'static [oag_tables::weapons::Weapon],
    /// What a defensive pad's draw may hand out.
    pub defensive: &'static [oag_tables::weapons::Weapon],
}

impl WeaponPadSets {
    /// The 2048 lineage's law, read in 2048's executable (pad mask `0x8121e676`, draws
    /// `0x8120d03e` and `0x8120d732`) and Omega's (`0x01397bf0`).
    pub const LINEAGE: Self = {
        use oag_tables::weapons::Weapon;
        Self {
            race_mask: 3,
            eliminator_mask: 12,
            eliminator_speed_pads: false,
            offensive: &[
                Weapon::Rocket,
                Weapon::Missile,
                Weapon::Quake,
                Weapon::Cannon,
                Weapon::Plasma,
            ],
            defensive: &[
                Weapon::Turbo,
                Weapon::Shield,
                Weapon::Autopilot,
                Weapon::Bomb,
                Weapon::Mine,
                Weapon::LeachBeam,
            ],
        }
    };

    /// What a track file's marked pads hand out, on every title: [`Self::LINEAGE`] with the
    /// weapons the lineage never had a class for. Shuriken and Repulser are offensive; Pure's
    /// Disruptor is defensive, because it does no damage (it is the Leech Beam's predecessor).
    /// Chosen, not measured (`docs/formats/track-file.md`, "Pads per race mode").
    pub const AUTHORED: Self = {
        use oag_tables::weapons::Weapon;
        Self {
            offensive: &[
                Weapon::Rocket,
                Weapon::Missile,
                Weapon::Quake,
                Weapon::Cannon,
                Weapon::Plasma,
                Weapon::Shuriken,
                Weapon::Repulser,
            ],
            defensive: &[
                Weapon::Turbo,
                Weapon::Shield,
                Weapon::Autopilot,
                Weapon::Bomb,
                Weapon::Mine,
                Weapon::LeachBeam,
                Weapon::Disruptor,
            ],
            ..Self::LINEAGE
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const CYCLE: Cycle = Cycle {
        keyframes: &[[512.0, 16.0, 0.0], [256.0, 0.0, 0.0], [64.0, 0.0, 0.0]],
        keys_per_second: 3.0,
        scale: 1.0 / 255.0,
        cooling: [0.025, 0.0, 0.01],
    };

    #[test]
    fn the_lineage_classes_start_yellow_green_and_red() {
        let first = ClassCycles::LINEAGE.in_order().map(|c| c.colour(0.0));
        let key = |v: [f32; 3]| v.map(|x| x * (1.0 / 255.0));
        assert_eq!(
            first,
            [
                key([1952.0, 696.0, 48.0]),
                key([0.0, 1072.0, 0.0]),
                key([512.0, 16.0, 0.0]),
            ]
        );
    }

    #[test]
    fn every_weapon_is_in_exactly_one_authored_class() {
        let sets = WeaponPadSets::AUTHORED;
        for weapon in oag_tables::weapons::Weapon::ALL {
            let classes = usize::from(sets.offensive.contains(&weapon))
                + usize::from(sets.defensive.contains(&weapon));
            assert_eq!(classes, 1, "{weapon:?}");
        }
        assert_eq!(
            sets.offensive.len() + sets.defensive.len(),
            oag_tables::weapons::Weapon::ALL.len()
        );
    }

    #[test]
    fn a_whole_position_is_its_keyframe_scaled() {
        let c = CYCLE.colour(1.0);
        assert!((c[0] - 256.0 / 255.0).abs() < 1e-6 && c[1] == 0.0 && c[2] == 0.0);
    }

    #[test]
    fn a_ready_pad_advances_by_three_keys_a_second() {
        let (next, colour) = CYCLE.step(0.5, true, 0.5);
        assert!((next - 2.0).abs() < 1e-6);
        assert_eq!(colour, CYCLE.colour(2.0));
    }

    #[test]
    fn a_cooling_pad_holds_its_position_and_shows_the_cooling_colour() {
        let (next, colour) = CYCLE.step(1.25, false, 5.0);
        assert_eq!(next, 1.25);
        assert_eq!(colour, [0.025, 0.0, 0.01]);
    }

    #[test]
    fn the_table_wraps_back_to_its_first_keyframe() {
        let c = CYCLE.colour(2.5);
        let (a, b) = (64.0 / 255.0, 512.0 / 255.0);
        assert!((c[0] - 0.5 * (a + b)).abs() < 1e-5);
        assert_eq!(CYCLE.colour(3.0), CYCLE.colour(0.0));
    }
}
