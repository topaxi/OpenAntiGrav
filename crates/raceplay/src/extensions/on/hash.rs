//! What the simulation modules put into the race hash. A picture-only module puts nothing:
//! its blob, its stream and its faults are its own, and a race that runs nothing else hashes
//! as a race without a module.

use super::On;

impl On {
    pub(in crate::extensions) fn hash_into(&self, hasher: &mut oag_core::hash::StateHasher) {
        let sim = self.sim_modules;
        if sim == 0 {
            return;
        }
        hasher.write_u32(sim as u32);
        hasher.write_u32(self.walls);
        self.life.hash_into(hasher);
        crate::extensions::channel::hash_mail(&self.mail, hasher);
        for (amount, weapon) in self.hit_amount.iter().zip(&self.hit_weapon) {
            hasher.write_f32(*amount);
            hasher.write_u8(weapon.map_or(0, |weapon| weapon.index() as u8 + 1));
        }
        for boost in self.boost {
            hasher.write_f32(boost);
        }
        for (roll, rolled) in self.roll.iter().zip(&self.rolled).take(sim) {
            match roll {
                None => hasher.write_u8(0),
                Some((weapon, every)) => {
                    hasher.write_u8(weapon.index() as u8 + 1);
                    hasher.write_u8(*every);
                }
            }
            hasher.write_u32(*rolled);
        }
        hasher.write_u32(self.from_roll);
        for kind in 0..self.kind_module.len() {
            hasher.write_u32(self.fires[kind]);
            hasher.write_u32(self.absorbs[kind]);
        }
        for scale in self.pad_scale.iter().chain(&self.slot_pad_scale) {
            hasher.write_f32(*scale);
        }
        hasher.write(&self.pad_by);
        for entered in self.speed_entered.iter().chain(&self.weapon_entered) {
            hasher.write_u32(entered.map_or(0, |pad| u32::from(pad) + 1));
        }
        for mask in self.inside.iter().chain(&self.reported) {
            hasher.write_u64(*mask);
        }
        self.prefer.hash_into(hasher);
        for answer in self.clearance.iter().take(sim).flatten() {
            match *answer {
                None => hasher.write_u8(0),
                Some((fits, ahead)) => {
                    hasher.write_u8(1 + u8::from(fits));
                    hasher.write_f32(ahead);
                }
            }
        }
        for slot in &self.slots[..sim] {
            // Only a `sim` row's pick, and only off index 0: a module with none writes nothing,
            // and a `view` row never reaches the hash.
            for (row, pick) in slot.options.identity() {
                hasher.write_u8(row as u8);
                hasher.write_u8(pick);
            }
            hasher.write(&slot.blob);
            if slot.module.draws() {
                crate::extensions::rng::hash_into(&slot.rng, hasher);
            }
            match &slot.faulted {
                None => hasher.write_u8(0),
                Some((tick, _)) => {
                    hasher.write_u8(1);
                    hasher.write_u64(*tick);
                }
            }
        }
    }
}
