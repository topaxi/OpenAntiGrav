use std::collections::HashMap;

use super::*;
use crate::png::encode_rgba;
use crate::ps2_texture::tests::blob;
use crate::replacer::{Files, Replacements};

struct Memory(HashMap<String, Vec<u8>>);

impl Files for Memory {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.get(name).cloned()
    }
}

#[test]
fn the_gs_memory_reads_back_the_texels_the_decoder_unpicks() {
    // A CT32 blit of half the size (the swizzled shape), a direct PSMT8 transfer, and a
    // narrow one that never fills a block.
    for (w, h, rrw, rrh) in [
        (64, 64, 32, 32),
        (128, 64, 64, 32),
        (32, 32, 32, 32),
        (16, 16, 8, 8),
    ] {
        let data = blob(w, h, 8, rrw, rrh);
        let decoded = ps2_texture::parse(&data).expect("parse");
        assert_eq!(
            read_back_t8(&data).expect("read back"),
            decoded.indices,
            "{w}x{h} through the GS memory"
        );
    }
}

#[test]
fn a_name_is_the_two_hashes_and_the_tex0_bits() {
    let data = blob(64, 32, 8, 32, 16);
    let name = name(&data).expect("name");
    // PSMT8 (0x13), TW = 6, TH = 5.
    assert_eq!(name.bits, 0x13 | (6 << 6) | (5 << 10));
    let text = name.to_string();
    assert_eq!(text.len(), 16 + 1 + 16 + 1 + 8);
    assert!(text.ends_with("-00001593"), "{text}");
    assert_eq!(parse_stem(&text), Some(name.key()));
}

#[test]
fn a_texture_and_its_palette_each_change_the_name() {
    let mut data = blob(64, 64, 8, 32, 32);
    let first = name(&data).unwrap();
    let texel = ps2_texture::TEXEL_OFFSET;
    data[texel] ^= 0xff;
    let other_texels = name(&data).unwrap();
    assert_ne!(other_texels.texture_hash, first.texture_hash);
    assert_eq!(other_texels.palette_hash, first.palette_hash);

    let clut = texel + 64 * 64 + ps2_texture::CLUT_SETUP_QWORDS * 16;
    data[clut] ^= 0xff;
    let other_palette = name(&data).unwrap();
    assert_eq!(other_palette.texture_hash, other_texels.texture_hash);
    assert_ne!(other_palette.palette_hash, first.palette_hash);
}

#[test]
fn a_stem_is_parsed_as_pcsx2_parses_it() {
    // The old TCC bit is dropped, and a hash with its leading zeros cut is the same number.
    assert_eq!(
        parse_stem("9a618efa725a93aa-a75ba8ab9a1375c6-00005553"),
        Some((0x9a61_8efa_725a_93aa, 0xa75b_a8ab_9a13_75c6, 0x1553))
    );
    assert_eq!(
        parse_stem("1146d7d3824deb9-0000000000000002-00001993"),
        Some((0x0114_6d7d_3824_deb9, 2, 0x1993))
    );
    assert_eq!(
        normalise("1146d7d3824deb9-2-00005993"),
        "01146d7d3824deb9-0000000000000002-00001993"
    );
    for not_a_key in [
        "9a618efa725a93aa-00005553",
        "9a618efa725a93aa-a75ba8ab9a1375c6-r64x64-00005553",
        "9a618efa725a93aa-a75ba8ab9a1375c6-00005553-mip1",
        "readme",
    ] {
        assert_eq!(parse_stem(not_a_key), None, "{not_a_key}");
    }
}

#[test]
fn a_pack_replaces_the_blob_its_file_name_names() {
    let data = blob(64, 64, 8, 32, 32);
    let key = name(&data).unwrap();
    let picture = encode_rgba(128, 128, &vec![200; 128 * 128 * 4]);
    // The same texture under the old spelling (TCC bit set), in a folder, plus noise.
    let wanted = format!(
        "ships/feisar/{:x}-{:x}-{:08x}.png",
        key.texture_hash,
        key.palette_hash,
        key.bits | UNUSED_TCC_BIT
    );
    let files: HashMap<String, Vec<u8>> = [
        (wanted.clone(), picture),
        ("readme.txt".to_string(), b"hello".to_vec()),
    ]
    .into();
    let paths = vec![
        wanted,
        "readme.txt".to_string(),
        "fe/x-r4x4-1.png".to_string(),
    ];
    let pack = Replacements::pcsx2("Pulse", "SCES-54748", paths, Box::new(Memory(files)));

    assert_eq!(pack.keys(), 1);
    assert!(pack.serves("SCES-54748") && pack.serves("SCES54748") && !pack.serves("SCES-50000"));
    let image = pack.find_ps2(&data).expect("the pack has this texture");
    assert_eq!((image.width, image.height), (128, 128));
    assert_eq!(pack.replaced(), 1);

    let mut other = data.clone();
    other[ps2_texture::TEXEL_OFFSET] ^= 0xff;
    assert!(
        pack.find_ps2(&other).is_none(),
        "another texture is the disc's own"
    );
}
