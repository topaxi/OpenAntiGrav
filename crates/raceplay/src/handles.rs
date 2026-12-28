//! A race's effects, resolved once at load: each [`Trigger`] to the loaded
//! effect it plays, or nothing.
//!
//! A string lookup in [`oag_fx::psys::Library`] at each firing (some every
//! frame) would let a misspelt name draw nothing and say nothing. Firing sites index this by
//! [`Trigger`] instead: the name is read once, off the title's own table
//! ([`oag_title::Effects`]), and a trigger that does not exist is a compile
//! error. The [`Library`] stays for what only the
//! circuit's own data can name (placed scenery, weather) and for the sprite
//! sheet every loaded effect shares.

use oag_fx::psys::{Effect, Library};
use oag_title::Trigger;
use std::sync::Arc;

/// Each [`Trigger`]'s loaded effect.
#[derive(Debug, Clone)]
pub struct EffectHandles {
    slots: [Option<Arc<Effect>>; Trigger::COUNT],
    /// Triggers whose effect was lent: see [`Self::lending`].
    lent: [bool; Trigger::COUNT],
    quake_look: oag_title::QuakeLook,
    /// The Quake a circuit with `<VrFx>` plays, loaded: see [`Self::with_vr_fx`].
    quake_vr: Option<(Arc<Effect>, oag_title::QuakeLook)>,
    /// [`Self::with_vr_fx`] swapped the Quake.
    vr_quake: bool,
    #[cfg(feature = "view")]
    own: crate::extension_effects::ModEffects,
    #[cfg(feature = "view")]
    shaders: crate::extension_shaders::ModShaders,
}

impl Default for EffectHandles {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
            lent: [false; Trigger::COUNT],
            quake_look: oag_title::QuakeLook::track(oag_title::Origin::Measured),
            quake_vr: None,
            vr_quake: false,
            #[cfg(feature = "view")]
            own: crate::extension_effects::ModEffects::default(),
            #[cfg(feature = "view")]
            shaders: crate::extension_shaders::ModShaders::default(),
        }
    }
}

impl EffectHandles {
    /// Resolves every trigger `title` answers against what `library` loaded.
    /// A trigger the title leaves unread, or whose effect did not load, stays
    /// empty; the loader has already reported the missing name.
    #[must_use]
    pub fn resolve(title: &oag_title::Title, library: &Library) -> Self {
        let mut handles = Self {
            quake_look: title.effects.quake_look,
            ..Self::default()
        };
        handles.quake_vr = title.effects.quake_vr.and_then(|vr| {
            let effect = library.get(vr.effect.effect)?;
            Some((effect.clone(), vr.look))
        });
        for trigger in Trigger::ALL {
            handles.slots[trigger.index()] = title
                .effect_on(trigger)
                .and_then(|spec| library.get(spec.effect))
                .cloned();
        }
        handles
    }

    /// A race on a circuit whose `<VrFx>` is on plays the title's VR Quake and its look in place
    /// of the ordinary ones. Nothing changes where the title names none or it did not load.
    #[must_use]
    pub fn with_vr_fx(mut self, vr_fx: bool) -> Self {
        if let (true, Some((effect, look))) = (vr_fx, self.quake_vr.take()) {
            self.slots[Trigger::Quake.index()] = Some(effect);
            self.quake_look = look;
            self.vr_quake = true;
        }
        self
    }

    /// Whether the Quake is the title's VR one.
    #[must_use]
    pub fn vr_quake(&self) -> bool {
        self.vr_quake
    }

    /// Adds the effects the race's mods ship (`fire-effect`'s own half).
    #[cfg(feature = "view")]
    #[must_use]
    pub fn with_own(mut self, own: crate::extension_effects::ModEffects) -> Self {
        self.own = own;
        self
    }

    /// Adds the shaders the race's mods ship.
    #[cfg(feature = "view")]
    #[must_use]
    pub fn with_shaders(mut self, shaders: crate::extension_shaders::ModShaders) -> Self {
        self.shaders = shaders;
        self
    }

    /// The race's mod shaders.
    #[cfg(feature = "view")]
    #[must_use]
    pub fn shaders(&self) -> &crate::extension_shaders::ModShaders {
        &self.shaders
    }

    #[cfg(feature = "view")]
    pub(crate) fn shaders_mut(&mut self) -> &mut crate::extension_shaders::ModShaders {
        &mut self.shaders
    }

    /// Plays `effect` on `trigger` in place of what the title's own table names (a mod's
    /// takeover). `None` leaves the trigger as it was.
    #[must_use]
    pub fn lending(mut self, trigger: Trigger, effect: Option<Arc<Effect>>) -> Self {
        if effect.is_some() {
            self.slots[trigger.index()] = effect;
            self.lent[trigger.index()] = true;
        }
        self
    }

    /// Whether `trigger` plays an effect [`Self::lending`] put there, which its title's own table
    /// does not name.
    #[must_use]
    pub fn is_lent(&self, trigger: Trigger) -> bool {
        self.lent[trigger.index()]
    }

    /// Plays nothing on `trigger`: a title's own trail-hit burst its original never fires.
    #[must_use]
    pub fn without(mut self, trigger: Trigger) -> Self {
        self.slots[trigger.index()] = None;
        self.lent[trigger.index()] = false;
        self
    }

    /// The effect `index` of mod `mod_id`, if it loaded.
    #[cfg(feature = "view")]
    #[must_use]
    pub fn own(&self, mod_id: &str, index: u16) -> Option<&crate::extension_effects::OwnEffect> {
        self.own.get(mod_id, index)
    }

    /// The effect `trigger` plays, if it loaded.
    #[must_use]
    pub fn get(&self, trigger: Trigger) -> Option<&Arc<Effect>> {
        self.slots[trigger.index()].as_ref()
    }

    /// How the title places the Quake wave's effect in its frame.
    #[must_use]
    pub fn quake_look(&self) -> oag_title::QuakeLook {
        self.quake_look
    }

    /// Puts `effect` on `trigger`. What a test uses to stand an effect in,
    /// the way [`Library::insert`] did before.
    pub fn insert(&mut self, trigger: Trigger, effect: Effect) {
        self.slots[trigger.index()] = Some(Arc::new(effect));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A library holding the title's Quake and its VR one, told apart by their names.
    fn quake_pair() -> Library {
        let mut library = Library::new();
        for name in ["WO_QUAKE", "WO_QUAKE_VR"] {
            let blob = crate::tests::respawn::one_emitter_pob(name, 0);
            let effect = Effect::parse(&blob, oag_fx::psys::ColourScale::Full).expect("parses");
            library.insert(name, effect);
        }
        library
    }

    #[test]
    fn a_vr_circuit_swaps_pures_quake_and_drops_its_lift() {
        let library = quake_pair();
        let plain = EffectHandles::resolve(oag_pure::TITLE, &library).with_vr_fx(false);
        let vr = EffectHandles::resolve(oag_pure::TITLE, &library).with_vr_fx(true);
        let quake = |h: &EffectHandles| h.get(Trigger::Quake).cloned().expect("a quake");
        assert!(Arc::ptr_eq(
            &quake(&plain),
            library.get("WO_QUAKE").unwrap()
        ));
        assert!(Arc::ptr_eq(
            &quake(&vr),
            library.get("WO_QUAKE_VR").unwrap()
        ));
        assert_eq!(plain.quake_look().lift, 10.0);
        assert_eq!(vr.quake_look().lift, 0.0);
    }

    #[test]
    fn a_title_with_no_vr_quake_keeps_its_own() {
        let library = quake_pair();
        let handles = EffectHandles::resolve(oag_pulse::TITLE, &library).with_vr_fx(true);
        assert!(Arc::ptr_eq(
            handles.get(Trigger::Quake).unwrap(),
            library.get("WO_QUAKE").unwrap()
        ));
    }

    #[test]
    fn a_trigger_is_empty_until_its_effect_loaded() {
        let handles = EffectHandles::resolve(oag_pulse::TITLE, &Library::new());
        assert!(Trigger::ALL.iter().all(|&t| handles.get(t).is_none()));
    }
}
