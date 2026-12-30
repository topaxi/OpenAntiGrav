//! The race's particle library: what the craft's title throws, read off the craft's source,
//! then what the circuit's own data names, read off the circuit's (ADR-0112).
//!
//! On a single-source race the two are one title and one archive set, and the effects load in
//! the order [`oag_title::Effects::names_on`] lists them.

use super::*;

/// The two halves of a race's sources: the circuit's, and the craft's where it is another disc.
pub(crate) struct Sources<'a> {
    pub archives: &'a mut oag_assets::Archives,
    pub craft: &'a mut Option<oag_assets::Archives>,
    pub title: &'static oag_title::Title,
    pub craft_title: &'static oag_title::Title,
    pub track: &'a str,
    pub vex_geometry: bool,
    pub mode: Mode,
    /// Whether the circuit's own effects load too, not only what the craft can throw.
    pub scenery: bool,
}

pub(crate) fn load(sources: Sources<'_>, effects: &mut psys::Library, report: &mut Vec<String>) {
    let Sources {
        archives,
        craft,
        title,
        craft_title,
        track,
        vex_geometry,
        mode,
        scenery,
    } = sources;
    let platform = archives.layout.platform;
    let craft_platform = craft_of(craft, archives).layout.platform;
    // Only what the mode can fire: the sprite sheet does not hold every effect's pictures at once.
    let thrown = craft_title
        .effects
        .triggered_names_where(craft_platform, |trigger| match mode {
            Mode::Detonator => !trigger.is_pickup_only(),
            _ => !trigger.is_detonator_only(),
        });
    // A name the craft's table already threw is the circuit's too: one effect per name.
    let placed: Vec<&'static str> = title
        .effects
        .scenery
        .iter()
        .copied()
        .filter(|name| scenery && !thrown.contains(name))
        .collect();
    let circuit_weather = vex_geometry && title.looks.circuit_weather.applies(platform);
    let split = craft.is_some();
    let mut read = |from: &mut oag_assets::Archives,
                    owner: &'static oag_title::Title,
                    names: &[&'static str]| {
        Side {
            owner,
            track,
            circuit_weather,
        }
        .read(from, names, effects, report);
    };
    // The sprite memo is keyed by entry name, so two archive sets may not share one.
    if split {
        assets::sprite_memo::scoped(|| read(craft_of(craft, archives), craft_title, &thrown));
        assets::sprite_memo::scoped(|| read(archives, title, &placed));
    } else {
        assets::sprite_memo::scoped(|| {
            read(archives, craft_title, &thrown);
            read(archives, title, &placed);
        });
    }
}

/// The effects `triggers` name for `title`, read out of its archives: what a port loads of a
/// race that does not throw every effect.
pub(crate) fn load_triggers(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    track: &str,
    triggers: &[Option<oag_title::Trigger>],
    effects: &mut psys::Library,
    report: &mut Vec<String>,
) {
    let platform = archives.layout.platform;
    let names = title
        .effects
        .triggered_names_where(platform, |trigger| triggers.contains(&Some(trigger)));
    assets::sprite_memo::scoped(|| {
        Side {
            owner: title,
            track,
            circuit_weather: false,
        }
        .read(archives, &names, effects, report);
    });
}

/// One title's laws over the effects read out of its own archives.
struct Side<'a> {
    owner: &'static oag_title::Title,
    track: &'a str,
    circuit_weather: bool,
}

impl Side<'_> {
    fn read(
        &self,
        archives: &mut oag_assets::Archives,
        names: &[&'static str],
        effects: &mut psys::Library,
        report: &mut Vec<String>,
    ) {
        let platform = archives.layout.platform;
        let particle_laws = self.owner.looks.particle_laws.applies(platform);
        let psp_clip = self.owner.looks.psp_particle_clip.applies(platform);
        let dir = self.owner.race.effect_dir_for(self.track);
        // The walk, the near-camera law and the owner of the particle update are those of the
        // title whose archive the file is in: its cap word is only that title's record's, and so
        // are the flipbook's frame bytes and size bounds.
        let walk = self.owner.effects.colour_walk;
        let near = self.owner.effects.near_law;
        for &name in names {
            match listed_particle_effect(
                archives,
                dir,
                self.owner.effects,
                name,
                particle_laws
                    || (self.circuit_weather
                        && oag_title::engine_effects::WEATHER_EFFECTS.contains(&name)),
                walk,
                self.owner.effects,
            ) {
                Ok((mut effect, note)) => {
                    if let Some(law) = near {
                        effect.with_near_law(psys::NearLaw {
                            cull_depth: law.cull_depth,
                            fade_depth: law.fade_depth,
                            template_cap: law.template_cap.map(|(cap, _)| cap),
                            authored_template_caps: law.authored_template_caps.is_some(),
                        });
                    }
                    if psp_clip {
                        effect.with_psp_clip();
                    }
                    report.push(note);
                    effects.insert(name, effect);
                }
                Err(why) => report.push(format!("{why} - {name} will not be drawn")),
            }
        }
    }
}
