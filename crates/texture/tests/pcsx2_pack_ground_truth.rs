//! PCSX2 pack names against the PS2 disc's texture blobs.
//!
//! **`#[ignore]`d and never run in CI**: needs `pulse-ps2-eu.chd` and the
//! Pulse PCSX2 pack at `data/texture-packs/WipEout-Pulse-PCSX2-Pack-2026-01-07/pack.zip`
//! (or `OAG_PCSX2_PACK_ZIP`). `docs/formats/pcsx2-texture-pack.md` has the law.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use oag_disc::DiscImage;
use oag_formats::wad::{self, Compression, Directory};
use oag_texture::ps2_texture;
use oag_texture::replacement_pcsx2;

const PS2_ARCHIVES: [&str; 2] = ["54748/WADS2.WAD", "54748/WADSP.WAD"];

fn pack_names() -> Option<BTreeSet<String>> {
    let path = std::env::var_os("OAG_PCSX2_PACK_ZIP")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../data/texture-packs/WipEout-Pulse-PCSX2-Pack-2026-01-07/pack.zip")
        });
    let file = std::fs::File::open(&path).ok()?;
    let zip = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    Some(
        zip.file_names()
            .filter_map(Result::ok)
            .filter(|n| n.ends_with(".png"))
            .map(|n| {
                let leaf = n.rsplit('/').next().unwrap_or(&n);
                oag_texture::replacement_pcsx2::normalise(leaf.trim_end_matches(".png"))
            })
            .collect(),
    )
}

fn blobs(disc: &mut DiscImage, archive_path: &str, mut each: impl FnMut(usize, &[u8])) {
    let archive = disc
        .entries()
        .expect("entries")
        .iter()
        .find(|e| e.path == archive_path)
        .unwrap_or_else(|| panic!("{archive_path} present"))
        .clone();
    let header = disc
        .read_entry_range(&archive, 0, wad::HEADER_LEN as u64)
        .expect("header");
    let count = Directory::peek_entry_count(&header).expect("entry count");
    let dir_bytes = disc
        .read_entry_range(&archive, 0, Directory::directory_len(count))
        .expect("directory");
    let dir = Directory::parse(&dir_bytes, Some(archive.size)).expect("parse directory");
    for (index, entry) in dir.entries.iter().enumerate() {
        if entry.size == 0 {
            continue;
        }
        let raw = disc
            .read_entry_range(&archive, u64::from(entry.offset), u64::from(entry.size))
            .expect("blob");
        let blob = match entry.compression {
            Compression::None => raw,
            Compression::Lzss => {
                oag_formats::lzss::decompress(&raw, entry.size_uncompressed as usize).expect("lzss")
            }
            Compression::Zlib => continue,
        };
        each(index, &blob);
    }
}

/// Names the pack holds that the disc's blobs do not reproduce: 45 runtime variants of nine
/// disc textures (`docs/formats/pcsx2-texture-pack.md`, "Not reproduced"). A fall below this
/// is a regression.
const MIN_REPRODUCED: usize = 726;

#[test]
#[ignore = "needs pulse-ps2-eu.chd and the Pulse PCSX2 pack"]
fn names_against_the_pack() {
    let Some(image) = oag_testdata::image("pulse-ps2-eu.chd") else {
        eprintln!("skip: pulse-ps2-eu.chd is absent");
        return;
    };
    let Some(pack) = pack_names() else {
        eprintln!("skip: the Pulse PCSX2 pack is absent");
        return;
    };
    let mut disc = DiscImage::open(&image).expect("open");

    let mut named: BTreeMap<String, usize> = BTreeMap::new();
    let mut textures = 0usize;
    for archive in PS2_ARCHIVES {
        blobs(&mut disc, archive, |_, blob| {
            let Ok(head) = ps2_texture::header(blob) else {
                return;
            };
            textures += 1;
            // The GS memory model reads back what the decoder unpicks, for every 8-bit texture.
            if head.bits_per_pixel == 8
                && let Ok(decoded) = ps2_texture::parse(blob)
            {
                assert_eq!(
                    replacement_pcsx2::read_back_t8(blob).as_deref().ok(),
                    Some(&decoded.indices[..]),
                    "a {}x{} {:?} texture",
                    head.width,
                    head.height,
                    head.layout
                );
            }
            let n = replacement_pcsx2::name(blob).expect("every texture has a name");
            *named.entry(n.to_string()).or_default() += 1;
        });
    }

    let palettes: BTreeSet<&str> = named.keys().map(|n| &n[17..33]).collect();
    let all_three = pack
        .iter()
        .all(|n| n.len() == 42 && n.matches('-').count() == 2);
    let palette_hits = pack
        .iter()
        .filter(|n| palettes.contains(&n[17..33]))
        .count();
    let reproduced: Vec<&String> = pack.iter().filter(|n| named.contains_key(*n)).collect();
    let missed: BTreeMap<&str, usize> =
        pack.iter()
            .filter(|n| !named.contains_key(*n))
            .fold(BTreeMap::new(), |mut by_bits, n| {
                *by_bits.entry(&n[34..]).or_default() += 1;
                by_bits
            });
    eprintln!(
        "{textures} textures, {} distinct names; the pack holds {} names, {palette_hits} with a \
         palette hash of ours, {} reproduced whole; the rest by TEX0 bits: {missed:?}",
        named.len(),
        pack.len(),
        reproduced.len()
    );
    assert!(all_three, "every name in the pack is the three-field form");
    assert_eq!(palette_hits, pack.len(), "every palette hash is reproduced");
    assert!(
        reproduced.len() >= MIN_REPRODUCED,
        "{} of {} names reproduced",
        reproduced.len(),
        pack.len()
    );
}

/// Which blobs the unreproduced names belong to, found by their palette hash (all 771 palette
/// hashes match), and what each candidate's texture hash would be under other readings.
#[test]
#[ignore = "scratch sweep: set OAG_SWEEP, needs pulse-ps2-eu.chd and the Pulse PCSX2 pack"]
fn sweep_the_unreproduced_names() {
    if std::env::var_os("OAG_SWEEP").is_none() {
        return;
    }
    let (Some(image), Some(pack)) = (oag_testdata::image("pulse-ps2-eu.chd"), pack_names()) else {
        return;
    };
    let mut disc = DiscImage::open(&image).expect("open");
    type Candidate = (String, u16, u16, ps2_texture::Layout, Vec<u8>);
    let mut by_palette: BTreeMap<String, Vec<Candidate>> = BTreeMap::new();
    let mut ours = BTreeSet::new();
    for archive in PS2_ARCHIVES {
        blobs(&mut disc, archive, |_, blob| {
            let Ok(head) = ps2_texture::header(blob) else {
                return;
            };
            let n = replacement_pcsx2::name(blob).unwrap().to_string();
            ours.insert(n.clone());
            by_palette.entry(n[17..33].to_string()).or_default().push((
                n,
                head.width,
                head.height,
                head.layout,
                blob.to_vec(),
            ));
        });
    }
    for want in pack.iter().filter(|n| !ours.contains(*n)) {
        let candidates = &by_palette[&want[17..33]];
        let same_bits: Vec<_> = candidates
            .iter()
            .filter(|c| c.0[34..] == want[34..])
            .collect();
        eprintln!(
            "{want}: {} blob(s) share the palette, {} share the bits {:?}",
            candidates.len(),
            same_bits.len(),
            candidates
                .iter()
                .map(|c| (c.1, c.2, c.3))
                .collect::<Vec<_>>()
        );
        for c in candidates {
            let parts = ps2_texture::parts(&c.4).unwrap();
            let raw = oag_texture::xxh3::xxh3_64(parts.texels);
            let rows = oag_texture::xxh3::xxh3_64(
                &replacement_pcsx2::read_back_t8(&c.4).unwrap_or_default(),
            );
            eprintln!(
                "    {}x{} {:?}: ours {} raw {raw:016x} rows {rows:016x}",
                c.1,
                c.2,
                c.3,
                &c.0[..16]
            );
        }
    }
}
