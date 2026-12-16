//! The enabled mods' effects on the disc's triggers: an `[effects]` entry with an `as`
//! plays on that trigger in place of what the disc authors
//! (`docs/tools/mods.md`, "Effects that take over a trigger").
//!
//! The files are the mods' own, read when the race loads and played through the same
//! system as the disc's effects. No module runs for them, so they need no `extensions`
//! feature. Render-side only. An effect that does not load is named in the loader report
//! and its trigger keeps the disc's.
//!
//! An emitter with `tint = "trail"` on a trail-hit trigger is redrawn here in the hue of the
//! trail that raises it ([`TrailColours`], `docs/formats/mod-effect.md`).

use std::collections::BTreeMap;
use std::sync::Arc;

use oag_assets::Archives;
use oag_fx::exhaust::{FlareTexture, TrailLaw, hd};
use oag_fx::psys::parametric::TextureRef;
use oag_fx::psys::sprite::Sprite;
use oag_fx::psys::{self, Effect, Tint};
use oag_source::layers::{Claim, TakenEffect};
use oag_title::Trigger;

use crate::extension_effects::{OwnEffect, picture, place};
use crate::{EffectHandles, Options};

/// The colour of the trail each trail-hit trigger is raised by, `None` where the race has none to
/// read.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct TrailColours {
    /// [`Trigger::TrailHitship`]: the title's ribbon, or HD's classic tube.
    classic: Option<[f32; 3]>,
    /// [`Trigger::TrailHitshipRed`]: HD's Fury tube. The ribbon titles have no red trail.
    fury: Option<[f32; 3]>,
}

impl TrailColours {
    /// From the ribbon textures the race loaded: `noise` and, for an authored tube, `shape`
    /// (`crate::assets::trail_texture`). A PSP-preset ribbon's colour is its layers'
    /// ([`TrailLaw::ribbon_colour`]), an authored tube's its textures' and vertex tint's
    /// ([`hd::mean_colour`]).
    pub(crate) fn read(
        exhaust: &oag_title::exhaust::Exhaust,
        ps2_trail: bool,
        noise: Option<&FlareTexture>,
        shape: Option<&FlareTexture>,
    ) -> Self {
        let Some(noise) = noise else {
            return Self::default();
        };
        match exhaust {
            oag_title::exhaust::Exhaust::Named(_) => Self {
                classic: Some(TrailLaw::for_ps2(ps2_trail).ribbon_colour(noise.mean_rgb())),
                fury: None,
            },
            oag_title::exhaust::Exhaust::Authored { .. } => {
                let Some(shape) = shape else {
                    return Self::default();
                };
                // The tube's second slot is the red texture, the coverage the blue one.
                let (blue, red) = (shape.mean_rgb(), noise.mean_rgb());
                Self {
                    classic: Some(hd::mean_colour(blue, red, 0.0)),
                    fury: Some(hd::mean_colour(blue, red, 1.0)),
                }
            }
            oag_title::exhaust::Exhaust::Unread => Self::default(),
        }
    }

    fn of(&self, trigger: Trigger) -> Option<[f32; 3]> {
        match trigger {
            Trigger::TrailHitship => self.classic,
            Trigger::TrailHitshipRed => self.fury,
            _ => None,
        }
    }
}

/// What [`load`] read: each effect with the trigger it takes over, and what the loader
/// report should say of them.
#[derive(Debug, Default)]
pub(crate) struct Loaded {
    effects: Vec<(Trigger, Arc<Effect>)>,
    notes: Vec<String>,
}

impl Loaded {
    /// `handles` with each effect on its trigger, the notes added to `report`.
    pub(crate) fn lend(self, handles: EffectHandles, report: &mut Vec<String>) -> EffectHandles {
        report.extend(self.notes);
        self.effects
            .into_iter()
            .fold(handles, |handles, (trigger, effect)| {
                handles.lending(trigger, Some(effect))
            })
    }
}

/// What the enabled mods play on the triggers of a race of `craft_title`, whose own source
/// `archives` is (its platform decides a claim's pressing), read into `library` after
/// everything already there, so no sprite on the sheet moves.
pub(crate) fn load(
    options: &Options,
    craft_title: &oag_title::Title,
    archives: &mut Archives,
    library: &mut psys::Library,
    trails: TrailColours,
) -> Loaded {
    let layering = options.layering();
    let claims = layering.effect_claims(craft_title, archives.layout.platform);
    // A picture the mod does not hold is an entry of those archives, such as one the mod
    // carries under `fallback/<title>/`; a host texture is a circuit's of that disc.
    let mut disc = |wanted: &TextureRef<'_>| match *wanted {
        TextureRef::Mod(entry) => picture(
            entry,
            &archives
                .read_name(entry)
                .map_err(|_| format!("{entry}: neither in the mod nor the archives"))?,
        ),
        TextureRef::Host { entry, name } => {
            crate::foreign::art::host_texture(archives, entry, name)
                .and_then(|texture| crate::extension_effects::sprite_of(&texture))
        }
    };
    load_claims(&claims, &mut disc, library, trails)
}

/// [`load`] of `claims`, with `disc` answering for a picture the mod does not hold. A file
/// claimed on several triggers is read once.
pub(crate) fn load_claims(
    claims: &[Claim<'_>],
    disc: &mut dyn FnMut(&TextureRef<'_>) -> Result<Sprite, String>,
    library: &mut psys::Library,
    trails: TrailColours,
) -> Loaded {
    let mut loaded = Loaded::default();
    let mut read: BTreeMap<String, Option<OwnEffect>> = BTreeMap::new();
    for claim in claims {
        let Claim {
            trigger,
            mod_id,
            effect,
            also,
        } = claim;
        let key = format!("takes:{mod_id}/{}", effect.name);
        let label = format!("mod {mod_id}: effect {}", effect.name);
        let found =
            read.entry(key.clone())
                .or_insert_with(|| match one(effect, disc, library, &key) {
                    Ok(found) => {
                        loaded
                            .notes
                            .extend(crate::assets::sheet_note(&key, library));
                        Some(found)
                    }
                    Err(why) => {
                        loaded.notes.push(format!("{label} left out: {why}"));
                        None
                    }
                });
        match found {
            Some(found) => {
                loaded.notes.push(format!(
                    "{label} ({}) plays on {} in place of the disc's",
                    effect.file,
                    trigger.name()
                ));
                let mut drawn = found.effect.clone();
                if found.trail_tinted.contains(&true) {
                    match trails.of(*trigger) {
                        Some(colour) => {
                            drawn =
                                Arc::new(drawn.tinted(&found.trail_tinted, Tint::towards(colour)));
                            loaded.notes.push(format!(
                                "{label}: drawn in the hue of the trail on {}",
                                trigger.name()
                            ));
                        }
                        None => loaded.notes.push(format!(
                            "{label}: no trail colour on {}, so it keeps its own",
                            trigger.name()
                        )),
                    }
                }
                loaded.effects.push((*trigger, drawn));
            }
            None => loaded
                .notes
                .push(format!("{}: the disc's effect plays there", trigger.name())),
        }
        for other in also {
            loaded.notes.push(format!(
                "mod {other} claims {} too and is left out: {mod_id} loads first",
                trigger.name()
            ));
        }
    }
    loaded
}

/// One effect file and the pictures it names, the mod's own first.
fn one(
    effect: &TakenEffect,
    disc: &mut dyn FnMut(&TextureRef<'_>) -> Result<Sprite, String>,
    library: &mut psys::Library,
    key: &str,
) -> Result<OwnEffect, String> {
    let files = &effect.files.0;
    let bytes = files(&effect.file)?;
    let mut texture = |wanted: &TextureRef<'_>| match *wanted {
        TextureRef::Mod(name) => match files(name) {
            Ok(bytes) => picture(name, &bytes),
            Err(_) => disc(wanted),
        },
        TextureRef::Host { .. } => disc(wanted),
    };
    let mut shader = |name: &str| Err(format!("{name}: a takeover names no shader"));
    place(&effect.file, bytes, &mut texture, &mut shader, library, key)
}

#[cfg(test)]
mod tests;
