//! A mod's own particle effects: what a module's `fire-effect` can name beside the
//! title's. The mod's `[effects]` files are parametric TOML
//! (`oag_fx::psys::parametric`), read on the load thread with the race, added to the
//! race's effect library after every title effect, and played at the craft's nozzle.
//!
//! A file that fails to read, parse or validate draws nothing; the loader report names
//! it and the race runs. Effects are render-side outputs: never hashed, never in the
//! simulation.

/// What a module's `fire-effect` asked for: a title's trigger, or the sending mod's own
/// effect by its place in the mod's `[effects]`.
#[derive(Debug, Clone, PartialEq)]
pub enum Fired {
    /// The title's own effect for a trigger.
    Title(oag_title::effects::Trigger),
    /// The mod's own.
    Own {
        /// The sending mod.
        mod_id: String,
        /// Its place in the mod's `[effects]`, in name order.
        index: u16,
    },
    /// The sending mod's own effect, ended where `fire-mod-effect-ahead` placed it for a craft:
    /// every surface of it that mod placed for that slot (`stop-mod-effect`).
    Stop {
        /// The sending mod.
        mod_id: String,
        /// Its place in the mod's `[effects]`, in name order.
        index: u16,
    },
    /// The sending mod's own effect, played at a point of the road ahead of a craft
    /// (`fire-mod-effect-ahead`) rather than at its nozzle.
    OwnAt {
        /// The sending mod.
        mod_id: String,
        /// Its place in the mod's `[effects]`, in name order.
        index: u16,
        /// Where, in the world.
        at: oag_core::math::Vec3,
        /// The road's up there.
        up: oag_core::math::Vec3,
    },
    /// The sending mod's own effect, played once at a world point (`fire-mod-effect-at`):
    /// a guest's projectile in flight.
    OwnPoint {
        /// The sending mod.
        mod_id: String,
        /// Its place in the mod's `[effects]`, in name order.
        index: u16,
        /// Where, in the world.
        at: oag_core::math::Vec3,
    },
}

#[cfg(feature = "view")]
pub use view::*;

#[cfg(feature = "view")]
mod view {
    use std::sync::Arc;

    use oag_fx::psys::parametric;
    use oag_fx::psys::sprite::Sprite;
    use oag_fx::psys::{Effect, Library};

    use oag_fx::psys::parametric::Axis;

    use super::Fired;

    /// A mod's surface standing on the stage, kept so `stop-mod-effect` can end it.
    #[derive(Debug, Clone)]
    pub struct Surface {
        slot: usize,
        mod_id: String,
        index: u16,
        playing: oag_fx::psys::Playing,
    }

    /// Surfaces remembered: the stage holds a handful at once, and the oldest of these is
    /// forgotten first.
    const MAX_SURFACES: usize = 64;

    use crate::extensions::Source;

    /// One loaded effect of a mod and how to aim it.
    #[derive(Debug, Clone)]
    pub struct OwnEffect {
        /// The playable effect, its sprites placed on the race's sheet.
        pub effect: Arc<Effect>,
        /// Where its cone axis points on a craft.
        pub axis: Axis,
        /// Per emitter, whether it asked for a trail's hue ([`parametric::Parsed::trail_tinted`]).
        /// Only a trail-hit takeover has one to give.
        pub trail_tinted: Vec<bool>,
    }

    /// Every mod's loaded effects, by mod id, each in the mod's `[effects]` order; a slot
    /// is `None` where the file did not load.
    #[derive(Debug, Clone, Default)]
    pub struct ModEffects(pub Vec<(String, Vec<Option<OwnEffect>>)>);

    impl ModEffects {
        /// The effect `index` of mod `mod_id`, if it loaded.
        #[must_use]
        pub fn get(&self, mod_id: &str, index: u16) -> Option<&OwnEffect> {
            self.0
                .iter()
                .find(|(id, _)| id == mod_id)?
                .1
                .get(usize::from(index))?
                .as_ref()
        }
    }

    /// A disc texture as the particle sprite it is: its base level, where that is plain
    /// RGBA8 (a block-compressed or GPU-resident one is refused by name).
    ///
    /// # Errors
    ///
    /// A texture this cannot read the pixels of.
    pub fn sprite_of(texture: &oag_mesh::mesh::ModelTexture) -> Result<Sprite, String> {
        use oag_mesh::mesh::Texels;
        let base = match &texture.texels {
            Texels::Rgba8(texels) => texels.as_slice(),
            Texels::Chain(levels) | Texels::Authored(levels) => {
                levels.first().map_or(&[][..], Vec::as_slice)
            }
            _ => return Err(format!("{} is not stored as plain RGBA8", texture.label)),
        };
        let (width, height) = (
            u16::try_from(texture.width).map_err(|e| e.to_string())?,
            u16::try_from(texture.height).map_err(|e| e.to_string())?,
        );
        if base.len() != usize::from(width) * usize::from(height) * 4 {
            return Err(format!("{}: unexpected texel count", texture.label));
        }
        Ok(Sprite {
            width,
            height,
            rgba: base.into(),
            chain: None,
        })
    }

    /// The key an effect has in the race's [`Library`].
    #[cfg(feature = "extensions")]
    fn key(mod_id: &str, name: &str) -> String {
        format!("mod:{mod_id}/{name}")
    }

    /// Reads, parses and places the `[effects]` of every mod that is on for this race.
    /// Each lands in `library` after everything the title loaded, so no title sprite's
    /// place on the sheet moves. A file that is missing or refused is named in `report`
    /// and draws nothing.
    #[must_use]
    pub fn load(
        sources: &[Source],
        title: &str,
        foreign_track: Option<&std::path::Path>,
        shaders: &crate::extension_shaders::ModShaders,
        library: &mut Library,
        host: &mut dyn FnMut(&str, &str) -> Result<Sprite, String>,
        report: &mut Vec<String>,
    ) -> ModEffects {
        #[cfg(not(feature = "extensions"))]
        {
            let _ = (
                sources,
                title,
                foreign_track,
                shaders,
                library,
                host,
                report,
            );
            ModEffects::default()
        }
        #[cfg(feature = "extensions")]
        {
            let mut seen = std::collections::BTreeSet::new();
            let mut out = ModEffects::default();
            for source in crate::extensions::for_race(sources, title, foreign_track) {
                if source.effects.is_empty() || !seen.insert(source.mod_id.clone()) {
                    continue;
                }
                let mut loaded = Vec::new();
                for (name, path) in &source.effects {
                    let label = format!("mod {}: effect {name}", source.mod_id);
                    match read(
                        source,
                        path,
                        shaders,
                        library,
                        host,
                        &key(&source.mod_id, name),
                    ) {
                        Ok(own) => {
                            report.push(format!("{label}: {path} loaded"));
                            report.extend(crate::assets::sheet_note(
                                &key(&source.mod_id, name),
                                library,
                            ));
                            loaded.push(Some(own));
                        }
                        Err(why) => {
                            let line = format!("{label} left out: {why}; draws nothing");
                            log::info!("{line}");
                            report.push(line);
                            loaded.push(None);
                        }
                    }
                }
                out.0.push((source.mod_id.clone(), loaded));
            }
            out
        }
    }

    /// A picture an effect file names in its mod: a PNG, or this project's `.oagmask` text
    /// mask.
    ///
    /// # Errors
    ///
    /// A blob that is neither.
    pub(crate) fn picture(path: &str, bytes: &[u8]) -> Result<Sprite, String> {
        if path.to_ascii_lowercase().ends_with(".oagmask") {
            return Sprite::from_mask(bytes).ok_or_else(|| format!("{path}: not an OAGMASK"));
        }
        let (width, height, rgba) = crate::extensions::decode_png(bytes)?;
        Ok(Sprite {
            width: u16::try_from(width).map_err(|e| e.to_string())?,
            height: u16::try_from(height).map_err(|e| e.to_string())?,
            rgba: rgba.into(),
            chain: None,
        })
    }

    /// Parses the effect file `bytes` (named `path`) and places it in `library` under `key`.
    ///
    /// # Errors
    ///
    /// The first thing wrong with the file or a picture or shader it names.
    pub(crate) fn place(
        path: &str,
        bytes: Vec<u8>,
        texture: &mut dyn FnMut(&parametric::TextureRef<'_>) -> Result<Sprite, String>,
        shader: &mut dyn FnMut(&str) -> Result<u16, String>,
        library: &mut Library,
        key: &str,
    ) -> Result<OwnEffect, String> {
        let text = String::from_utf8(bytes).map_err(|e| format!("{path}: {e}"))?;
        let parsed =
            parametric::parse(&text, texture, shader).map_err(|e| format!("{path}: {e}"))?;
        library.insert(key, parsed.effect);
        let effect = library
            .get(key)
            .cloned()
            .ok_or_else(|| "the library kept no effect".to_string())?;
        Ok(OwnEffect {
            effect,
            axis: parsed.axis,
            trail_tinted: parsed.trail_tinted,
        })
    }

    #[cfg(feature = "extensions")]
    fn read(
        source: &Source,
        path: &str,
        shaders: &crate::extension_shaders::ModShaders,
        library: &mut Library,
        host: &mut dyn FnMut(&str, &str) -> Result<Sprite, String>,
        key: &str,
    ) -> Result<OwnEffect, String> {
        let bytes = (source.files)(path)?;
        let mut texture = |wanted: &parametric::TextureRef<'_>| -> Result<Sprite, String> {
            match *wanted {
                parametric::TextureRef::Mod(name) => picture(name, &(source.files)(name)?),
                parametric::TextureRef::Host { entry, name } => host(entry, name),
            }
        };
        let mut shader = |name: &str| shaders.place_by_name(source, name);
        place(path, bytes, &mut texture, &mut shader, library, key)
    }

    impl crate::RaceView {
        /// Plays one `fire-effect` at its craft's nozzle (the hull's back end): the
        /// title's effect for a trigger, or the mod's own; one that is absent draws
        /// nothing.
        pub(crate) fn play_fired(&mut self, core: &crate::SimRace, slot: usize, fired: &Fired) {
            let (effect, axis) = match fired {
                Fired::Title(trigger) => (self.handles.get(*trigger).cloned(), Axis::Up),
                Fired::Stop { mod_id, index } => {
                    let stage = &mut self.stage;
                    self.surfaces.retain(|held| {
                        let hit = (held.slot, held.mod_id.as_str(), held.index)
                            == (slot, mod_id.as_str(), *index);
                        if hit {
                            stage.kill_surface(held.playing);
                        }
                        !hit
                    });
                    return;
                }
                Fired::Own { mod_id, index }
                | Fired::OwnAt { mod_id, index, .. }
                | Fired::OwnPoint { mod_id, index, .. } => {
                    let own = self.handles.own(mod_id, *index);
                    (
                        own.map(|own| own.effect.clone()),
                        own.map_or(Axis::Up, |own| own.axis),
                    )
                }
            };
            let Some(effect) = effect else {
                return;
            };
            if let Fired::OwnAt {
                mod_id,
                index,
                at,
                up,
            } = fired
            {
                if let Some(playing) = self.stage.play_held(&effect, *at, 1.0) {
                    self.stage.orient_surface(playing, *up);
                    if self.surfaces.len() >= MAX_SURFACES {
                        self.surfaces.remove(0);
                    }
                    self.surfaces.push(Surface {
                        slot,
                        mod_id: mod_id.clone(),
                        index: *index,
                        playing,
                    });
                }
                return;
            }
            if let Fired::OwnPoint { at, .. } = fired {
                self.stage.play(&effect, *at, 1.0);
                return;
            }
            let ship = &core.sim.world.ships[slot];
            // The nozzle is the hull's back end along the body's heading; a mod's rear
            // effect points its cone axis away from the nose.
            let body = &ship.physics.body;
            let back = -body.forward();
            let at = body.position + back * (ship.handling.dimensions.length * 0.5);
            if matches!(fired, Fired::Own { .. }) {
                self.stage.play_aimed(&effect, at, axis, back, body.up());
            } else {
                self.stage.play(&effect, at, 1.0);
            }
        }
    }
}
