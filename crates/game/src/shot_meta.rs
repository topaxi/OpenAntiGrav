//! What a screenshot of a race carries so the shot can be made again (`docs/formats/shot-png.md`).
//!
//! Two chunks, written by [`encode`] and read by [`read`]:
//!
//! - an `iTXt` chunk, keyword [`KEYWORD`] (`oag`): [`Meta`] as TOML, for a person (a bug report
//!   reads it with `oag-game --png-info`) and for the flags that draw the frame again;
//! - the private ancillary chunk [`oag_replay::shot::CHUNK`] (`oaGs`): the run's human input
//!   stream, the launch request, the seed and the state hash at the shot's tick
//!   ([`oag_replay::ShotRecord`]), which `oag-game --from-png` re-simulates.
//!
//! **No player name or tag and no filesystem path is written**: the disc is named by its serial,
//! a track by its archive entry, and a mod by its id.

use oag_raceplay::photo::effects::{Blur, Effects, Row};
use oag_raceplay::photo::shot::Plan;
use oag_replay::ShotRecord;
use serde::{Deserialize, Serialize};

/// The `iTXt` keyword.
pub const KEYWORD: &str = "oag";

/// The first line of the text, and the version of its layout.
pub const FORMAT: u32 = 1;

/// A screenshot's description. Every section but `shot`, `build` and `reproduce` is optional: a
/// source that does not know a fact leaves it out rather than guessing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    /// The layout version of this text.
    pub format: u32,
    /// The frame.
    pub shot: Shot,
    /// The title, its disc and its platform.
    pub title: Title,
    /// The race.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub race: Option<Race>,
    /// The camera the frame was drawn from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera: Option<Camera>,
    /// The picture controls a photo mode frame was made with, opening values included: a photo
    /// without the section predates the keys.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
    /// The player's craft in the frame.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub craft: Option<Craft>,
    /// The render settings in force: the title's render profile, as the settings file spells it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render: Option<toml::Table>,
    /// The adapter that drew it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu: Option<Gpu>,
    /// The mods in force.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<Mod>,
    /// The build.
    pub build: Build,
    /// How to make the frame again.
    pub reproduce: Reproduce,
}

/// The frame itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shot {
    /// The world tick the frame was drawn at.
    pub tick: u64,
    /// The race's state hash at that tick, as `0x` and sixteen hex digits.
    pub state_hash: String,
    /// The picture's size.
    pub width: u32,
    /// See [`Self::width`].
    pub height: u32,
    /// Whether the HUD is in the picture, as photo mode's HUD row had it (or `--no-hud`). A
    /// shot that does not say was drawn with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hud: Option<bool>,
    /// How the frame was taken (`photo mode`, `screenshot`, `drive script`).
    pub source: String,
    /// Whether the `oaGs` chunk carries the input stream; when not, the text says why.
    pub stream: bool,
    /// Why there is no stream, when there is none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub no_stream_because: String,
}

/// The title, its disc and its platform.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Title {
    /// The title as the engine names it.
    pub name: String,
    /// The disc's serial, which names the pressing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serial: Option<String>,
    /// The console the title shipped on.
    pub platform: String,
}

/// The race the frame is of.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Race {
    /// The circuit's archive entry.
    pub track: String,
    /// The race mode.
    pub mode: String,
    /// The speed class.
    pub class: String,
    /// The team whose craft was flown.
    pub team: String,
    /// The world generator's seed, as its bit pattern in hex.
    pub seed: String,
}

/// A camera: where it is, which way it looks, how wide.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camera {
    /// Which camera: the photo lens, `pose` for one imposed on a screenshot, or
    /// [`RACE_LENS`] for the one the race draws from.
    pub lens: String,
    /// The eye, world space.
    pub eye: [f32; 3],
    /// The look direction.
    pub forward: [f32; 3],
    /// Up.
    pub up: [f32; 3],
    /// The vertical field of view in degrees, when the camera states one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fov_deg: Option<f32>,
    /// A linear map of camera space applied after the view above, column by column, for a view
    /// that is not a rotation (`oag_raceplay::CameraOverride::shape`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<[f32; 9]>,
    /// How the camera follows its craft, written by a track blur shot: the camera that draws
    /// each of its frames.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mount: Option<Mount>,
}

/// The lens of a camera the race itself places (chase, cockpit, a circuit camera): a rebuild
/// of the race places it again, so a redraw does not impose it.
pub const RACE_LENS: &str = "race";

impl Camera {
    /// The camera of a screenshot taken outside photo mode: `race`'s own, or `pose` when
    /// `imposed` put it where it is.
    #[must_use]
    pub fn of_race(race: &oag_raceplay::Race, imposed: bool) -> Self {
        let lens = if imposed { "pose" } else { RACE_LENS };
        camera_of(lens, &race.on_screen_camera())
    }

    /// The camera to draw the shot again from, or `None` where the race places it itself.
    #[must_use]
    pub fn imposed(&self) -> Option<&Self> {
        (self.lens != RACE_LENS).then_some(self)
    }
}

/// A camera bound to the craft it frames (`oag_raceplay::photo::mount::Mount`), in the text of a
/// track blur shot: the shot's frames are drawn with the camera riding the craft.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mount {
    /// The rule: `craft` (rigid in the craft's frame), `offset` (the craft's position plus an
    /// offset in world axes, at a world orientation) or `node` (on the circuit's camera node
    /// nearest the craft, aimed at it).
    pub follow: String,
    /// The grid slot of the craft framed.
    pub subject: usize,
    /// The eye: in the craft's frame, relative to the craft, or the node's own position.
    pub eye: [f32; 3],
    /// The orientation as a quaternion `[x, y, z, w]`: in the craft's frame, in the world, or
    /// the roll about the view axis, by the rule.
    pub rotation: [f32; 4],
    /// The vertical field of view in degrees.
    pub fov_deg: f32,
}

impl Mount {
    /// The text of `mount`.
    #[must_use]
    pub fn of(mount: &oag_raceplay::photo::mount::Mount) -> Self {
        Self {
            follow: mount.follow.name().to_string(),
            subject: mount.subject,
            eye: mount.eye.to_array(),
            rotation: mount.rotation.to_array(),
            fov_deg: mount.fov_deg,
        }
    }

    /// The mount this text describes.
    ///
    /// # Errors
    ///
    /// A rule this build does not know, a rotation that is not finite or has no length, an eye
    /// that is not finite or a field outside `(0, 180)` degrees: a hand-edited or partial section
    /// would put a NaN view on the frames.
    pub fn mount(&self) -> Result<oag_raceplay::photo::mount::Mount, String> {
        use oag_core::math::{Quat, Vec3};
        let follow = oag_raceplay::photo::mount::Follow::from_name(&self.follow)
            .ok_or_else(|| format!("`{}` is not a camera rule this build knows", self.follow))?;
        let rotation = Quat::from_array(self.rotation);
        if !rotation.is_finite() || rotation.length() < 1.0e-3 {
            return Err(format!(
                "its rotation {:?} is not a rotation",
                self.rotation
            ));
        }
        if !self.eye.iter().all(|v| v.is_finite()) {
            return Err(format!("its eye {:?} is not finite", self.eye));
        }
        if !(self.fov_deg > 0.0 && self.fov_deg < 180.0) {
            return Err(format!(
                "its field of view {} is not in (0, 180)",
                self.fov_deg
            ));
        }
        Ok(oag_raceplay::photo::mount::Mount {
            follow,
            subject: self.subject,
            eye: Vec3::from_array(self.eye),
            rotation: rotation.normalize(),
            fov_deg: self.fov_deg,
        })
    }
}

/// Photo mode's picture controls as the panel shows them (`oag_raceplay::photo::effects`), so
/// the frame can be made again: a shot of a graded or blurred picture is not the race as drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    /// Exposure, `0..=100`.
    pub exposure: i32,
    /// Saturation, `0..=100`.
    pub saturation: i32,
    /// Speed blur, `0..=100`.
    pub speed_blur: i32,
    /// Whether depth of field was on.
    pub depth_of_field: bool,
    /// The aperture, with depth of field on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aperture: Option<i32>,
    /// The focus, with depth of field on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<i32>,
    /// What the shot smeared: `track` or `ship`; absent when it was not a motion blur shot.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub motion_blur: String,
    /// The shutter row, `0..=100`, with a motion blur.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shutter: Option<i32>,
    /// How many frames the saved picture is the average of, for a shot of several; absent for
    /// the one frame on screen.
    #[serde(skip_serializing_if = "is_zero")]
    pub frames: u32,
}

fn is_zero(frames: &u32) -> bool {
    *frames == 0
}

/// The player's craft.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Craft {
    /// The position, world space.
    pub position: [f32; 3],
    /// The orientation as a quaternion `[x, y, z, w]`.
    pub rotation: [f32; 4],
}

/// The adapter that drew the frame.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gpu {
    /// The adapter's name.
    pub adapter: String,
    /// The graphics API.
    pub backend: String,
    /// The driver, when the adapter names one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub driver: String,
    /// The driver's own description.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub driver_info: String,
}

/// A mod in force.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mod {
    /// Its id.
    pub id: String,
    /// Its release.
    pub version: String,
    /// SHA-256 of its simulation module, when it runs one in the race: the identity a rebuild
    /// is held to.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sha256: String,
}

/// The build that drew the frame.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Build {
    /// The short commit hash, or `unknown` for a build made outside a checkout.
    pub commit: String,
    /// The crate version and suffix.
    pub version: String,
    /// The submodule commits that build's commit pins, empty for a build with a hash passed in.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub submodules: String,
}

/// How to make the frame again.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reproduce {
    /// Re-simulates the stream and draws the frame: exact, where `shot.stream` is true.
    pub exact: String,
    /// The flags that draw this race and camera without the stream. A frame of a human-flown
    /// race is only as exact as the pose: the craft is put where it was, not driven there.
    pub flags: Vec<String>,
}

impl Build {
    /// This build.
    #[must_use]
    pub fn this() -> Self {
        Self {
            commit: oag_net::GIT_HASH.to_string(),
            version: oag_net::BUILD_VERSION.to_string(),
            submodules: oag_net::SUBMODULE_PINS.to_string(),
        }
    }
}

impl Meta {
    /// The text, a `# oag screenshot` line first.
    #[must_use]
    pub fn to_text(&self) -> String {
        let body = toml::to_string_pretty(self).expect("a Meta always serialises");
        format!("# oag screenshot metadata; read with `oag-game --png-info`\n{body}")
    }

    /// Reads a text [`Self::to_text`] wrote.
    ///
    /// # Errors
    ///
    /// Text that is not a [`Meta`].
    pub fn from_text(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }
}

/// A control the text leaves out is at the value the panel opens on, not at zero.
impl Default for Picture {
    fn default() -> Self {
        Self {
            exposure: Effects::EXPOSURE_OPENS,
            saturation: Effects::SATURATION_OPENS,
            speed_blur: 0,
            depth_of_field: false,
            aperture: None,
            focus: None,
            motion_blur: String::new(),
            shutter: None,
            frames: 0,
        }
    }
}

impl Picture {
    /// The controls of `effects` as a shot of `plan` kept them (`None`: the one frame on
    /// screen).
    #[must_use]
    pub fn of(effects: &Effects, plan: Option<&Plan>) -> Self {
        let blur = plan.and_then(Plan::blur);
        let dof = effects.depth_of_field().is_some();
        Self {
            exposure: effects.value(Row::Exposure),
            saturation: effects.value(Row::Saturation),
            speed_blur: effects.value(Row::SpeedBlur),
            depth_of_field: dof,
            aperture: dof.then(|| effects.value(Row::Aperture)),
            focus: dof.then(|| effects.value(Row::Focus)),
            motion_blur: blur
                .map(|(kind, _)| match kind {
                    Blur::Track => "track",
                    Blur::Ship => "ship",
                })
                .unwrap_or_default()
                .to_string(),
            shutter: blur.map(|_| effects.shutter()),
            frames: plan.map_or(0, Plan::frames),
        }
    }

    /// The controls a frame is drawn with: the single frame the panel previews. A motion blur
    /// needs the race's past and is not part of it.
    #[must_use]
    pub fn effects(&self) -> Effects {
        let mut effects = Effects::new();
        self.apply(&mut effects);
        effects
    }

    /// Sets these controls on `effects`, leaving the rows a picture does not hold (the rewind,
    /// the motion blur) as they are.
    pub fn apply(&self, effects: &mut Effects) {
        effects.set(Row::Exposure, self.exposure);
        effects.set(Row::Saturation, self.saturation);
        effects.set(Row::SpeedBlur, self.speed_blur);
        if self.depth_of_field {
            effects.set(Row::DepthOfField, 1);
            effects.set(
                Row::Aperture,
                self.aperture.unwrap_or(Effects::APERTURE_OPENS),
            );
            effects.set(Row::Focus, self.focus.unwrap_or(Effects::FOCUS_OPENS));
        }
    }

    /// The controls the shot's frames are drawn with: [`Self::effects`] and the motion blur the
    /// shot kept, for [`Plan::of`]. `None` for a shot that was not a motion blur.
    #[must_use]
    pub fn blurred_effects(&self) -> Option<Effects> {
        let kind = match self.motion_blur.as_str() {
            "track" => 1,
            "ship" => 2,
            _ => return None,
        };
        let mut effects = self.effects().offering(true, true);
        effects.set(Row::MotionBlur, kind);
        effects.set(Row::Shutter, self.shutter.unwrap_or(Effects::SHUTTER_OPENS));
        Some(effects)
    }

    /// The `--picture` value that draws these controls: `key=value` pairs, the aperture and
    /// focus only with depth of field on.
    #[must_use]
    pub fn to_flag(&self) -> String {
        let mut parts = vec![
            format!("exposure={}", self.exposure),
            format!("saturation={}", self.saturation),
            format!("speed_blur={}", self.speed_blur),
        ];
        if self.depth_of_field {
            parts.push(format!(
                "aperture={}",
                self.aperture.unwrap_or(Effects::APERTURE_OPENS)
            ));
            parts.push(format!(
                "focus={}",
                self.focus.unwrap_or(Effects::FOCUS_OPENS)
            ));
        }
        parts.join(",")
    }

    /// Reads a `--picture` value.
    ///
    /// # Errors
    ///
    /// A pair that is not `key=value`, an unknown key or a value that is not a whole number.
    pub fn from_flag(text: &str) -> Result<Self, String> {
        let mut picture = Self::default();
        for pair in text.split(',').filter(|pair| !pair.is_empty()) {
            let (key, value) = pair
                .split_once('=')
                .ok_or_else(|| format!("`{pair}` is not key=value"))?;
            let number: i32 = value
                .parse()
                .map_err(|_| format!("`{value}` for {key} is not a whole number"))?;
            match key {
                "exposure" => picture.exposure = number,
                "saturation" => picture.saturation = number,
                "speed_blur" => picture.speed_blur = number,
                "aperture" => picture.aperture = Some(number),
                "focus" => picture.focus = Some(number),
                other => return Err(format!("no picture control named `{other}`")),
            }
        }
        picture.depth_of_field = picture.aperture.is_some() || picture.focus.is_some();
        Ok(picture)
    }
}

/// A hash as the text spells it.
#[must_use]
pub fn hex(hash: u64) -> String {
    format!("{hash:#018x}")
}

/// Numbers as a flag takes them: comma-separated.
#[must_use]
pub fn list(numbers: &[f32]) -> String {
    numbers
        .iter()
        .map(f32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// The `oag-game` flags that draw `race` from `camera` with the craft where it was: the shape
/// of a compare-page pair's `ours.flags`. `--pose` puts the craft at its position on the track's
/// own heading, so a craft that was not flying along the circuit is only approximated; the
/// stream is what is exact.
#[must_use]
pub fn flags(
    race: &Race,
    camera: Option<&Camera>,
    craft: Option<&Craft>,
    picture: Option<&Picture>,
    hud: Option<bool>,
    size: (u32, u32),
) -> Vec<String> {
    let mut flags: Vec<String> = ["--race", "--no-audio", "--track", &race.track]
        .iter()
        .chain(
            [
                "--mode",
                &race.mode,
                "--class",
                &race.class,
                "--team",
                &race.team,
            ]
            .iter(),
        )
        .map(|flag| (*flag).to_string())
        .collect();
    if race.track.is_empty() {
        flags.drain(2..4);
    }
    let triple = |v: [f32; 3]| format!("{},{},{}", v[0], v[1], v[2]);
    if let Some(craft) = craft {
        flags.extend(["--pose".to_string(), triple(craft.position)]);
    }
    if let Some(camera) = camera {
        flags.extend([
            "--camera-pose".to_string(),
            [camera.eye, camera.forward, camera.up]
                .map(triple)
                .join(","),
        ]);
        if let Some(fov) = camera.fov_deg {
            flags.extend(["--camera-fov".to_string(), fov.to_string()]);
        }
        if let Some(shape) = camera.shape {
            flags.extend(["--camera-shape".to_string(), list(&shape)]);
        }
    }
    if let Some(picture) = picture {
        flags.extend(["--picture".to_string(), picture.to_flag()]);
    }
    if hud == Some(false) {
        flags.push("--no-hud".to_string());
    }
    flags.extend(["--size".to_string(), format!("{}x{}", size.0, size.1)]);
    flags
}

/// The command line that made a capture, for the text: the arguments as they were given, less
/// `--screenshot` and every argument or flag value that is a filesystem path (the disc image is
/// a positional one), so the text names none. Archive entries spell their separator `\`.
#[must_use]
pub fn own_flags(args: impl IntoIterator<Item = String>) -> Vec<String> {
    let path_like = |arg: &str| {
        arg.contains('/') || arg.starts_with('~') || arg.as_bytes().get(1..3) == Some(b":\\")
    };
    let args: Vec<String> = args.into_iter().collect();
    let mut flags = Vec::new();
    let mut at = 0;
    while at < args.len() {
        let arg = &args[at];
        let value = args.get(at + 1).filter(|next| !next.starts_with("--"));
        if arg == "--screenshot" {
            at += 1 + usize::from(value.is_some());
        } else if arg.starts_with("--") && value.is_some_and(|value| path_like(value)) {
            at += 2;
        } else if path_like(arg) {
            at += 1;
        } else {
            flags.push(arg.clone());
            at += 1;
        }
    }
    flags
}

/// A camera's description from the pose the renderer draws with.
#[must_use]
pub fn camera_of(lens: &str, pose: &oag_raceplay::CameraOverride) -> Camera {
    let v = |v: oag_core::math::Vec3| [v.x, v.y, v.z];
    Camera {
        lens: lens.to_string(),
        eye: v(pose.eye),
        forward: v(pose.orientation * oag_core::math::Vec3::NEG_Z),
        up: v(pose.orientation * oag_core::math::Vec3::Y),
        fov_deg: pose.fov_deg,
        shape: pose.shape.map(|shape| shape.to_cols_array()),
        mount: None,
    }
}

/// The frame as a PNG with its metadata: `meta` as `iTXt`, and `record` as `oaGs`.
///
/// `pixels` is RGBA8888 as read back; the alpha is made opaque, as every capture's is.
#[must_use]
pub fn encode(
    width: u32,
    height: u32,
    pixels: &[u8],
    meta: &Meta,
    record: Option<&ShotRecord>,
    level: oag_texture::png::Level,
) -> Vec<u8> {
    let mut pixels = pixels.to_vec();
    oag_mesh_render::capture::make_opaque(&mut pixels);
    let mut extra = vec![(
        oag_texture::png::ITXT,
        oag_texture::png::itxt(KEYWORD, &meta.to_text()),
    )];
    if let Some(record) = record {
        extra.push((oag_replay::shot::CHUNK, record.to_bytes()));
    }
    oag_texture::png::encode_rgba_at(width, height, &pixels, &extra, level)
}

/// What a headless capture is given beyond its race: the run to drive it by when it remakes a
/// shot (`--from-png`), and the facts only the caller has.
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// A screenshot's run, driven in place of the held buttons and checked at its tick.
    pub restage: Option<std::sync::Arc<ShotRecord>>,
    /// The render settings in force, as the text carries them.
    pub render: Option<toml::Table>,
    /// The picture controls to draw the frame with and to record (`--picture`).
    pub picture: Option<Picture>,
    /// Draw no HUD, track panel or results board, and record that (`--no-hud`).
    pub no_hud: bool,
    /// A motion blur shot being made again (`--from-png`): the frames it was averaged from.
    pub blurred: Option<Blurred>,
}

/// A motion blur shot as its text recorded it, to be drawn as the frames it was made of.
#[derive(Debug, Clone, PartialEq)]
pub struct Blurred {
    /// The controls, with the blur.
    pub effects: Effects,
    /// How many frames the shot was averaged from, as recorded.
    pub frames: u32,
    /// How the camera followed the craft, kept by a track blur.
    pub mount: Option<oag_raceplay::photo::mount::Mount>,
}

/// A render profile as the text's `[render]` table.
#[must_use]
pub fn render_table(profile: &impl Serialize) -> Option<toml::Table> {
    match toml::Value::try_from(profile).ok()? {
        toml::Value::Table(table) => Some(table),
        _ => None,
    }
}

/// What a PNG carries of ours.
#[derive(Debug, Default)]
pub struct Found {
    /// The `iTXt` text, as written.
    pub text: Option<String>,
    /// The text parsed.
    pub meta: Option<Meta>,
    /// The input stream and hash.
    pub record: Option<ShotRecord>,
}

/// Why a PNG could not be read.
#[derive(Debug)]
pub enum ReadError {
    /// Not a whole PNG.
    Png(oag_texture::png::ChunkError),
    /// The `iTXt` text is not ours.
    Text(toml::de::Error),
    /// The `oaGs` chunk does not read.
    Record(oag_replay::shot::ShotError),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Png(why) => write!(f, "{why}"),
            Self::Text(why) => write!(f, "the oag text chunk does not parse: {why}"),
            Self::Record(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for ReadError {}

/// Reads our chunks out of `png`. A PNG without them reads as [`Found::default`].
///
/// # Errors
///
/// [`ReadError`] for a damaged file or a chunk of ours that does not parse.
pub fn read(png: &[u8]) -> Result<Found, ReadError> {
    let mut found = Found::default();
    for (kind, data) in oag_texture::png::chunks(png).map_err(ReadError::Png)? {
        if kind == oag_texture::png::ITXT
            && let Some(text) = oag_texture::png::itxt_text(data, KEYWORD)
        {
            found.meta = Some(Meta::from_text(text).map_err(ReadError::Text)?);
            found.text = Some(text.to_string());
        } else if kind == oag_replay::shot::CHUNK {
            found.record = Some(ShotRecord::from_bytes(data).map_err(ReadError::Record)?);
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
