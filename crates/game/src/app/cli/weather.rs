//! The weather a capture draws, pinned to a still of the original.

use anyhow::{Context, Result, ensure};
use oag_fx::mist::PinnedLayer;
use oag_raceplay::{CaptureMist, CaptureWeather};

/// The weather a capture draws.
///
/// **Capture aids**: each needs `--screenshot` and none reaches a race a person plays, a network race
/// or a driven session. No menu row and no setting reads them.
#[derive(clap::Args, Debug)]
pub(crate) struct WeatherArgs {
    /// Draw no weather in the frame: no mist, no drops on the lens, no rain or snow. For a pair
    /// whose original had its weather switched off too.
    #[arg(
        long,
        requires = "screenshot",
        conflicts_with_all = ["connect", "online", "drive", "drive_file", "weather_mist", "weather_lens_dry"]
    )]
    pub(crate) weather_off: bool,

    /// Draw the mist overlay as the original's memory held it: its opacity, then for each of the
    /// two layers the zoom phase, the scroll (u, v), the turn (u, v) and the random UV offset
    /// (u, v), `15` numbers in all.
    #[arg(
        long,
        value_name = "OPACITY,PHASE,SU,SV,TU,TV,U,V,PHASE,SU,SV,TU,TV,U,V",
        requires = "screenshot",
        conflicts_with_all = ["connect", "online", "drive", "drive_file"]
    )]
    pub(crate) weather_mist: Option<String>,

    /// Wipe the raindrops off the lens, as the original's is once it has driven under cover. A
    /// craft posed straight under a roof keeps the open air's drops.
    #[arg(
        long,
        requires = "screenshot",
        conflicts_with_all = ["connect", "online", "drive", "drive_file"]
    )]
    pub(crate) weather_lens_dry: bool,
}

impl WeatherArgs {
    /// The pin the flags ask for, or `None` for a capture that asks for none.
    pub(crate) fn pin(&self) -> Result<Option<CaptureWeather>> {
        let mist = self.weather_mist.as_deref().map(parse_mist).transpose()?;
        let pin = CaptureWeather {
            off: self.weather_off,
            lens_dry: self.weather_lens_dry,
            mist,
        };
        Ok((pin != CaptureWeather::default()).then_some(pin))
    }
}

fn parse_mist(text: &str) -> Result<CaptureMist> {
    let numbers = text
        .split(',')
        .map(|part| {
            let value: f32 = part
                .trim()
                .parse()
                .with_context(|| format!("--weather-mist: {part:?} is not a number"))?;
            ensure!(value.is_finite(), "--weather-mist: {part:?} is not finite");
            Ok(value)
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        numbers.len() == 15,
        "--weather-mist takes the opacity and seven numbers for each of two layers, not {}",
        numbers.len()
    );
    let layer = |at: usize| PinnedLayer {
        phase: numbers[at],
        scroll: [numbers[at + 1], numbers[at + 2]],
        turn: [numbers[at + 3], numbers[at + 4]],
        offset: [numbers[at + 5], numbers[at + 6]],
    };
    Ok(CaptureMist {
        opacity: numbers[0],
        layers: [layer(1), layer(8)],
    })
}
