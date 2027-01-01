//! The effects a caller has loaded, by name - split out of `psys.rs`, which
//! is past the 1,000-line rule and ratcheted.

use super::{Effect, EmitterSpec, Render, Sheet, StreakDraw};

impl EmitterSpec {
    /// Whether a quad of this emitter reads its sprite: a streak samples only where its strip is
    /// read (see [`streak`](super::streak)).
    #[must_use]
    pub(super) fn samples_sprite(&self) -> bool {
        self.render == Render::Billboard || self.streak != StreakDraw::Procedural
    }
}

/// The effects a caller has loaded, by name.
///
/// The generic half of playing the disc's own effects: every
/// `Data\Psys\*.POB` reaches a [`Stage`] the same way, so nothing about an
/// effect needs code of its own. What is *not* generic, and cannot be, is
/// **when** each one fires - that is per-effect reverse-engineering, and the
/// caller that recovered a trigger is the one that names the effect here.
///
/// A `Vec` rather than a map: a race loads a handful of effects, lookups
/// happen at trigger time rather than per particle, and the order stays the
/// caller's so a loader report reads the same way twice.
#[derive(Debug, Clone, Default)]
pub struct Library {
    effects: Vec<(String, std::sync::Arc<Effect>)>,
    /// Every loaded billboard's sprite, packed - see [`sprite`].
    sheet: Sheet,
    /// [`Self::place_profile`]'s.
    profile_cell: Option<[f32; 4]>,
}

impl Library {
    /// An empty library.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty library whose sheet is `side` texels square ([`Sheet::sized`]).
    #[must_use]
    pub fn with_sheet_side(side: u32) -> Self {
        Self {
            sheet: Sheet::sized(side),
            ..Self::default()
        }
    }

    /// [`Sheet::chain_every_sprite`] on this library's sheet, before the first insert.
    pub fn chain_every_sprite(&mut self) {
        self.sheet.chain_every_sprite();
    }

    /// Adds `effect` under `name`, replacing any effect already there.
    ///
    /// Places each billboard emitter's sprite on the library's [`Sheet`]
    /// first; one that does not fit keeps the procedural profile.
    pub fn insert(&mut self, name: &str, mut effect: Effect) {
        for spec in &mut effect.emitters {
            if let (true, Some(sprite)) = (spec.samples_sprite(), &spec.sprite) {
                spec.sheet_rect = self.sheet.place(sprite);
                spec.atlas.sheet_side = self.sheet.side() as u16;
            }
        }
        let effect = std::sync::Arc::new(effect);
        match self.effects.iter_mut().find(|(key, _)| key == name) {
            Some(slot) => slot.1 = effect,
            None => self.effects.push((name.to_string(), effect)),
        }
    }

    /// Packs every sprite again, largest first, where one did not fit as it arrived, and
    /// moves each emitter's rectangle with it. Arrival order leaves no hole for a large
    /// late sprite on a sheet that is large enough for all of them; a sheet that fits as
    /// it stands is left alone.
    ///
    /// Only sprites an effect holds are carried over, so call it before
    /// [`Self::place_sprite`] and before taking an [`Self::get`] handle.
    pub fn repack_if_unplaced(&mut self) {
        let missing = |effect: &Effect| effect.unplaced_sprites().next().is_some();
        if !self.effects.iter().any(|(_, effect)| missing(effect)) {
            return;
        }
        let mut wanted: Vec<(usize, usize, super::Sprite)> = Vec::new();
        for (at, (_, effect)) in self.effects.iter().enumerate() {
            for (index, spec) in effect.emitters.iter().enumerate() {
                if let (true, Some(sprite)) = (spec.samples_sprite(), &spec.sprite) {
                    wanted.push((at, index, sprite.clone()));
                }
            }
        }
        wanted.sort_by_key(|(_, _, sprite)| {
            std::cmp::Reverse(u32::from(sprite.width) * u32::from(sprite.height))
        });
        let mut sheet = self.sheet.emptied();
        for (at, index, sprite) in wanted {
            std::sync::Arc::make_mut(&mut self.effects[at].1).emitters[index].sheet_rect =
                sheet.place(&sprite);
        }
        self.sheet = sheet;
    }

    /// Lets every emitter's decoded sprite go, for a caller that has read the sheet and draws
    /// from it: the sheet and each emitter's rectangle on it stay. Call it after the last
    /// [`Self::repack_if_unplaced`] and before taking a [`Self::get`] handle.
    pub fn release_sprites(&mut self) {
        for (_, effect) in &mut self.effects {
            for spec in &mut std::sync::Arc::make_mut(effect).emitters {
                spec.sprite = None;
            }
        }
        self.sheet.forget_placed();
    }

    /// Places a sprite of this project's own on the sheet, after every effect's, and
    /// returns its rectangle as [`Sheet::place`] does. Appended last so no
    /// effect's own rectangle moves.
    pub fn place_sprite(&mut self, sprite: &super::Sprite) -> Option<[f32; 4]> {
        self.sheet.place(sprite)
    }

    /// Places the glow of [`profile`](super::profile) on the sheet, for a renderer with no
    /// fragment program, where a loaded emitter draws without a sprite. `false` when one does
    /// and the sheet has no room left. Call it after every effect's sprite is placed, so that
    /// none of them moves.
    pub fn place_profile(&mut self) -> bool {
        if self.bare_emitters().next().is_none() {
            return true;
        }
        self.profile_cell = self
            .sheet
            .place(&super::profile::sprite())
            .map(|rect| super::profile::texel_middles(rect, self.sheet.side()));
        self.profile_cell.is_some()
    }

    /// Where [`Self::place_profile`] put it, for [`Quad::lay`](super::Quad::lay).
    #[must_use]
    pub fn profile_cell(&self) -> Option<[f32; 4]> {
        self.profile_cell
    }

    /// The emitters whose quads sample no sprite, each with its effect's name.
    pub fn bare_emitters(&self) -> impl Iterator<Item = (&str, &EmitterSpec)> {
        self.effects.iter().flat_map(|(name, effect)| {
            (effect.emitters.iter())
                .filter(|spec| spec.sheet_rect.is_none() || !spec.samples_sprite())
                .map(move |spec| (name.as_str(), spec))
        })
    }

    /// The effect loaded under `name`, if it loaded at all.
    ///
    /// `None` is the normal answer in a headless test with no disc, and the
    /// answer a caller must handle by drawing nothing.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&std::sync::Arc<Effect>> {
        self.effects
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, effect)| effect)
    }

    /// How many effects loaded.
    #[must_use]
    pub fn len(&self) -> usize {
        self.effects.len()
    }

    /// Whether nothing loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.effects.is_empty()
    }

    /// Their names, in load order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.effects.iter().map(|(name, _)| name.as_str())
    }

    /// The sprites every loaded effect draws with, for
    /// `oag_fx_render::psys::Pipeline::sync_sheet`.
    #[must_use]
    pub fn sheet(&self) -> &Sheet {
        &self.sheet
    }
}

impl Effect {
    /// The names of the emitters whose sprite loaded but did not fit the
    /// [`Library`]'s sheet, which draw the procedural profile instead.
    pub fn unplaced_sprites(&self) -> impl Iterator<Item = &str> {
        self.emitters
            .iter()
            .filter(|spec| {
                let sampled =
                    spec.render == Render::Billboard || spec.streak != StreakDraw::Procedural;
                sampled && spec.sprite.is_some() && spec.sheet_rect.is_none()
            })
            .map(|spec| spec.name.as_str())
    }
}

impl Effect {
    /// The emitters [`System::ignite`] starts: everything reachable as a child starts
    /// with its parent's particles, so what is left is a root or one of its siblings
    /// (the parser already flattened those in order).
    pub(super) fn roots_of(emitters: &[super::EmitterSpec]) -> Vec<usize> {
        let mut is_child = vec![false; emitters.len()];
        for spec in emitters {
            for child in [spec.particle_child, spec.death_child]
                .into_iter()
                .flatten()
            {
                is_child[child] = true;
            }
        }
        (0..emitters.len()).filter(|&i| !is_child[i]).collect()
    }
}

#[cfg(test)]
mod tests;
