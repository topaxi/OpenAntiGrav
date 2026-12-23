//! Parses **every `.gtf` on the Wipeout HD / Fury disc** and checks what came
//! out.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`. The image must be
//! layer-1 decrypted first - `docs/formats/ps3-disc.md`.
//!
//! ```sh
//! just test-data
//! # or only this file:
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-texture --run-ignored all \
//!     -E 'test(/^gtf_ground_truth::/)'
//! ```
//!
//! # Why the sweep is the test
//!
//! [`oag_texture::gtf::Gtf::parse`] refuses a blob whose declared texel length is
//! not what its descriptor implies (a function of format, dimensions, mip count,
//! cubemap flag and pitch). So "all 7,333 parse" is five independent fields
//! agreeing with a sixth, 7,333 times, over a corpus running 3x1 to 2048x2048 with
//! ten format bytes and 131 non-power-of-two textures.
//!
//! The decode is checked differently, since pixels have no length invariant:
//! [`the_dxt_endpoints_are_little_endian_inside_a_big_endian_file`] decodes both
//! readings of a large sample and compares smoothness, as
//! `oag_texture::ps2_texture` does for its swizzle permutation.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use oag_texture::gtf::{self, Format, Gtf};

const ARCHIVES: &[&str] = &[
    "PS3_GAME/USRDIR/DATA00.PSARC",
    "PS3_GAME/USRDIR/DATA01.PSARC",
    "PS3_GAME/USRDIR/DATA02.PSARC",
    "PS3_GAME/USRDIR/DATA03.PSARC",
    "PS3_GAME/USRDIR/DATA04.PSARC",
    "PS3_GAME/USRDIR/DATA05.PSARC",
    "PS3_GAME/USRDIR/DATA06.PSARC",
];

fn image() -> Option<PathBuf> {
    oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso")
}

/// Calls `visit` with every `.gtf` on the disc.
fn for_every_gtf(image: &Path, mut visit: impl FnMut(&str, &[u8])) {
    for archive in ARCHIVES {
        let spec = format!("{}:{archive}", image.display());
        let mut open = oag_assets::psarc::Archive::open(&spec).expect("opening the archive");
        let paths: Vec<String> = open
            .paths()
            .iter()
            .filter(|path| path.ends_with(".gtf"))
            .cloned()
            .collect();
        for path in paths {
            let blob = open
                .read_path(&path)
                .unwrap_or_else(|e| panic!("reading {path}: {e}"));
            visit(&path, &blob);
        }
    }
}

/// The census, by format byte. Counted 2026-08-17.
///
/// The four with the `0x20` bit set on a compressed format are the ones that
/// prove a pitch can be declared for block-compressed texels; see
/// `docs/formats/gtf.md`.
const FORMATS: &[(u8, usize)] = &[
    (0x81, 9),
    (0x85, 37),
    (0x86, 2485),
    (0x87, 527),
    (0x88, 4137),
    (0x9e, 7),
    (0xa5, 126),
    (0xa6, 1),
    (0xa7, 1),
    (0xa8, 3),
];

/// Every whole-disc claim below over **one** walk of the 7,333 `.gtf` files.
/// The read is most of the cost (about 17 s under load), and these were five
/// tests reading the disc five times until 2026-10-12. Each claim is its own
/// type: `visit` sees every file, `check` asserts once the walk is done.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn every_gtf_on_the_disc_holds_every_whole_disc_claim() {
    let Some(image) = image() else {
        return;
    };
    let mut census = Census::default();
    let mut decode = DecodesToItsOwnDimensions::default();
    let mut swizzle = SwizzleIsSmoother::default();
    let mut shadows = SingleChannelShadows::default();
    let mut cubemaps = CubemapFaces::default();
    let mut chains = AuthoredChains::default();
    for_every_gtf(&image, |path, blob| {
        census.visit(path, blob);
        decode.visit(path, blob);
        swizzle.visit(path, blob);
        shadows.visit(path, blob);
        cubemaps.visit(path, blob);
        chains.visit(path, blob);
    });
    census.check();
    decode.check();
    swizzle.check();
    shadows.check();
    cubemaps.check();
    chains.check();
}

/// The chains a GPU cannot take as the file's own tight blocks: non-block
/// formats, blocks off the 4x4 grid and a declared pitch. Every level of each
/// decodes, and level 1 is level 0 filtered down, further from it read a
/// quarter of its width to the right (`docs/formats/gtf.md`, "The mip chain is
/// the disc's").
#[derive(Default)]
struct AuthoredChains {
    by_class: BTreeMap<&'static str, usize>,
    cubemaps: usize,
    aligned: BTreeMap<&'static str, f64>,
    shifted: BTreeMap<&'static str, f64>,
}

impl AuthoredChains {
    fn visit(&mut self, path: &str, blob: &[u8]) {
        let parsed = Gtf::parse(blob).expect("parses");
        let texture = parsed.only().expect("one");
        if texture.mip_levels < 2 {
            return;
        }
        let (width, height) = texture.level_size(0);
        if texture.cubemap {
            self.cubemaps += 1;
            self.faces(path, blob, texture);
            return;
        }
        let class = if !texture.format.is_block_compressed() {
            "non-block"
        } else if width % 4 != 0 || height % 4 != 0 {
            "off the grid"
        } else if texture.pitch != 0 {
            "pitched"
        } else {
            return;
        };
        *self.by_class.entry(class).or_default() += 1;
        let levels: Vec<_> = (0..texture.mip_levels)
            .map(|level| {
                let texels = texture
                    .level_to_rgba(blob, level)
                    .unwrap_or_else(|e| panic!("{path} level {level}: {e}"));
                let (w, h) = texture.level_size(level);
                assert_eq!(texels.len(), (w * h) as usize, "{path} level {level}");
                if texture.format.is_block_compressed() {
                    let blocks = texture.level_blocks(blob, level).expect("in bounds");
                    let grid = w.div_ceil(4) * h.div_ceil(4);
                    assert_eq!(blocks.len(), grid as usize * texture.format.unit_len());
                }
                texels
            })
            .collect();
        if width < 8 {
            return;
        }
        self.compare(
            class,
            &levels[0],
            &levels[1],
            (width, height),
            texture.level_size(1),
        );
    }

    /// Every face of a cubemap, level by level, under the class `"cube"`.
    fn faces(&mut self, path: &str, blob: &[u8], texture: &gtf::Texture) {
        for face in 0..texture.faces() {
            let levels: Vec<_> = (0..texture.mip_levels)
                .map(|level| {
                    texture
                        .face_level_to_rgba(blob, face, level)
                        .unwrap_or_else(|e| panic!("{path} face {face} level {level}: {e}"))
                })
                .collect();
            let sizes = (texture.level_size(0), texture.level_size(1));
            self.compare("cube", &levels[0], &levels[1], sizes.0, sizes.1);
        }
    }

    /// Adds level 1's distance from level 0 filtered down, aligned and shifted.
    fn compare(
        &mut self,
        class: &'static str,
        base: &[[u8; 4]],
        next: &[[u8; 4]],
        (width, height): (u32, u32),
        half: (u32, u32),
    ) {
        for (shift, into) in [(0, &mut self.aligned), (width / 4, &mut self.shifted)] {
            let filtered = box_down(base, (width, height), half, shift);
            let total: u64 = next
                .iter()
                .zip(&filtered)
                .flat_map(|(a, b)| a.iter().zip(b))
                .map(|(a, b)| u64::from(a.abs_diff(*b)))
                .sum();
            *into.entry(class).or_default() += total as f64 / (next.len() * 4) as f64;
        }
    }

    fn check(self) {
        assert_eq!(self.cubemaps, 8, "chained cubemaps");
        assert_eq!(
            self.by_class,
            BTreeMap::from([("non-block", 41), ("off the grid", 13), ("pitched", 4)])
        );
        for (class, aligned) in &self.aligned {
            let shifted = self.shifted[class];
            println!("{class}: level 1 sum of MADs {aligned:.1}, shifted {shifted:.1}");
            assert!(
                aligned * 2.0 < shifted,
                "{class}: {aligned:.1} vs {shifted:.1}"
            );
        }
    }
}

/// A 2x2 box filter of `rgba`, read `shift` texels to the right.
fn box_down(
    rgba: &[[u8; 4]],
    (w, h): (u32, u32),
    (nw, nh): (u32, u32),
    shift: u32,
) -> Vec<[u8; 4]> {
    let at = |x: u32, y: u32| rgba[(y.min(h - 1) * w + (x + shift).min(w - 1)) as usize];
    (0..nw * nh)
        .map(|i| {
            let (x, y) = (i % nw * 2, i / nw * 2);
            let taps = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            std::array::from_fn(|c| {
                ((taps.iter().map(|t| u32::from(t[c])).sum::<u32>() + 2) / 4) as u8
            })
        })
        .collect()
}

/// Every `.gtf` on the disc parses, and the census is what it was.
#[derive(Default)]
struct Census {
    census: BTreeMap<u8, usize>,
    versions: BTreeMap<u32, usize>,
    files: usize,
    cubemaps: usize,
    non_power_of_two: usize,
}

impl Census {
    fn visit(&mut self, path: &str, blob: &[u8]) {
        let parsed = Gtf::parse(blob).unwrap_or_else(|e| panic!("{path}: {e}"));
        self.files += 1;
        *self.versions.entry(parsed.version).or_default() += 1;
        assert_eq!(parsed.textures.len(), 1, "{path}: not one texture");
        let texture = parsed.only().expect("one");
        *self.census.entry(texture.format_byte).or_default() += 1;
        self.cubemaps += usize::from(texture.cubemap);
        self.non_power_of_two += usize::from(
            !u32::from(texture.width).is_power_of_two()
                || !u32::from(texture.height).is_power_of_two(),
        );
        // Fields that are constant across the whole disc. Each is a place a
        // reading could differ on another title and quietly not be noticed.
        assert_eq!(texture.dimension, 2, "{path}");
        assert_eq!(texture.depth, 1, "{path}");
        assert_eq!(texture.location, 0, "{path}");
    }

    fn check(self) {
        assert_eq!(self.files, 7333);
        assert_eq!(self.cubemaps, 23);
        assert_eq!(self.non_power_of_two, 131);
        assert_eq!(
            self.census.into_iter().collect::<Vec<_>>(),
            FORMATS.to_vec(),
            "the format census moved"
        );
        assert_eq!(
            self.versions,
            BTreeMap::from([(0x0105_0000, 6980), (0x0201_0100, 353)])
        );
    }
}

/// Every texture the reader accepts decodes to its own dimensions.
#[derive(Default)]
struct DecodesToItsOwnDimensions {
    decoded: usize,
    unknown_format: usize,
    cubemaps: usize,
}

impl DecodesToItsOwnDimensions {
    fn visit(&mut self, path: &str, blob: &[u8]) {
        let parsed = Gtf::parse(blob).expect("parses");
        let texture = parsed.only().expect("one");
        // The whole corpus is 2.4 GiB; decoding the base level of everything
        // over 256x256 is where the interesting formats are and keeps this a
        // couple of minutes rather than twenty.
        if u32::from(texture.width) * u32::from(texture.height) > 256 * 256 {
            return;
        }
        match texture.to_rgba(blob) {
            Ok(rgba) => {
                let (w, h) = texture.level_size(0);
                assert_eq!(rgba.len(), (w * h) as usize, "{path}");
                self.decoded += 1;
            }
            // Nothing on the disc reaches this: every format byte in `FORMATS`
            // decodes. Kept so an unknown format shows as a count, not a panic.
            Err(gtf::Error::UnknownFormat { .. }) => self.unknown_format += 1,
            Err(gtf::Error::Cubemap) => self.cubemaps += 1,
            Err(e) => panic!("{path}: {e}"),
        }
    }

    fn check(self) {
        let Self {
            decoded,
            unknown_format,
            cubemaps,
        } = self;
        // The only refusals left are cubemaps, which need `face_to_rgba`; see
        // `docs/formats/gtf.md`.
        println!("{decoded} decoded, {unknown_format} unknown format, {cubemaps} cubemaps");
        assert_eq!((decoded, unknown_format, cubemaps), (4513, 0, 8));
    }
}

/// The swizzle order is smoother than a linear misread.
///
/// Only 53 files on the disc are swizzled and not block-compressed (37
/// `A8R8G8B8`, 7 `A8B8G8R8`, 9 `B8`), so the whole disc is a small sweep with no
/// sampling.
///
/// **No named exceptions.** Three files once were, an artefact of measuring
/// roughness along rows only; [`roughness_2d`] retires them.
#[derive(Default)]
struct SwizzleIsSmoother {
    smoother: usize,
    flat: usize,
    rougher: usize,
}

impl SwizzleIsSmoother {
    fn visit(&mut self, path: &str, blob: &[u8]) {
        let parsed = Gtf::parse(blob).expect("parses");
        let texture = parsed.only().expect("one");
        if texture.format.is_block_compressed() || texture.is_linear() || texture.cubemap {
            return;
        }
        let (width, height) = texture.level_size(0);
        let native = texture.to_rgba(blob).expect("decodes");
        // The wrong reading: the same bytes addressed as raster order, `linear`
        // forced regardless of the descriptor (as if the `0x20` bit were misread).
        let range = texture.level_range(0);
        let texels = &blob[range];
        let mut wrong = gtf::decode_level(
            texture.format,
            texels,
            width,
            height,
            texture.pitch as usize,
            true,
        )
        .expect("decodes");
        // **The same remap on both sides.** `to_rgba` applies the descriptor's; a
        // `wrong` that skipped it would measure the remap, not the addressing (the
        // mistake that made `0xa9e4` look like it forced blue - see `gtf::Remap`).
        gtf::Remap::decode(texture.remap).apply(&mut wrong);
        let (a, b) = (
            roughness_2d(&native, width as usize),
            roughness_2d(&wrong, width as usize),
        );
        // A handful are flat single-colour masks (`corner2.gtf`'s RGB plane,
        // alpha carrying the shape) and say nothing either way.
        if a < 0.005 && b < 0.005 {
            self.flat += 1;
        } else if a <= b {
            self.smoother += 1;
        } else {
            self.rougher += 1;
            eprintln!("{path}: morton roughness {a:.2} >= raster misread {b:.2}");
        }
    }

    fn check(self) {
        let Self {
            smoother,
            flat,
            rougher,
        } = self;
        let judged = smoother + rougher;
        println!("{smoother} smoother, {rougher} rougher, {flat} flat, {judged} judged");
        assert!(judged > 20, "only {judged} textures had anything to say");
        assert_eq!(
            (judged, rougher),
            (43, 0),
            "the Morton reading was the smoother one on every judgeable file"
        );
        assert_eq!(flat, 10, "the flat bucket moved");
    }
}

/// Every `B8` file on the disc, and what each one is.
///
/// Nine, one per ship team. Named rather than counted because the *names* settled
/// the format: a one-channel 128x64 `ambient_shadow` is a craft's contact shadow,
/// so a soft blob is right and horizontal banding wrong.
const AMBIENT_SHADOWS: &[&str] = &[
    "/data/ships/ag_systems/textures/ambient_shadow.gtf",
    "/data/ships/assegai/textures/ambient_shadow.gtf",
    "/data/ships/egx/textures/ambient_shadow.gtf",
    "/data/ships/feisar/textures/ambient_shadow.gtf",
    "/data/ships/goteki/textures/ambient_shadow.gtf",
    "/data/ships/piranha/textures/ambient_shadow.gtf",
    "/data/ships/qirex/textures/ambient_shadow.gtf",
    "/data/ships/triakis/textures/ambient_shadow.gtf",
    "/data/ships/zone/textures/ambient_shadow.gtf",
];

/// The one-channel format decodes, and comes out as a shadow rather than as
/// noise.
///
/// Three claims, which a wrong reading does not satisfy together:
///
/// 1. The 9 `B8` files are exactly [`AMBIENT_SHADOWS`]: nothing else on the disc
///    uses the format.
/// 2. The descriptor's `remap` broadcasts the stored byte, so every texel is grey
///    with opaque alpha; `Remap` reads it off `+0x10`.
/// 3. The Morton reading is markedly smoother than the raster misread, by better
///    than 1.6x on all nine. `docs/formats/gtf.md` has the picture this number
///    stands in for.
#[derive(Default)]
struct SingleChannelShadows {
    found: Vec<String>,
}

impl SingleChannelShadows {
    fn visit(&mut self, path: &str, blob: &[u8]) {
        let parsed = Gtf::parse(blob).expect("parses");
        let texture = parsed.only().expect("one");
        if texture.format != Format::B8 {
            return;
        }
        self.found.push(path.to_string());
        assert_eq!((texture.width, texture.height), (128, 64), "{path}");
        assert!(!texture.is_linear(), "{path}");
        assert_eq!(texture.remap, 0xa9ff, "{path}");

        let (width, height) = texture.level_size(0);
        let native = texture.to_rgba(blob).expect("decodes");
        for texel in &native {
            assert_eq!(texel[0], texel[1], "{path}: not grey");
            assert_eq!(texel[1], texel[2], "{path}: not grey");
            assert_eq!(texel[3], 0xff, "{path}: alpha not forced opaque");
        }

        let texels = &blob[texture.level_range(0)];
        let mut wrong =
            gtf::decode_level(texture.format, texels, width, height, 0, true).expect("decodes");
        // The same remap on both sides (see [`SwizzleIsSmoother`]); without it
        // the broadcast alone makes the Morton reading three times rougher.
        gtf::Remap::decode(texture.remap).apply(&mut wrong);
        let (a, b) = (
            roughness_2d(&native, width as usize),
            roughness_2d(&wrong, width as usize),
        );
        println!("{path}: morton {a:.3}, raster misread {b:.3}");
        assert!(
            b > a * 1.6,
            "{path}: morton {a:.3} is not markedly smoother than raster {b:.3}"
        );
    }

    fn check(self) {
        assert_eq!(self.found, AMBIENT_SHADOWS);
    }
}

/// [`roughness`], plus the same thing down columns.
///
/// **The swizzle question needs both axes; the endianness question does not.** A
/// byte-swapped `R5G6B5` endpoint is wrong in every direction. A Morton misread
/// lays each tile out as consecutive texels, i.e. *horizontal stripes*, uniform
/// along a row, so a within-row metric scores the wrong reading as smooth. Three
/// swizzled files were named exceptions for that reason; the vertical axis retires
/// them. See `docs/formats/gtf.md`.
fn roughness_2d(rgba: &[[u8; 4]], width: usize) -> f64 {
    let across = roughness(rgba, width);
    let mut total = 0u64;
    let mut count = 0u64;
    for (index, texel) in rgba.iter().enumerate().take(rgba.len() - width) {
        for (top, below) in texel.iter().zip(&rgba[index + width]).take(3) {
            total += u64::from(top.abs_diff(*below));
            count += 1;
        }
    }
    across + total as f64 / count.max(1) as f64
}

/// Mean absolute difference between horizontally adjacent RGB texels.
///
/// Real art is smooth across a block boundary; a byte-swapped `R5G6B5` endpoint
/// moves five bits of red into the low bits of blue, and is not.
fn roughness(rgba: &[[u8; 4]], width: usize) -> f64 {
    let mut total = 0u64;
    let mut count = 0u64;
    for row in rgba.chunks_exact(width) {
        for pair in row.windows(2) {
            for (left, right) in pair[0].iter().zip(&pair[1]).take(3) {
                total += u64::from(left.abs_diff(*right));
                count += 1;
            }
        }
    }
    total as f64 / count.max(1) as f64
}

/// Swaps each colour block's two `R5G6B5` endpoints, which is the other reading.
fn swap_endpoints(blob: &[u8], texture: &gtf::Texture) -> Vec<u8> {
    let mut out = blob.to_vec();
    let unit = texture.format.unit_len();
    let colour_at = if unit == 16 { 8 } else { 0 };
    let range = texture.level_range(0);
    let mut at = range.start;
    while at + unit <= range.end {
        out.swap(at + colour_at, at + colour_at + 1);
        out.swap(at + colour_at + 2, at + colour_at + 3);
        at += unit;
    }
    out
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_dxt_endpoints_are_little_endian_inside_a_big_endian_file() {
    let Some(image) = image() else {
        return;
    };
    // `DATA00` alone settles it in about a minute; the full-disc figure is on the docs page.
    let spec = format!("{}:PS3_GAME/USRDIR/DATA00.PSARC", image.display());
    let mut open = oag_assets::psarc::Archive::open(&spec).expect("opening the archive");
    let paths: Vec<String> = open
        .paths()
        .iter()
        .filter(|path| path.ends_with(".gtf"))
        .cloned()
        .collect();

    let (mut little, mut swapped_wins, mut flat) = (0usize, 0usize, 0usize);
    for path in paths {
        let blob = open.read_path(&path).expect("entry");
        let parsed = Gtf::parse(&blob).expect("parses");
        let texture = parsed.only().expect("one");
        let (width, height) = texture.level_size(0);
        if !texture.format.is_block_compressed()
            || texture.cubemap
            || width < 16
            || height < 16
            || width * height > 512 * 512
        {
            continue;
        }
        let native = texture.to_rgba(&blob).expect("decodes");
        let other_blob = swap_endpoints(&blob, texture);
        let other = texture.to_rgba(&other_blob).expect("decodes");
        let (a, b) = (
            roughness(&native, width as usize),
            roughness(&other, width as usize),
        );
        // A mask whose RGB is uniformly white (many, the retro HUD skins among them)
        // is flat either way.
        if a < 0.005 && b < 0.005 {
            flat += 1;
        } else if a <= b {
            little += 1;
        } else {
            swapped_wins += 1;
        }
    }

    let judged = little + swapped_wins;
    assert!(judged > 300, "only {judged} textures had anything to say");
    assert!(flat > 0, "expected some all-white masks");
    let share = little as f64 / judged as f64;
    assert!(
        share > 0.9,
        "little-endian endpoints smoother on only {little} of {judged} ({share:.3})"
    );
}

/// The HUD's own twelve textures, which is what this format was read for.
///
/// `oag_hd::hud::TEXTURES`'s spellings cannot be used (`oag-texture` does not
/// depend on `oag-hd`), so these are the resolved entry paths;
/// `crates/raceplay/tests/hd_hud_ground_truth.rs` ties the two together.
const HUD_TEXTURES: &[(&str, &str, u16, u16, Format)] = &[
    (
        "DATA02",
        "/data/hud/textures/hud_components.gtf",
        1024,
        1024,
        Format::Dxt45,
    ),
    (
        "DATA02",
        "/data/hud/textures/hud_components_01.gtf",
        1024,
        512,
        Format::Dxt23,
    ),
    (
        "DATA02",
        "/data/hud/textures/hud_components_02.gtf",
        128,
        128,
        Format::Dxt23,
    ),
    (
        "DATA02",
        "/data/hud/textures/zonedamage.gtf",
        1024,
        256,
        Format::Dxt23,
    ),
    (
        "DATA00",
        "/data/hud/textures/detonator_hud2.gtf",
        1024,
        1024,
        Format::Dxt45,
    ),
    (
        "DATA00",
        "/data/hud/textures/fury_hud.gtf",
        1024,
        1024,
        Format::Dxt45,
    ),
    (
        "DATA02",
        "/data/hud/textures/hdhud.gtf",
        1024,
        1024,
        Format::Dxt45,
    ),
    (
        "DATA02",
        "/data/hud/textures/missile_reticule.gtf",
        256,
        256,
        Format::Dxt23,
    ),
    (
        "DATA00",
        "/data/hud/textures/nitro_hud.gtf",
        1024,
        1024,
        Format::Dxt45,
    ),
    (
        "DATA03",
        "/data/xml/wo3_hud/texture/wo3_hud.gtf",
        512,
        512,
        Format::Dxt23,
    ),
    (
        "DATA00",
        "/data/xml/2097_hud/texture/wo2097_hud.gtf",
        1024,
        1024,
        Format::Dxt45,
    ),
    (
        "DATA02",
        "/data/fe/images/voicecom.gtf",
        64,
        64,
        Format::Dxt45,
    ),
];

#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_huds_own_textures_decode() {
    let Some(image) = image() else {
        return;
    };
    for &(archive, path, width, height, format) in HUD_TEXTURES {
        let spec = format!("{}:PS3_GAME/USRDIR/{archive}.PSARC", image.display());
        let mut open = oag_assets::psarc::Archive::open(&spec).expect("opening the archive");
        let blob = open
            .read_path(path)
            .unwrap_or_else(|e| panic!("reading {path}: {e}"));
        let parsed = Gtf::parse(&blob).unwrap_or_else(|e| panic!("{path}: {e}"));
        let texture = parsed.only().expect("one texture");
        assert_eq!(
            (texture.width, texture.height, texture.format),
            (width, height, format),
            "{path}"
        );
        let rgba = texture
            .to_rgba(&blob)
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(rgba.len(), width as usize * height as usize, "{path}");
        // An atlas of HUD sprites is mostly empty: the alpha channel has to
        // carry real structure rather than being uniformly opaque, which is what
        // a wrong alpha reading would produce.
        let clear = rgba.iter().filter(|t| t[3] == 0).count();
        assert!(
            clear > rgba.len() / 20,
            "{path}: only {clear} of {} texels are transparent",
            rgba.len()
        );
    }
}

/// **All 23 cubemaps decode, six faces each, and the faces are stored
/// face-major.**
///
/// Face-major (all of one face's levels, then the next) is what
/// `Texture::chain_len` assumes, asserted here because level-major gives the same
/// total length and a scrambled sky.
///
/// The picture-free check: **a cube's six faces are six different images, and a
/// sky's four sides are more alike than any is to the zenith or nadir.** On
/// Talon's Junction the zenith is deep blue (mean `(78, 123, 165)`), the nadir
/// blank white and the four sides pale horizon (`204..217` red). Read level-major,
/// the "faces" would be slices of one image and not separate that way.
///
/// **Each face starts on a 128-byte boundary, and the sides of every sky a race
/// draws meet.** The 8 cubemaps with a mip chain pad each of their first five
/// faces by 72 bytes; read unpadded, face `n` slides sideways and Sol 2's sky
/// showed a hard-edged band (`docs/formats/gtf.md`, "Each face starts on a
/// 128-byte boundary"). The picture-free check is the seams: around the horizon
/// ring `+Z, +X, -Z, -X` (faces 4, 0, 5, 1) one face's last column is the next
/// face's first.
///
/// The seams are asserted on what a race draws: every circuit's `sky.gtf` but
/// the four Zone arenas', whose race draws `ZoneSky.gtf` instead (both from
/// `oag_hd`). The arenas' own skies are dead art and are not in this layout
/// (`docs/formats/gtf.md`, "The Zone arenas' skies are another layout"); they
/// and the probes are printed.
#[derive(Default)]
struct CubemapFaces {
    cubemaps: usize,
    decoded: usize,
    refused: usize,
    skies: usize,
    mip_chained: usize,
    /// The worst side seam of every decoded cubemap, by path; asserted on the
    /// skies a race draws ([`drawn_skies`], [`SEAM_BOUND`]), printed for the rest.
    seams: Vec<(String, f64)>,
}

/// The ring of side faces, each one's right edge meeting the next one's left:
/// `mesh::sky_cube`'s face table (the OpenGL basis) walked around `+Y`.
const SIDE_RING: [usize; 5] = [4, 0, 5, 1, 4];

/// The worst side seam a drawn sky may show, as the mean absolute difference
/// per channel across the two edge columns.
///
/// Measured: the twelve circuit skies read 0.70 (Amphiseum) to 6.76
/// (`02_track`), Sol 2 2.62, `ZoneSky.gtf` 3.44; Sol 2 read unaligned is 39.21.
const SEAM_BOUND: f64 = 8.0;

/// The `.gtf` paths a race draws as its sky: each circuit's own, the Zone
/// arenas' replaced by the one Zone sky.
fn drawn_skies() -> Vec<String> {
    let zone_arena = |dir: &str| {
        oag_hd::race::ZONE_TRACKS
            .iter()
            .any(|track| track.contains(&format!("/{dir}/")))
    };
    oag_hd::names::ENVIRONMENTS
        .iter()
        .filter(|dir| !zone_arena(dir))
        .map(|dir| format!("/data/environments/{dir}/sky.gtf"))
        .chain(std::iter::once(oag_hd::race::ZONE_SKY.to_owned()))
        .collect()
}

/// Mean absolute RGB difference between `left`'s last column and `right`'s
/// first, on two `width`-square faces.
fn seam(left: &[[u8; 4]], right: &[[u8; 4]], width: usize) -> f64 {
    let rows = left.len() / width;
    let total: u64 = (0..rows)
        .map(|row| {
            let a = left[row * width + width - 1];
            let b = right[row * width];
            (0..3).map(|c| u64::from(a[c].abs_diff(b[c]))).sum::<u64>()
        })
        .sum();
    total as f64 / (rows * 3) as f64
}

impl CubemapFaces {
    fn visit(&mut self, path: &str, blob: &[u8]) {
        let Ok(parsed) = gtf::Gtf::parse(blob) else {
            return;
        };
        let Some(texture) = parsed.only() else { return };
        if !texture.cubemap {
            // A face index is meaningless on a flat texture and is refused.
            assert!(
                texture.face_to_rgba(blob, 0).is_err(),
                "{path}: a flat texture accepted a face index"
            );
            return;
        }
        self.cubemaps += 1;
        assert_eq!(texture.faces(), 6, "{path}");
        let faces: Vec<_> = (0..6).map(|f| texture.face_to_rgba(blob, f)).collect();
        assert!(
            texture.face_to_rgba(blob, 6).is_err(),
            "{path}: a seventh face was accepted"
        );
        if faces.iter().any(Result::is_err) {
            self.refused += 1;
            return;
        }
        self.decoded += 1;
        // The last face's chain ends where the declared data does: no tail.
        assert_eq!(
            texture.face_range(5, texture.mip_levels - 1).end,
            texture.data.end,
            "{path}: the faces do not tile the data"
        );
        if texture.mip_levels > 1 {
            self.mip_chained += 1;
        }
        let (width, height) = texture.level_size(0);
        {
            let face = |i: usize| faces[i].as_ref().expect("checked").as_slice();
            let worst = SIDE_RING
                .windows(2)
                .map(|pair| seam(face(pair[0]), face(pair[1]), width as usize))
                .fold(0.0, f64::max);
            println!("  seam {worst:6.2}  {path}");
            self.seams.push((path.to_owned(), worst));
        }
        let means: Vec<[u64; 3]> = faces
            .iter()
            .map(|f| {
                let rgba = f.as_ref().expect("checked");
                assert_eq!(rgba.len(), width as usize * height as usize, "{path}");
                let n = rgba.len() as u64;
                std::array::from_fn(|c| {
                    rgba.iter().map(|p| u64::from(p[c])).sum::<u64>() / n.max(1)
                })
            })
            .collect();
        // **The content claim is asserted on the one sky whose picture was looked
        // at, and reported for the rest.** `amphiseum`'s is a night sky (every face
        // near black, so a bar measures exposure) and `zone_1`'s a featureless grey
        // void whose zenith and nadir are alike. Both are data, not decode errors.
        let luma = |m: &[u64; 3]| m[0] + m[1] + m[2];
        if path.ends_with("/sky.gtf") {
            self.skies += 1;
            println!(
                "  zenith {:4} nadir {:4} sides {:4} {:4} {:4} {:4}  {path}",
                luma(&means[2]),
                luma(&means[3]),
                luma(&means[0]),
                luma(&means[1]),
                luma(&means[4]),
                luma(&means[5])
            );
            if path.contains("talons_junction") {
                // Read off the decoded faces and checked against the picture: blue
                // zenith, white nadir, four pale horizon sides with a skyline. See
                // `docs/formats/gtf.md`.
                assert_eq!(
                    means[2],
                    [78, 123, 165],
                    "{path}: the +Y face is the zenith"
                );
                assert_eq!(
                    means[3],
                    [255, 255, 255],
                    "{path}: the -Y face is the nadir"
                );
                for side in [0, 1, 4, 5] {
                    assert!(
                        (190..=220).contains(&means[side][0]),
                        "{path}: face {side} should be a horizon, not {:?}",
                        means[side]
                    );
                }
            }
        }
    }

    fn check(self) {
        let Self {
            cubemaps,
            decoded,
            refused,
            skies,
            mip_chained,
            seams,
        } = self;
        println!(
            "{cubemaps} cubemaps, {decoded} decoded, {refused} refused, {skies} skies, \
             {mip_chained} with a mip chain"
        );
        assert_eq!(cubemaps, 23, "the disc's own count");
        assert_eq!(mip_chained, 8, "the disc's own count");
        assert!(skies >= 8, "only {skies} circuit skies found");
        let drawn = drawn_skies();
        assert_eq!(drawn.len(), 13, "twelve circuit skies and the Zone sky");
        for path in &drawn {
            let Some((_, worst)) = seams.iter().find(|(p, _)| p.eq_ignore_ascii_case(path)) else {
                panic!("{path}: a drawn sky is not on the disc");
            };
            assert!(
                *worst <= SEAM_BOUND,
                "{path}: a side seam differs by {worst:.2} a channel, over {SEAM_BOUND}: \
                 a face is read from the wrong offset"
            );
        }
    }
}
