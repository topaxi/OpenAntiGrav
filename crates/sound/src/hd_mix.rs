//! An authored mix: a row of group volumes per game state, and the law that
//! turns a slider and a group into a gain. HD's and 2048's run here, each under
//! its own [`Law`].
//!
//! 2048's ([`Law::Linear`]) is read off its executable,
//! `docs/ghidra/functions/vita-2048-eu-v104/group-volumes.md`; everything below
//! is HD's ([`Law::Hd`]).
//!
//! Everything HD plays goes through `Data\sound\GlobalAudioConfig.xml`'s
//! `ParameterMaps`: one `GroupVolumes` row (`music`, `user1` to `user12`) per
//! game state and channel layout, parsed at boot by `FUN_0030d0b0` into the
//! sound system at `0x00b6cc90 + 0x6a0 + 0xb8 * state`. The live group array
//! (`+0x308`, thirteen floats) chases the active state's row. Measured on RPCS3,
//! `docs/formats/hd-xfx.md` "The authored mix":
//!
//! - the **music** chain is `slider * group`, linear in both (halving either
//!   halves the dump's RMS: 0.48x and 0.52x);
//! - the **SFX** chain is `(slider * group)^2` per voice, folded into the
//!   hardware gain (the player's engine voices read `K = 0.295, 0.074, 0.018` at
//!   groups `0.68, 0.34, 0.17` with the slider at `0.8`);
//! - both sliders default to `80 %` (`default="80%"` in the options screen's
//!   XML), and the profile the original ran on read `0.8` for both.
//!
//! The port plays the **Stereo** row: the layout byte read on RPCS3 was `2`, the
//! code's stereo branch; a surround layout reads another row, differing only in
//! `user4` (`0.9` against `0.95`) in the rows measured.
//!
//! # What is chosen, not measured
//!
//! - [`SMOOTHING`]: the live array chases its target exponentially; one reading
//!   (a group falling from `1.1` to `0.001` in about 1.5 s) fits `0.025` per
//!   256-sample frame, and the XML's transition speeds are not applied beyond it.
//! - Which group a cue belongs to, other than the engine (`user7`, read off the
//!   player's voices) and the circuit's emitters (`user8`, the only audible group
//!   with the others zero): the `USER1..12` comment in the `DATA00` copy of the
//!   file is the only source, and it is not traced.

use oag_audio::{Bus, GROUPS, Mixer};

use super::Audio;
use super::library::Library;

/// The options screen's authored default for both sliders, `default="80%"`.
pub const SLIDER_DEFAULT: f32 = 0.8;

/// This port's own unity against HD's: a sound's `pan_volume_gain` is
/// `2 * a^2 * t^2` (`oag_audio::spatial::pan_volume_gain`) and HD's hardware
/// gain is `K * a^2 * t^2` with `K = (slider * group)^2`, so the bus divides
/// the two out.
pub const PSP_UNITY: f32 = 2.0;

/// The fraction of the way a live group moves to its target per 256-sample
/// frame. Chosen, not measured: see the module documentation.
pub const SMOOTHING: f32 = 0.025;

/// Frames of 256 samples in one 60 Hz tick at 48 kHz (`800 / 256`).
const FRAMES_PER_TICK: f32 = 3.125;

/// Ticks of 60 Hz in one of the 30 updates a second Wipeout 2048 runs its mix on.
const VITA_UPDATES_PER_TICK: f32 = 0.5;

/// Whose mix a set of rows is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Law {
    /// HD's: `(slider * group)^2` per effects voice, the two groups it plays chosen here.
    #[default]
    Hd,
    /// 2048's: `slider * group`, linear, every voice on the group its cue record names.
    Linear,
}

/// The game states `ParameterMaps` carries a row for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    FrontEnd,
    PreRace,
    Countdown,
    RaceNormal,
    CriticalEnergy,
    PlayerDead,
    PostRace,
    DisplayResults,
    /// 2048's Zone race.
    RaceNormalZone,
    /// 2048's named modes (mode id below `0x17`), outside Zone.
    RaceNormalCrossPlay,
}

impl State {
    const ALL: [Self; 10] = [
        Self::FrontEnd,
        Self::PreRace,
        Self::Countdown,
        Self::RaceNormal,
        Self::CriticalEnergy,
        Self::PlayerDead,
        Self::PostRace,
        Self::DisplayResults,
        Self::RaceNormalZone,
        Self::RaceNormalCrossPlay,
    ];

    fn tag(self) -> &'static str {
        match self {
            Self::FrontEnd => "ParameterMapFrontEnd",
            Self::PreRace => "ParameterMapPreRace",
            Self::Countdown => "ParameterMapCountdown",
            Self::RaceNormal => "ParameterMapRaceNormal",
            Self::CriticalEnergy => "ParameterMapRaceCriticalEnergy",
            Self::PlayerDead => "ParameterMapPlayerDead",
            Self::PostRace => "ParameterMapPostRace",
            Self::DisplayResults => "ParameterMapDisplayResults",
            Self::RaceNormalZone => "ParameterMapRaceNormalZone",
            Self::RaceNormalCrossPlay => "ParameterMapRaceNormalCrossPlay",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// One row: the music group and the user groups (HD authors twelve, 2048 sixteen).
pub type Row = [f32; GROUPS + 1];

/// Every state's row, as authored: HD's `Stereo` child, 2048's only row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Maps {
    rows: [Option<Row>; State::ALL.len()],
    rear: Rear,
    law: Law,
    /// Each state's `transition_speed`, the fraction 2048 moves its live groups per update.
    speeds: [f32; State::ALL.len()],
}

/// `<RearOcclusion>`'s `max_frequency` per output layout, as authored.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rear {
    stereo: Option<f32>,
    surround: Option<f32>,
}

impl Rear {
    /// The value of the layout child `name` (`Stereo` or `Surround`).
    #[must_use]
    pub fn get(&self, name: &str) -> Option<f32> {
        match name {
            "Stereo" => self.stereo,
            "Surround" => self.surround,
            _ => None,
        }
    }
}

impl Maps {
    /// Reads the stereo `GroupVolumes` of every state out of the file's text.
    /// Scans for tags rather than parsing XML (one authored document, attributes
    /// of one element). A state with no readable row stays `None` and the caller
    /// keeps its last.
    #[must_use]
    pub fn parse(xml: &str) -> Self {
        let mut maps = Self::default();
        for state in State::ALL {
            maps.rows[state.index()] = stereo_row(xml, state.tag());
            maps.speeds[state.index()] = transition_speed(xml, state.tag()).unwrap_or(1.0);
        }
        maps.rear = Rear {
            stereo: oag_tables::audio_config::rear_occlusion_max_frequency(xml, "Stereo"),
            surround: oag_tables::audio_config::rear_occlusion_max_frequency(xml, "Surround"),
        };
        maps
    }

    /// Reads and parses `Data\sound\GlobalAudioConfig.xml` out of `archives`;
    /// `None` when the title has no such entry (Pulse, Pure) or it holds no row,
    /// which keeps a title with no authored mix on its three buses.
    #[must_use]
    pub fn load(archives: &mut oag_assets::source::Archives) -> Option<Self> {
        Self::read(archives, r"Data\sound\GlobalAudioConfig.xml", Law::Hd)
    }

    /// Reads a [`Law::Linear`] title's file at `config`.
    #[must_use]
    pub fn load_linear(archives: &mut oag_assets::source::Archives, config: &str) -> Option<Self> {
        Self::read(archives, config, Law::Linear)
    }

    fn read(archives: &mut oag_assets::source::Archives, path: &str, law: Law) -> Option<Self> {
        let blob = archives.read_name(path).ok()?;
        let mut maps = Self::parse(&String::from_utf8_lossy(&blob));
        maps.law = law;
        maps.rows.iter().any(Option::is_some).then_some(maps)
    }

    /// Whose law these rows play under.
    #[must_use]
    pub fn law(&self) -> Law {
        self.law
    }

    /// The file's `RearOcclusion` values.
    #[must_use]
    pub fn rear(&self) -> Rear {
        self.rear
    }

    /// The row a state plays, when the file authored one.
    #[must_use]
    pub fn row(&self, state: State) -> Option<&Row> {
        self.rows[state.index()].as_ref()
    }
}

/// The attribute `name` of the element opened at `at`, as a number. The file
/// writes some values with a trailing `f` (`"1.0f"`).
fn attribute(element: &str, name: &str) -> Option<f32> {
    let key = format!(" {name}=\"");
    let from = element.find(&key)? + key.len();
    let value = &element[from..from + element[from..].find('"')?];
    value.trim_end_matches('f').trim().parse().ok()
}

/// The state's element, from its own opening tag: 2048's file lists
/// `RaceNormalCrossPlay` before `RaceNormal`, which a prefix search would take for it.
fn state_element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let needle = format!("<{tag}");
    let open = xml.match_indices(&needle).find_map(|(at, _)| {
        xml[at + needle.len()..]
            .starts_with(|c: char| c == '>' || c.is_ascii_whitespace())
            .then_some(at)
    })?;
    Some(&xml[open..open + xml[open..].find(&format!("</{tag}>"))?])
}

fn transition_speed(xml: &str, tag: &str) -> Option<f32> {
    let element = state_element(xml, tag)?;
    attribute(&element[..element.find('>')?], "transition_speed")
}

/// The first `GroupVolumes` after the state's `Stereo` tag, or the state's own where it
/// has no layout child.
fn stereo_row(xml: &str, tag: &str) -> Option<Row> {
    let body = state_element(xml, tag)?;
    let stereo = &body[body.find("<Stereo>").unwrap_or(0)..];
    let from = stereo.find("<GroupVolumes")?;
    let element = &stereo[from..from + stereo[from..].find('>')?];
    let mut row = [0.0; GROUPS + 1];
    row[0] = attribute(element, "music")?;
    for (n, slot) in row.iter_mut().enumerate().skip(1) {
        // HD stops at `user12`; a group it never names plays at unity.
        *slot = match attribute(element, &format!("user{n}")) {
            Some(value) => value,
            None if n > 12 => 1.0,
            None => return None,
        };
    }
    Some(row)
}

/// What a group does to a voice's gain once the slider is in: the SFX chain,
/// `(slider * group)^2`, over this port's own unity.
///
/// Measured per voice on RPCS3 (`K` of the player's engine layers at three
/// groups); the division by [`PSP_UNITY`] is the port's own scale.
#[must_use]
pub fn sfx_gain(slider: f32, group: f32) -> f32 {
    let k = slider * group;
    k * k / PSP_UNITY
}

/// The music chain, `slider * group`, linear in both.
#[must_use]
pub fn music_gain(slider: f32, group: f32) -> f32 {
    slider * group
}

/// What [`Audio`] keeps of HD's authored mix.
#[derive(Debug)]
pub struct Hd {
    /// The live groups, once a title with a mix has been read.
    pub(super) live: Option<Live>,
    /// The state the mix chases: set by the race each tick, `PreRace` from the
    /// moment a race loads (the fly-over has no race tick), and back to
    /// `FrontEnd` when the race's audio stops.
    pub(super) state: State,
    /// The music, effects and speech settings as gains, kept for the tick.
    pub(super) sliders: std::cell::Cell<[f32; 3]>,
    /// `<RearOcclusion>` as the file authored it.
    pub(super) rear: Rear,
    /// The layout child the title reads, or `None` where it has no rear low-pass.
    pub(super) rear_layout: Option<&'static str>,
    pub(super) circuit_low_pass_off: bool,
    /// The critical-energy alarm, held from tick to tick.
    pub(super) alarm: Alarm,
}

/// Whether the alarm is running, and whether it took the mix to the critical row when it
/// started ([`oag_title::group_volume::CriticalEnergy`]).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Alarm {
    running: bool,
    pub(crate) critical: bool,
}

impl Alarm {
    pub(crate) fn update(&mut self, energy: f32, band: oag_title::group_volume::CriticalEnergy) {
        if energy >= band.below {
            *self = Self::default();
        } else if !self.running {
            self.running = true;
            self.critical = energy >= band.from;
        }
    }
}

impl Default for Hd {
    fn default() -> Self {
        Self {
            live: None,
            state: State::FrontEnd,
            sliders: std::cell::Cell::new([1.0; 3]),
            rear: Rear::default(),
            rear_layout: None,
            circuit_low_pass_off: false,
            alarm: Alarm::default(),
        }
    }
}

/// The live group array chasing the active state's row.
#[derive(Debug, Clone)]
pub struct Live {
    maps: Maps,
    state: State,
    values: Row,
    settled: bool,
}

impl Live {
    /// A mix that starts in the front end.
    #[must_use]
    pub fn new(maps: Maps) -> Self {
        Self {
            maps,
            state: State::FrontEnd,
            values: [0.0; GROUPS + 1],
            settled: false,
        }
    }

    /// Changes the active state. A state with no authored row keeps the last. 2048 drops
    /// every live group to zero on entering `PreRace` (`FUN_8126507c`, state 1).
    pub fn set_state(&mut self, state: State) {
        if self.maps.row(state).is_none() {
            return;
        }
        if self.maps.law == Law::Linear && state == State::PreRace && self.state != state {
            self.values = [0.0; GROUPS + 1];
            self.settled = true;
        }
        self.state = state;
    }

    /// Moves the live array one 60 Hz tick toward the active row. The first
    /// tick snaps, as a mixer opened mid-state has nothing to glide from.
    pub fn tick(&mut self) {
        let Some(target) = self.maps.row(self.state) else {
            return;
        };
        if !self.settled {
            self.values = *target;
            self.settled = true;
            return;
        }
        let k = match self.maps.law {
            Law::Hd => 1.0 - (1.0 - SMOOTHING).powf(FRAMES_PER_TICK),
            Law::Linear => {
                let speed = self.maps.speeds[self.state.index()].clamp(1e-5, 1.0);
                1.0 - (1.0 - speed).powf(VITA_UPDATES_PER_TICK)
            }
        };
        for (value, goal) in self.values.iter_mut().zip(target) {
            *value += (goal - *value) * k;
        }
    }

    /// The law the rows play under.
    #[must_use]
    pub fn law(&self) -> Law {
        self.maps.law()
    }

    /// The live value of a group: `0` is music, `1..=12` the user groups.
    #[must_use]
    pub fn group(&self, n: usize) -> f32 {
        self.values.get(n).copied().unwrap_or(0.0)
    }

    /// Puts every bus on the live array: music linear, each group squared.
    ///
    /// `music_slider` and `sfx_slider` are the HD sliders in `0..=1`; the caller
    /// scales the port's percentages by [`SLIDER_DEFAULT`], so the port's default
    /// of `100 %` is the original's.
    ///
    /// The effects bus (every cue with no group) and speech bus (the announcer)
    /// play at group `1.0`: chosen, not measured. The ordinary voices in the
    /// first boot's scan had `K = 0.6377 = (0.8 * 1.0)^2`, but which cue sits in
    /// which group is not traced.
    pub fn apply(&self, mixer: &mut Mixer, music_slider: f32, sfx_slider: f32, speech: f32) {
        mixer.set_volume_group_routing(false);
        mixer.set_bus_gain(Bus::Music, music_gain(music_slider, self.group(0)));
        mixer.set_bus_gain(Bus::Sfx, sfx_gain(sfx_slider, 1.0));
        mixer.set_bus_gain(Bus::Speech, speech * sfx_gain(sfx_slider, 1.0));
        for n in 1..=GROUPS {
            mixer.set_bus_gain(Bus::Group(n as u8), sfx_gain(sfx_slider, self.group(n)));
        }
    }

    /// 2048's chain: each bus is its slider times the live group, `userN` under the speech
    /// slider for the two voice groups (`user1`, `user13`; chosen, not measured, the
    /// original has one effects slider). `effects` and `speech` already carry the race's
    /// fade.
    pub fn apply_linear(&self, mixer: &mut Mixer, music: f32, effects: f32, speech: f32) {
        mixer.set_volume_group_routing(true);
        mixer.set_bus_gain(Bus::Music, music_gain(music, self.group(0)));
        mixer.set_bus_gain(Bus::Sfx, effects);
        mixer.set_bus_gain(Bus::Speech, speech);
        for n in 1..=GROUPS {
            let slider = if matches!(n, 1 | 13) { speech } else { effects };
            mixer.set_bus_gain(Bus::Group(n as u8), slider * self.group(n));
        }
    }
}

#[cfg(test)]
mod tests;

impl Audio {
    /// A race has loaded: its fly-over runs on the `PreRace` row until the
    /// race's own tick takes over. A no-op where no mix was read.
    pub fn enter_race_mix(&mut self) {
        self.hd.state = State::PreRace;
    }

    /// The state the mix is chasing.
    #[must_use]
    pub fn mix_state(&self) -> State {
        self.hd.state
    }

    /// Installs HD's mix, read off the frame thread by [`read_maps`]. The
    /// first one read wins, as the per-source read always did.
    pub fn set_hd_mix(&mut self, maps: Maps) {
        if self.hd.live.is_none() {
            self.hd.rear = maps.rear();
            self.hd.live = Some(Live::new(maps));
            self.apply_rear_occlusion();
        }
    }

    /// The title's original low-passes a voice behind the listener
    /// (`oag_title::Title::rear_occlusion`): `layout` names the child of the
    /// file's `<RearOcclusion>` it reads. `None` is a title with no such filter.
    /// A title that names a layout the file does not carry plays nothing.
    pub fn set_rear_occlusion_layout(&mut self, layout: Option<&'static str>) {
        self.hd.rear_layout = layout;
        self.apply_rear_occlusion();
    }

    /// The circuit's own `AudioConfig.xml` switches its distance low-pass off
    /// (`low_pass="0"`, Moa Therma): the rear low-pass is not played there
    /// until that block is traced (`docs/ghidra/functions/ps4-omega-eu/audio-3d.md`).
    pub fn set_circuit_low_pass_off(&mut self, off: bool) {
        self.hd.circuit_low_pass_off = off;
        self.apply_rear_occlusion();
    }

    /// The rear low-pass's `max_frequency` now on the mixer, or `None` where it is off.
    #[must_use]
    pub fn rear_low_pass(&self) -> Option<f32> {
        self.output.with_mixer(|mixer| mixer.rear_occlusion())
    }

    /// The mixer's rear low-pass: the title's layout, read from the file, unless
    /// the circuit turns it off.
    fn apply_rear_occlusion(&mut self) {
        let max = match self.hd.rear_layout {
            Some(layout) if !self.hd.circuit_low_pass_off => self.hd.rear.get(layout),
            _ => None,
        };
        self.output
            .with_mixer(|mixer| mixer.set_rear_occlusion(max));
    }

    /// Moves the live groups one tick toward `state`'s row and puts the buses
    /// on them. A no-op where no mix was read.
    pub(crate) fn hd_mix_tick(&mut self, state: State) {
        let [music, sfx, speech] = self.hd.sliders.get();
        let Some(live) = self.hd.live.as_mut() else {
            return;
        };
        live.set_state(state);
        live.tick();
        let live = live.clone();
        let (effects, voice) = (
            self.sfx_fade.bus_gain(sfx),
            self.sfx_fade.speech_bus_gain(sfx, speech),
        );
        self.output.with_mixer(|mixer| match live.maps.law {
            Law::Hd => live.apply(mixer, music * SLIDER_DEFAULT, sfx * SLIDER_DEFAULT, speech),
            Law::Linear => live.apply_linear(mixer, music, effects, voice),
        });
    }
}

/// Reads the title's mix tables off `source`, or `None` where it has none. Opens the
/// source, so it runs on the menu-music worker, never on the frame thread.
pub(crate) fn read_maps(library: &dyn Library, source: &str) -> Option<Maps> {
    let _work = crate::probe::work("the authored mix tables");
    let mut opened = library.open(source)?;
    match opened.title.race.sounds.group_mix {
        Some(mix) => Maps::load_linear(&mut opened.archives, mix.config),
        None => Maps::load(&mut opened.archives),
    }
}
