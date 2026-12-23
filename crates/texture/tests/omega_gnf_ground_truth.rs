//! `oag_texture::gnf` against every real `.gnf` this project can extract from
//! the Omega Collection's nine archives (five base `omega-eu` + four patch
//! `omega-eu-patch`): `Texture::parse`, `Texture::decode` and
//! `Texture::block_levels`, each entry read once and held to all three.
//!
//! **`#[ignore]`d and never run in CI.** Needs
//! `data/extracted/ps4/omega-eu/uroot/` and
//! `data/extracted/ps4/omega-eu-patch/uroot/`, which this project does not
//! ship - see `docs/reverse-engineering/source-images.md`'s Omega
//! Collection section.
//!
//! ```sh
//! just test-data
//! ```
//!
//! Until 2026-10-12 this was three binaries (this one,
//! `omega_gnf_pixels_ground_truth.rs` and `omega_gnf_mips_ground_truth.rs`),
//! each opening the same archives and reading, parsing and decoding the same
//! entries; one pass now carries every claim the three made.
//!
//! **`crates/assets/tests/omega_psarc_ground_truth.rs` leans on this reading
//! every `.gnf` of `data00`-`data04` whole**: it checks only their magic, and
//! leaves "every entry reads without error" for them to the `read_path` here.
//!
//! # What this asserts, and what it deliberately does not
//!
//! Not a "real content" rate: `docs/formats/psarc.md`'s "Block data location"
//! section (and `crates/assets/tests/omega_psarc_ground_truth.rs`'s module
//! docs) establish that whether a given entry's bytes are present at all is a
//! property of this local dump, not of the reader, so there is no floor on how
//! many entries decode. What *is* a fact about the code:
//!
//! **Parse.** In the five base archives, every entry parses to a header with
//! a non-zero width and height, or is refused as `BadMagic`/`TooShort` (the
//! "garbage"/"all-zero" population `docs/formats/psarc.md` measures), never
//! another error and never a panic. A curated known-real entry decodes to the
//! exact fields hand-verified against the raw bytes: BC7/sRGB, 128x64, tiled.
//!
//! **Decode.** `decode` untiles `TileMode(13)` (`Thin_1DThin`) BC7; the
//! evidence is `docs/formats/gnf.md`'s "Tiling" section. It never panics, a
//! success has exactly `width * height` texels, and every error is one the
//! contract promises (`CorruptBlocks` for a base level with a block carrying
//! no valid BC7 mode bit, `UnsupportedFormat`, `DataOutOfBounds`, or `Tiled`
//! naming the *exact* `tile_mode` the descriptor declares). Every slice of an
//! archive has an entry that reached `decode`. `data08.psarc`'s `Data/fe/`
//! subtree (front-end images and fonts) is decoded in full, every entry is
//! accounted for, and at least one real picture decodes;
//! `crates/texture/examples/gnf_frontend_census.rs` measures the split. The
//! rest of `data08` is not decoded at full size, as it never was.
//!
//! **Mip chain**, for every BC7 `Thin_1DThin` entry, each an arithmetic fact
//! rather than a taste:
//!
//! 1. The level count is the descriptor's and every level is exactly
//!    `ceil(w/4) * ceil(h/4)` blocks of 16 bytes.
//! 2. The base level is the decode's, byte for byte: the blocks handed to the
//!    GPU decode to the same texels `Texture::decode` draws, so passing them
//!    through changes no base-level pixel.
//! 3. The authored chain is the base's own filtered down, to within BC7's
//!    quantisation: level 1 decoded sits within [`MEAN_LIMIT`] of a 2x2 box
//!    filter of level 0 decoded, which is what the renderer synthesises when it
//!    is not given a chain.

use std::path::PathBuf;

use oag_assets::psarc::Archive;
use oag_texture::gnf::{self, SurfaceFormat, Texture};

/// Level-0 texel count above which the chain's decode comparisons (2 and 3
/// above) are skipped, not its structure checks: one 4096-square BC7 costs as
/// much as hundreds of the small textures around it.
const DECODE_LIMIT: u32 = 1024 * 1024;

/// Mean absolute difference, in 8-bit channel units, that level 1 decoded may
/// sit from a box filter of level 0 decoded, averaged over every texture in
/// one test's slice. Every slice under the limit implies every archive under
/// it, the claim this held before the archives were sliced; each test prints
/// its own mean (1.04 to 2.75 per archive, worst single texture 28, in
/// `docs/formats/gnf.md`).
const MEAN_LIMIT: f64 = 4.0;

const BASE: &str = "omega-eu";
const PATCH: &str = "omega-eu-patch";

fn open(dir: &str, name: &str) -> Option<Archive> {
    let path: PathBuf = oag_testdata::exact(&format!("data/extracted/ps4/{dir}/uroot/{name}"))?;
    Some(Archive::open_file(&path).unwrap_or_else(|e| panic!("open {name}: {e}")))
}

/// What one sweep's entries came to.
#[derive(Default)]
struct Tally {
    /// `parse` refused it.
    unparsed: usize,
    /// `decode` was asked, and drew the picture.
    decoded: usize,
    /// `decode` refused a corrupt base level.
    corrupt: usize,
    /// `decode` refused it with another error the contract names.
    other: usize,
    /// `block_levels` returned a chain.
    chains: usize,
    /// `block_levels` refused a corrupt block in some level.
    chain_corrupt: usize,
    /// `block_levels` found no single 2D chain in the blob.
    chain_short: usize,
    /// Level 1 compared against a box filter of level 0.
    compared: usize,
    /// Non-power-of-two chains held level by level: the sum of each level's MAD from the one
    /// above filtered down, aligned and read a quarter of its width to the right.
    padded: (usize, f64, f64),
    mad_sum: f64,
    worst: (f64, String),
}

/// How hard one sweep holds its entries.
#[derive(Clone, Copy)]
struct Rules {
    /// A parse error other than `BadMagic`/`TooShort` fails, and a parsed
    /// header has non-zero dimensions. The five base archives.
    strict_parse: bool,
    /// `decode` runs at full size whatever the entry's size.
    decode: bool,
}

fn box_down(rgba: &[[u8; 4]], w: u32, h: u32) -> Vec<[u8; 4]> {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity((nw * nh) as usize);
    for y in 0..nh {
        for x in 0..nw {
            let at = |sx: u32, sy: u32| rgba[(sy.min(h - 1) * w + sx.min(w - 1)) as usize];
            let taps = [
                at(x * 2, y * 2),
                at(x * 2 + 1, y * 2),
                at(x * 2, y * 2 + 1),
                at(x * 2 + 1, y * 2 + 1),
            ];
            out.push(std::array::from_fn(|c| {
                ((taps.iter().map(|t| u32::from(t[c])).sum::<u32>() + 2) / 4) as u8
            }));
        }
    }
    out
}

fn check_entry(label: &str, path: &str, blob: &[u8], rules: Rules, tally: &mut Tally) {
    let texture = match Texture::parse(blob) {
        Ok(texture) => texture,
        Err(gnf::Error::BadMagic { .. } | gnf::Error::TooShort { .. }) => {
            tally.unparsed += 1;
            return;
        }
        Err(other) if rules.strict_parse => panic!("{label}: {path}: unexpected error: {other}"),
        Err(_) => {
            tally.unparsed += 1;
            return;
        }
    };
    if rules.strict_parse {
        assert!(texture.width > 0, "{label}: {path}: zero width");
        assert!(texture.height > 0, "{label}: {path}: zero height");
    }

    let decoded = rules.decode.then(|| {
        let result = texture.decode(blob);
        match &result {
            Ok(rgba) => {
                assert_eq!(
                    rgba.len(),
                    (texture.width * texture.height) as usize,
                    "{label}: {path}: wrong pixel count"
                );
                tally.decoded += 1;
            }
            Err(gnf::Error::CorruptBlocks { .. }) => tally.corrupt += 1,
            Err(gnf::Error::Tiled { tile_mode }) => {
                assert_eq!(
                    *tile_mode, texture.tile_mode.0,
                    "{label}: {path}: Error::Tiled named the wrong tile_mode"
                );
                tally.other += 1;
            }
            Err(gnf::Error::UnsupportedFormat { .. } | gnf::Error::DataOutOfBounds { .. }) => {
                tally.other += 1;
            }
            Err(e) => panic!("{label}: {path}: unexpected error: {e}"),
        }
        result
    });

    check_chain(path, blob, &texture, decoded, tally);
}

/// The mip-chain claims, reusing `decode`'s picture when the sweep already
/// drew it.
fn check_chain(
    path: &str,
    blob: &[u8],
    t: &Texture,
    decoded: Option<Result<Vec<[u8; 4]>, gnf::Error>>,
    tally: &mut Tally,
) {
    if t.surface_format != SurfaceFormat::Bc7 || t.tile_mode.0 != 13 {
        return;
    }
    let levels = match t.block_levels(blob) {
        Ok(levels) => levels,
        Err(gnf::Error::CorruptBlocks { .. }) => {
            tally.chain_corrupt += 1;
            return;
        }
        Err(e @ (gnf::Error::ChainLayout { .. } | gnf::Error::DataOutOfBounds { .. })) => {
            // Only a cube or cube array is not one 2D chain.
            assert!(t.last_array_slice > t.base_array_slice, "{path}: {e}");
            tally.chain_short += 1;
            return;
        }
        Err(e) => panic!("{path}: unexpected {e}"),
    };
    tally.chains += 1;
    assert_eq!(
        levels.len(),
        usize::from(t.last_mip_level - t.base_mip_level) + 1,
        "{path}"
    );
    for (level, blocks) in levels.iter().enumerate() {
        let wb = (t.width >> level).max(1).div_ceil(4);
        let hb = (t.height >> level).max(1).div_ceil(4);
        assert_eq!(
            blocks.len(),
            (wb * hb) as usize * 16,
            "{path} level {level}"
        );
    }
    if t.width * t.height > DECODE_LIMIT {
        return;
    }
    let drawn = decoded
        .unwrap_or_else(|| t.decode(blob))
        .unwrap_or_else(|e| panic!("{path}: block_levels gave a chain but decode() refused: {e}"));
    let base = gnf::decode_bc7_level(&levels[0], t.width, t.height).unwrap();
    assert_eq!(base, drawn, "{path}: base level differs from decode()");
    if !t.width.is_power_of_two() || !t.height.is_power_of_two() {
        check_padded_levels(&levels, (t.width, t.height), tally);
    }
    if levels.len() < 2 || t.width < 8 || t.height < 8 {
        return;
    }
    let (w1, h1) = (t.width / 2, t.height / 2);
    let authored = gnf::decode_bc7_level(&levels[1], w1, h1).unwrap();
    let filtered = box_down(&base, t.width, t.height);
    let total: u64 = authored
        .iter()
        .zip(&filtered)
        .flat_map(|(a, b)| a.iter().zip(b))
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    let mad = total as f64 / (authored.len() * 4) as f64;
    tally.mad_sum += mad;
    tally.compared += 1;
    if mad > tally.worst.0 {
        tally.worst = (mad, path.to_string());
    }
}

/// Every level of a non-power-of-two chain against the level above it filtered down: the
/// padded pitch of the lower levels (`docs/formats/gnf.md`, "Padded mip levels") is wrong by a
/// whole row offset if it is wrong at all.
fn check_padded_levels(levels: &[Vec<u8>], (width, height): (u32, u32), tally: &mut Tally) {
    let size = |level: usize| ((width >> level).max(1), (height >> level).max(1));
    let decoded = |level: usize| {
        let (w, h) = size(level);
        gnf::decode_bc7_level(&levels[level], w, h).expect("a whole level")
    };
    for level in 1..levels.len() {
        let ((pw, ph), (w, h)) = (size(level - 1), size(level));
        if pw < 8 {
            break;
        }
        let (above, here) = (decoded(level - 1), decoded(level));
        let mad = |shift: u32| {
            let moved: Vec<[u8; 4]> = (0..pw * ph)
                .map(|i| above[(i / pw * pw + (i % pw + shift).min(pw - 1)) as usize])
                .collect();
            let filtered = box_down(&moved, pw, ph);
            assert_eq!(filtered.len(), (w * h) as usize);
            let total: u64 = here
                .iter()
                .zip(&filtered)
                .flat_map(|(a, b)| a.iter().zip(b))
                .map(|(a, b)| u64::from(a.abs_diff(*b)))
                .sum();
            total as f64 / (here.len() * 4) as f64
        };
        tally.padded.0 += 1;
        tally.padded.1 += mad(0);
        tally.padded.2 += mad((pw / 4).max(4));
    }
}

/// Reads, checks and tallies every one of `paths`, prints the counts and
/// asserts the chain's mean over them.
fn sweep(archive: &mut Archive, paths: &[String], label: &str, rules: Rules) -> Tally {
    let mut tally = Tally::default();
    for path in paths {
        let blob = archive
            .read_path(path)
            .unwrap_or_else(|e| panic!("{label}: {path}: read failed: {e}"));
        check_entry(label, path, &blob, rules, &mut tally);
    }
    let mean = if tally.compared > 0 {
        tally.mad_sum / tally.compared as f64
    } else {
        0.0
    };
    println!(
        "{label}: {} entries, {} unparsed; decode: {} decoded, {} refused (corrupt base level), \
         {} other clean errors; {} chains untiled, {} refused corrupt, {} not one 2D chain; \
         level 1 vs box(level 0) over {}: mean MAD {mean:.3}, worst {:.3} ({})",
        paths.len(),
        tally.unparsed,
        tally.decoded,
        tally.corrupt,
        tally.other,
        tally.chains,
        tally.chain_corrupt,
        tally.chain_short,
        tally.compared,
        tally.worst.0,
        tally.worst.1
    );
    let (levels, aligned, shifted) = tally.padded;
    if levels > 0 {
        println!(
            "{label}: {levels} padded level(s), sum of MADs {aligned:.1}, shifted {shifted:.1}"
        );
        assert!(
            aligned * 2.0 < shifted,
            "{label}: {aligned:.1} vs {shifted:.1}"
        );
    }
    assert!(
        mean < MEAN_LIMIT,
        "{label}: mean MAD {mean:.3} over the limit"
    );
    tally
}

fn gnf_paths(archive: &Archive) -> Vec<String> {
    archive
        .paths()
        .iter()
        .filter(|p| p.to_ascii_lowercase().ends_with(".gnf"))
        .cloned()
        .collect()
}

/// `slice` of `slices`: entry `i` of the archive's `.gnf` list belongs to slice
/// `i % slices`, so the slices cover it with nothing left over. Every claim is
/// per entry except the chain's mean, which per slice is the stricter form,
/// and the guard that some entry reached `decode`, likewise.
fn check_archive(dir: &str, name: &str, (slice, slices): (usize, usize)) {
    let Some(mut archive) = open(dir, name) else {
        return;
    };
    let all = gnf_paths(&archive);
    let base = dir == BASE;
    if base {
        assert!(!all.is_empty(), "{name}: no .gnf entries at all");
    }
    let paths: Vec<String> = all.into_iter().skip(slice).step_by(slices).collect();
    let rules = Rules {
        strict_parse: base,
        decode: true,
    };
    let tally = sweep(&mut archive, &paths, name, rules);
    if !paths.is_empty() {
        assert!(
            tally.decoded + tally.corrupt + tally.other > 0,
            "{name}: not one of {} .gnf entries reached decode()",
            paths.len()
        );
    }
}

macro_rules! per_slice {
    ($($test:ident: $dir:ident, $name:literal, $slice:literal of $slices:literal;)*) => {$(
        #[test]
        #[ignore]
        fn $test() {
            check_archive($dir, $name, ($slice, $slices));
        }
    )*};
}

per_slice! {
    data00_slice_0: BASE, "data00.psarc", 0 of 8;
    data00_slice_1: BASE, "data00.psarc", 1 of 8;
    data00_slice_2: BASE, "data00.psarc", 2 of 8;
    data00_slice_3: BASE, "data00.psarc", 3 of 8;
    data00_slice_4: BASE, "data00.psarc", 4 of 8;
    data00_slice_5: BASE, "data00.psarc", 5 of 8;
    data00_slice_6: BASE, "data00.psarc", 6 of 8;
    data00_slice_7: BASE, "data00.psarc", 7 of 8;
    data01_slice_0: BASE, "data01.psarc", 0 of 3;
    data01_slice_1: BASE, "data01.psarc", 1 of 3;
    data01_slice_2: BASE, "data01.psarc", 2 of 3;
    data02_slice_0: BASE, "data02.psarc", 0 of 3;
    data02_slice_1: BASE, "data02.psarc", 1 of 3;
    data02_slice_2: BASE, "data02.psarc", 2 of 3;
    data03: BASE, "data03.psarc", 0 of 1;
    data04_slice_0: BASE, "data04.psarc", 0 of 2;
    data04_slice_1: BASE, "data04.psarc", 1 of 2;
    patch_data05: PATCH, "data05.psarc", 0 of 1;
    patch_data07: PATCH, "data07.psarc", 0 of 1;
    patch_data09: PATCH, "data09.psarc", 0 of 1;
}

/// `data08.psarc`: every entry's chain, and its `Data/fe/` subtree
/// (`Data/fe/images/*.gnf`, `Data/fe/fonts/*.gnf`) decoded in full. Asserts
/// `decoded > 0` outright for the subtree, not just that something reached
/// `decode`: `crates/texture/examples/gnf_frontend_census.rs` measured 219 of
/// it drawing clean, so a drop to zero real pictures is what this catches.
#[test]
#[ignore]
fn patch_data08() {
    let Some(mut archive) = open(PATCH, "data08.psarc") else {
        return;
    };
    let (fe, rest): (Vec<String>, Vec<String>) = gnf_paths(&archive)
        .into_iter()
        .partition(|p| p.to_ascii_lowercase().contains("/fe/"));
    assert!(
        !fe.is_empty(),
        "data08.psarc: no Data/fe/*.gnf entries at all"
    );

    let label = "data08.psarc Data/fe/";
    let decode = Rules {
        strict_parse: false,
        decode: true,
    };
    let tally = sweep(&mut archive, &fe, label, decode);
    assert_eq!(
        tally.decoded + tally.corrupt + tally.other + tally.unparsed,
        fe.len(),
        "{label}: not every entry reached an accounted-for outcome"
    );
    assert!(
        tally.decoded > 0,
        "{label}: not one real front-end image decoded"
    );

    let chain_only = Rules {
        strict_parse: false,
        decode: false,
    };
    sweep(
        &mut archive,
        &rest,
        "data08.psarc outside Data/fe/",
        chain_only,
    );
}

#[test]
#[ignore]
fn the_known_real_holographic_glow_decodes_exactly() {
    let Some(mut archive) = open(BASE, "data03.psarc") else {
        return;
    };
    let bytes = archive
        .read_path("Data/art/published/hdships/harimau/Livery2/Holographic_02_GLOW.gnf")
        .expect("reads");
    let texture = Texture::parse(&bytes).expect("parses");
    assert_eq!(texture.surface_format, SurfaceFormat::Bc7);
    assert_eq!(texture.width, 128);
    assert_eq!(texture.height, 64);
    assert!(!texture.is_linear(), "this sample is genuinely tiled");
}

/// A micro-tiled BC1 surface (8-byte blocks) untiles with the same `Thin_1DThin` order as BC7:
/// the terrain grass `park`, `square`, `tower` and `arena` share. The base level is 4096 square,
/// over [`DECODE_LIMIT`], so the sweep skips its comparison; here the chain is held to its own
/// arithmetic and level 1 to a box filter of level 0, which a wrong tile order fails by a wide
/// margin (neighbouring texels of a mis-ordered level 0 are unrelated to level 1's).
#[test]
#[ignore]
fn the_micro_tiled_bc1_grass_terrain_untiles_to_a_coherent_chain() {
    let Some(mut archive) = open(BASE, "data00.psarc") else {
        return;
    };
    let bytes = archive
        .read_path("Data/environments2048/shared/objectlibrary/textures/grass_terrain_bc1.gnf")
        .expect("reads");
    let t = Texture::parse(&bytes).expect("parses");
    assert_eq!(t.surface_format, SurfaceFormat::Bc1);
    assert_eq!(t.tile_mode.0, 13);
    assert_eq!((t.width, t.height), (4096, 4096));
    let levels = t.block_levels(&bytes).expect("the chain untiles");
    assert_eq!(levels.len(), 13);
    for (level, blocks) in levels.iter().enumerate() {
        let wb = (t.width >> level).max(1).div_ceil(4);
        let hb = (t.height >> level).max(1).div_ceil(4);
        assert_eq!(blocks.len(), (wb * hb) as usize * 8, "level {level}");
    }
    let drawn = t.decode(&bytes).expect("the base level decodes");
    let dxt1 = |blocks: &[u8], w, h| {
        oag_texture::gtf::decode_level(oag_texture::gtf::Format::Dxt1, blocks, w, h, 0, true)
            .expect("the level decodes")
    };
    assert_eq!(dxt1(&levels[0], 4096, 4096), drawn);
    let authored = dxt1(&levels[1], 2048, 2048);
    // Level 1 against a box filter of level 0 read `shift` level-0 texels to the right: a wrong
    // tile order moves content by more than that, and the grass's own detail is finer than 4.
    let mad_at = |shift: u32| {
        let mut shifted = vec![[0u8; 4]; drawn.len()];
        for y in 0..4096usize {
            for x in 0..4096usize {
                shifted[y * 4096 + x] = drawn[y * 4096 + (x + shift as usize).min(4095)];
            }
        }
        let filtered = box_down(&shifted, 4096, 4096);
        let total: u64 = authored
            .iter()
            .zip(&filtered)
            .flat_map(|(a, b)| a.iter().zip(b))
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        total as f64 / (authored.len() * 4) as f64
    };
    let (aligned, shifted) = (mad_at(0), mad_at(4));
    println!(
        "grass_terrain_bc1: level 1 against level 0 filtered: MAD {aligned:.2}, 4 texels off {shifted:.2}"
    );
    assert!(aligned < 8.0, "MAD {aligned}");
    assert!(
        shifted > 2.5 * aligned,
        "{shifted} is not apart from {aligned}"
    );
}

/// `name` out of the first base archive that holds it.
fn base_entry(name: &str) -> Option<Vec<u8>> {
    let mut seen = false;
    for archive in [
        "data00.psarc",
        "data01.psarc",
        "data02.psarc",
        "data03.psarc",
        "data04.psarc",
    ] {
        let Some(mut archive) = open(BASE, archive) else {
            continue;
        };
        seen = true;
        if let Ok(bytes) = archive.read_path(name) {
            return Some(bytes);
        }
    }
    assert!(!seen, "{name}: in no base archive");
    None
}

/// An IEEE half's value.
fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f32::from(bits & 0x3ff);
    sign * match exponent {
        0 => mantissa * 2f32.powi(-24),
        31 => f32::INFINITY,
        e => (1.0 + mantissa / 1024.0) * 2f32.powi(e - 15),
    }
}

/// The panel map the panelmap road marches into (`docs/ghidra/functions/ps4-omega-eu/
/// panel-displacement.md`, "The panel map") reads as a signed distance field in texture-height
/// units: under `Texture::half_floats`' micro-tile order its gradient is one texture height per
/// texture height (`1/256` a texel on a 256-high map) almost everywhere, which a wrong texel
/// order breaks at nearly every texel, and it spans the measured range.
#[test]
#[ignore]
fn the_panel_map_is_a_distance_field_in_texture_heights() {
    let Some(bytes) = base_entry(
        "Data/environments2048/shared/objectlibrary/Textures/Track_A_Floor_panel_df.gnf",
    ) else {
        return;
    };
    let texture = Texture::parse(&bytes).expect("parses");
    assert_eq!(texture.surface_format, SurfaceFormat::Format16);
    assert_eq!(texture.channel_type, gnf::ChannelType::Float);
    assert_eq!((texture.width, texture.height), (1024, 256));
    let field: Vec<f32> = texture
        .half_floats(&bytes)
        .expect("decodes")
        .into_iter()
        .map(half)
        .collect();
    let (w, h) = (1024usize, 256usize);
    let mut gradients = Vec::new();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let at = |x: usize, y: usize| field[y * w + x];
            let gx = (at(x + 1, y) - at(x - 1, y)) / 2.0;
            let gy = (at(x, y + 1) - at(x, y - 1)) / 2.0;
            gradients.push((gx * gx + gy * gy).sqrt());
        }
    }
    gradients.sort_by(f32::total_cmp);
    let median = gradients[gradients.len() / 2];
    assert!(
        (median - 1.0 / 256.0).abs() < 0.0001,
        "median gradient {median}, want 1/256"
    );
    let low = field.iter().copied().fold(f32::INFINITY, f32::min);
    let high = field.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        (low + 0.345).abs() < 0.01 && (high - 0.078).abs() < 0.01,
        "range {low}..{high}"
    );
    let recessed = field.iter().filter(|&&d| d > 0.0).count() as f64 / field.len() as f64;
    assert!((recessed - 0.14).abs() < 0.01, "recessed share {recessed}");
}

/// Sol's `skyCube.gnf` is a four-cube BC7 array under `Texture::cube_faces`' layout: the layout
/// accounts for every byte (else `ChainLayout`), the four cubes are progressively blurred (detail
/// falls cube by cube), and the sun's glare sits on the fifth slice, `+Z`, which with the
/// program's `(R.x, R.y, -R.z)` lookup is the world's `-Z` the circuit's sun direction points
/// into (`panel-displacement.md`, "`skyCube.gnf`").
#[test]
#[ignore]
fn sols_sky_cube_is_four_ever_blurrier_cubes_with_the_sun_on_plus_z() {
    let Some(bytes) = base_entry("Data/environments2048/sol/skyCube.gnf") else {
        return;
    };
    let texture = Texture::parse(&bytes).expect("parses");
    assert_eq!(texture.surface_format, SurfaceFormat::Bc7);
    assert_eq!((texture.width, texture.height), (1024, 1024));
    let luma =
        |t: &[u8; 4]| 0.25 * f64::from(t[0]) + 0.5 * f64::from(t[1]) + 0.25 * f64::from(t[2]);
    let side = 64usize;
    let mut detail = Vec::new();
    for cube in 0..4 {
        let faces = texture.cube_faces(&bytes, 4, cube).expect("decodes");
        let mut energy = 0.0;
        for face in &faces {
            assert_eq!(face.len(), side * side);
            for y in 0..side {
                for x in 1..side {
                    energy += (luma(&face[y * side + x]) - luma(&face[y * side + x - 1])).abs();
                }
            }
        }
        detail.push(energy);
        if cube == 0 {
            let brightest = (0..6)
                .max_by(|&a, &b| {
                    let peak = |f: usize| faces[f].iter().map(luma).fold(0.0, f64::max);
                    peak(a).total_cmp(&peak(b))
                })
                .expect("six faces");
            assert_eq!(brightest, 4, "the sun's face");
        }
    }
    assert!(
        detail.windows(2).all(|pair| pair[1] < pair[0]),
        "detail per cube {detail:?}"
    );
}
