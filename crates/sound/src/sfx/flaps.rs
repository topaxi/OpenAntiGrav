//! Wipeout 2048's air-brake cues: `flaps_l` and `flaps_r` for a team craft,
//! `ZONE_Airbrake` for a Zone craft, posted dry for the player alone when an air-brake
//! button is pressed (`docs/ghidra/functions/vita-2048-eu-v104/gearbox.md`,
//! "The flap cues").

use oag_audio::{Bus, Mixer, VoiceId};
use oag_core::rng::Rng;
use oag_formats::sblk;
use oag_gameplay::cue::Cue;
use oag_title::SequenceTick;

use super::banks::load_cue_record;
use super::layers::{self, CueVoice, Where, start as start_voices};

/// A cue's voices at one pick.
type Alternates = Vec<Vec<CueVoice>>;

/// The team cues are louder above this speed field (km/h).
const TEAM_FULL_ABOVE: f32 = 80.0;
/// The Zone cue is louder from this speed field (km/h).
const ZONE_FULL_FROM: f32 = 10.0;
/// The level below those.
const QUIET: f32 = 0.7;

/// The race's air-brake cues, decoded from the ship bank the crossfade reads.
#[derive(Debug, Clone, Default)]
pub struct Set {
    /// `flaps_l` and `flaps_r`, each walked for the internal view and the chase view.
    team: [[Alternates; 2]; 2],
    /// `ZONE_Airbrake`, which takes no cue variables.
    zone: Alternates,
}

impl Set {
    /// Whether the race has any of the cues.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.zone.is_empty() && self.team.iter().flatten().all(Vec::is_empty)
    }

    /// Posts `cue` (`FlapLeft` or `FlapRight`), dry, as the craft update does. A Zone craft
    /// posts its one cue for either side. Returns the voices started.
    pub fn play(
        &self,
        mixer: &mut Mixer,
        rng: &mut Rng,
        cue: Cue,
        speed_field: f32,
        internal_view: bool,
    ) -> Vec<VoiceId> {
        let side = usize::from(cue == Cue::FlapRight);
        let (alternates, full) = if self.zone.is_empty() {
            (
                &self.team[side][usize::from(!internal_view)],
                speed_field > TEAM_FULL_ABOVE,
            )
        } else {
            (&self.zone, speed_field >= ZONE_FULL_FROM)
        };
        if alternates.is_empty() {
            return Vec::new();
        }
        let pick = rng.below(alternates.len() as u32) as usize;
        let at = Where {
            gain: if full { 1.0 } else { QUIET },
            ..Where::DRY
        };
        start_voices(mixer, &alternates[pick], Bus::Sfx, at)
    }
}

/// Reads the cues out of `bank`. Only a hashed (2048) bank is looked in; a team bank holds
/// the pair and the Zone bank holds `ZONE_Airbrake`. Never fails.
pub(super) fn load(bank: &sblk::Bank, entry: &str, report: &mut Vec<String>) -> Set {
    let mut set = Set::default();
    if !bank.is_hashed() {
        return set;
    }
    if bank.cue_named_or_hashed("ZONE_Airbrake").is_some() {
        match alternates(bank, "ZONE_Airbrake", [0; 4]) {
            Ok(zone) => set.zone = zone,
            Err(e) => report.push(format!("flaps: ZONE_Airbrake not loaded: {e:#}")),
        }
    } else {
        for (side, name) in ["flaps_l", "flaps_r"].into_iter().enumerate() {
            // The craft update hands the cue variables `[1, 1, perspective, 1]`,
            // perspective 0 in the cockpit and 1 behind the craft.
            for (view, perspective) in [0, 1].into_iter().enumerate() {
                match alternates(bank, name, [1, 1, perspective, 1]) {
                    Ok(walked) => set.team[side][view] = walked,
                    Err(e) => report.push(format!("flaps: {name} not loaded: {e:#}")),
                }
            }
        }
    }
    if !set.is_empty() {
        report.push(format!("flaps: air-brake cues from {entry}"));
    }
    set
}

fn alternates(bank: &sblk::Bank, name: &str, variables: [i8; 4]) -> anyhow::Result<Alternates> {
    let record = bank
        .cue_named_or_hashed(name)
        .ok_or_else(|| anyhow::anyhow!("{name:?} names no cue in {}", bank.name))?;
    let walking = layers::Walking {
        hashed: true,
        parameters: Some(variables),
        ..layers::Walking::default()
    };
    let Some(timelines) = layers::timelines(bank, name, SequenceTick::Vita, walking)? else {
        // The cockpit's list of `flaps_l` and `flaps_r` adds a modulator (`0x04`) the walk
        // does not model. It plays the cue's waveforms alone, centred and unmodulated, as the
        // gearbox's one-shots do.
        let (loaded, _) = load_cue_record(bank, &record, name)?;
        return Ok(loaded
            .waveforms
            .into_iter()
            .map(|(sound, looping)| vec![CueVoice::plain(sound, looping).limited(&loaded.limits)])
            .collect());
    };
    // The bend draw is made here, once per load, with a fixed generator.
    let mut rng = Rng::new(u64::from(record.index));
    Ok(timelines.iter().map(|t| t.voices(&mut rng)).collect())
}
