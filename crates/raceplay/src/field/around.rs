//! What a craft's driver sees of the others: the [`oag_ai::Field`] each opponent is handed.

use super::*;

impl RaceSim {
    /// What slot `slot` can see of the rest of the grid.
    ///
    /// **`Field::EMPTY` when the track has no closed ring.** `Standing::distance`
    /// needs a `Course` to mean anything, and a guessed along-track gap is worse
    /// than none - it would put a craft half a lap away in the mirror and have a
    /// driver defend against it. The same answer [`SimRace::places`] gives, for the
    /// same reason.
    ///
    /// Slot order throughout and `total_cmp` for every comparison, so nothing
    /// here can feed the simulation an order that depends on a hasher.
    ///
    /// Takes the places rather than calling [`SimRace::places`] itself, because the
    /// caller asks this once per craft and that would sort the standings eight
    /// times a tick to get the same answer.
    #[must_use]
    pub(crate) fn field_for(&self, slot: usize, places: &[u8; MAX_SHIPS]) -> oag_ai::Field {
        self.field_among(slot, places, self.world.projectiles.occupied())
    }

    /// [`Self::field_for`] for a caller that asks for every craft: the pool of projectiles
    /// is several times what a console's cache can spare, so it is gone through once.
    /// `occupied` may name a slot emptied since, never miss one filled since.
    pub(super) fn field_among(
        &self,
        slot: usize,
        places: &[u8; MAX_SHIPS],
        occupied: oag_weapons::projectile::Occupied,
    ) -> oag_ai::Field {
        let _span = oag_physics::tick_span::enter(oag_physics::tick_span::Part::Ai);
        debug_assert_eq!(
            self.world
                .projectiles
                .among(occupied)
                .filter(|p| p.kind.is_some())
                .count(),
            self.world.projectiles.live(),
            "a projectile was launched after the pool was looked through"
        );
        let Some(course) = &self.course else {
            return oag_ai::Field::EMPTY;
        };
        let mine = &self.world.ships[slot];
        if !mine.in_world() {
            return oag_ai::Field::EMPTY;
        }
        let body = &mine.physics.body;
        let (forward, right) = (body.forward(), body.right());
        let my_distance = mine.standing.distance(course);
        let my_speed = mine.physics.body.linear_velocity.dot(forward);

        let mut field = oag_ai::Field {
            place: places[slot],
            hazard: self.hazard_for(slot, forward, right, occupied),
            pad: self.pad_for(slot),
            armed: self.armed_for(slot, occupied),
            ..oag_ai::Field::EMPTY
        };
        let (mut best_ahead, mut best_behind, mut best_alongside) =
            (f32::INFINITY, f32::INFINITY, f32::INFINITY);

        let ship_count = self.world.ship_count as usize;
        for (other, them) in self.world.ships.iter().enumerate().take(ship_count) {
            if other == slot || !them.in_world() {
                continue;
            }
            let mut gap = them.standing.distance(course) - my_distance;
            // A finished craft's lap is frozen at the crossing while its fix runs on
            // (`oag_race::Standing::update`), so a gap with one in it is taken the
            // short way round the lap.
            if mine.standing.finished() || them.standing.finished() {
                gap = crate::field::fold(gap, course.length());
            }
            if gap.abs() >= self.ai_tuning.awareness_range {
                continue;
            }
            let to_them = them.physics.body.position - body.position;
            let range = to_them.length();
            // The rate `|gap|` shrinks, alike ahead and behind (`oag_ai::Rival::closing`).
            let their_speed = them.physics.body.linear_velocity.dot(forward);
            let approach = their_speed - my_speed;
            let closing = if gap >= 0.0 { -approach } else { approach };
            let rival = oag_ai::Rival {
                slot: other as u8,
                gap,
                offset: to_them.dot(right),
                closing,
                drift: (them.physics.body.linear_velocity - body.linear_velocity).dot(right),
                range,
                cos_bearing: if range > f32::EPSILON {
                    to_them.dot(forward) / range
                } else {
                    1.0
                },
            };

            // Alongside first, and exclusively: a craft level with this one is
            // not something to defend against or lift for, it is something to
            // avoid touching.
            if gap.abs() < ALONGSIDE_GAP && rival.offset.abs() < ALONGSIDE_WIDTH {
                if rival.offset.abs() < best_alongside {
                    best_alongside = rival.offset.abs();
                    field.alongside = Some(rival);
                }
            } else if gap >= 0.0 {
                if gap < best_ahead {
                    best_ahead = gap;
                    field.ahead = Some(rival);
                }
            } else if -gap < best_behind {
                best_behind = -gap;
                field.behind = Some(rival);
            }
        }
        field
    }
}
