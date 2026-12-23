use super::*;

/// A 16x16 BC7 `Thin_1DThin` `.gnf` whose blocks all carry a valid mode, with
/// `levels` mip levels (1 or 2; each level here is one 8x8-block tile).
fn gnf(levels: u32) -> Vec<u8> {
    sized_gnf(16, levels)
}

/// [`gnf`] at `side` texels square, up to 32.
fn sized_gnf(side: u32, levels: u32) -> Vec<u8> {
    let contents_len = 8 + 36;
    let data_offset = 8 + contents_len;
    let mut bytes = vec![0u8; data_offset + levels as usize * 1024];
    bytes[0..4].copy_from_slice(b"GNF ");
    bytes[4..8].copy_from_slice(&(contents_len as u32).to_le_bytes());
    bytes[8] = 2;
    bytes[9] = 1;
    bytes[10] = 8;
    let word1 = 0x29u32 << 20;
    let word2 = (side - 1) | ((side - 1) << 14);
    let word3 = (0x0du32 << 20) | ((levels - 1) << 16);
    let word4 = (side - 1) << 13;
    for (offset, word) in [(4, word1), (8, word2), (12, word3), (16, word4)] {
        bytes[16 + offset..16 + offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    for block in bytes[data_offset..].as_chunks_mut::<16>().0 {
        block[0] = 1;
    }
    bytes
}

#[test]
fn a_gnf_chain_keeps_its_blocks_and_its_levels() {
    let texture = ModelTexture::from_gnf("chain", &gnf(2)).expect("decodes");
    let Texels::Blocks { format, levels } = &texture.texels else {
        panic!("a two-level BC7 chain must stay in blocks");
    };
    assert_eq!(*format, BlockFormat::Bc7);
    assert_eq!(levels.iter().map(Vec::len).collect::<Vec<_>>(), [256, 64]);
    assert_eq!(texture.cpu_bytes(), 320);
}

#[test]
fn a_single_level_gnf_decodes_to_rgba_so_the_renderer_can_mip_it() {
    let texture = ModelTexture::from_gnf("flat", &gnf(1)).expect("decodes");
    assert_eq!(texture.rgba().map(<[u8]>::len), Some(16 * 16 * 4));
}

#[test]
fn the_form_a_gnf_took_is_counted_so_a_loader_can_say_how_many_fell_back() {
    let (_, chain) = ModelTexture::from_gnf_form("chain", &gnf(2)).expect("decodes");
    let (_, flat) = ModelTexture::from_gnf_form("flat", &gnf(1)).expect("decodes");
    assert_eq!((chain, flat), (GnfForm::Blocks, GnfForm::SingleLevel));
    let mut counts = GnfCounts::default();
    assert_eq!(counts.describe(), "", "a build with no .gnf says nothing");
    for form in [chain, flat, flat, GnfForm::Decoded, GnfForm::BlocksRefused] {
        counts.record(form);
    }
    assert_eq!(counts.fell_back(), 3);
    assert_eq!(
        counts.describe(),
        "; 1 .gnf texture(s) kept as BC7 blocks, 1 decoded to RGBA8 with the disc's chain \
         (off the block grid), 3 decoded to RGBA8 with a synthesised chain \
         (2 single-level, 1 refused as blocks)"
    );
}

#[test]
fn a_gnf_the_decoder_refuses_draws_nothing() {
    let mut bytes = gnf(2);
    bytes[8 + 8 + 4 + 3] = 0x20 << 2; // surface format 0x3f: no decoder
    assert!(ModelTexture::from_gnf("bad", &bytes).is_none());
}

#[test]
fn blocks_decode_back_to_the_same_texels_the_rgba_path_draws() {
    let bytes = gnf(2);
    let chain = ModelTexture::from_gnf("chain", &bytes).unwrap();
    let flat = ModelTexture::from_gnf("flat", &gnf(1)).unwrap();
    assert_eq!(chain.to_rgba().unwrap(), flat.to_rgba().unwrap());
}

#[test]
fn releasing_a_model_keeps_its_slots_and_frees_its_texels() {
    let texture = std::sync::Arc::new(ModelTexture::from_gnf("chain", &gnf(2)).unwrap());
    let mut model = crate::mesh::Model::none("m");
    model.textures = vec![Some(texture.clone()), None, Some(texture.clone())];
    model.lightmaps = vec![Some(texture.clone()), None, None];
    model.release_texels();
    assert_eq!(model.textures.len(), 3);
    assert!(model.textures[1].is_none());
    let kept = model.textures[0].as_ref().unwrap();
    assert_eq!(
        (kept.label.as_str(), kept.width, kept.height),
        ("chain", 16, 16)
    );
    assert_eq!(kept.cpu_bytes(), 0);
    assert!(std::sync::Arc::ptr_eq(
        kept,
        model.textures[2].as_ref().unwrap()
    ));
    assert_eq!(model.lightmaps[0].as_ref().unwrap().cpu_bytes(), 0);
    assert_eq!(
        texture.cpu_bytes(),
        320,
        "another owner's copy is untouched"
    );
}

/// A one-texture `.gtf`: `format` byte, `pitch` bytes, and `payload` as the
/// whole declared chain.
fn gtf(format: u8, (width, height): (u16, u16), mips: u8, pitch: u32, payload: &[u8]) -> Vec<u8> {
    let data_offset = 48u32;
    let mut bytes = Vec::new();
    let length = payload.len() as u32;
    for word in [0x0201_0100, length + 36, 1, 0, data_offset, length] {
        bytes.extend_from_slice(&u32::to_be_bytes(word));
    }
    bytes.extend_from_slice(&[format, mips, 2, 0]);
    bytes.extend_from_slice(&0xaae4u32.to_be_bytes());
    for half in [width, height, 1] {
        bytes.extend_from_slice(&half.to_be_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(&pitch.to_be_bytes());
    bytes.extend_from_slice(&0u32.to_be_bytes());
    assert_eq!(bytes.len(), data_offset as usize);
    bytes.extend_from_slice(payload);
    bytes
}

fn chain_of(texture: &ModelTexture) -> &[Vec<u8>] {
    let Texels::Authored(levels) = &texture.texels else {
        panic!("{}: not the authored chain", texture.label);
    };
    levels
}

/// A linear `A8R8G8B8` whose lower levels are a colour no box filter of its
/// red base makes.
fn red_over_green_over_blue() -> Vec<u8> {
    let mut payload = Vec::new();
    for (texels, argb) in [
        (16, [255, 255, 0, 0]),
        (4, [255, 0, 255, 0]),
        (1, [255, 0, 0, 255]),
    ] {
        for _ in 0..texels {
            payload.extend_from_slice(&argb);
        }
    }
    gtf(0xa5, (4, 4), 3, 0, &payload)
}

#[test]
fn a_non_block_gtf_keeps_the_levels_its_file_authors() {
    let texture = ModelTexture::from_gtf("argb", &red_over_green_over_blue()).expect("decodes");
    let levels = chain_of(&texture);
    assert_eq!(levels.iter().map(Vec::len).collect::<Vec<_>>(), [64, 16, 4]);
    assert_eq!(levels[1][..4], [0, 255, 0, 255]);
    assert_eq!(levels[2][..4], [0, 0, 255, 255]);
}

#[test]
fn a_composite_of_a_chain_is_made_level_by_level() {
    let texture = ModelTexture::from_gtf("argb", &red_over_green_over_blue()).expect("decodes");
    let swapped = texture
        .mapped("swapped".into(), |[r, g, b, a]| [b, r, g, a])
        .expect("reads");
    let levels = chain_of(&swapped);
    assert_eq!(levels.len(), 3);
    assert_eq!(levels[1][..4], [0, 0, 255, 255]);
}

#[test]
fn an_off_grid_block_gtf_decodes_every_authored_level() {
    // DXT1 6x6 (2x2 blocks), then 3x3 (one block): every block all white, then all black.
    let white = [0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0];
    let mut payload = white.repeat(4);
    payload.extend_from_slice(&[0; 8]);
    let texture =
        ModelTexture::from_gtf("dxt", &gtf(0x86, (6, 6), 2, 0, &payload)).expect("decodes");
    let levels = chain_of(&texture);
    assert_eq!(levels.iter().map(Vec::len).collect::<Vec<_>>(), [144, 36]);
    assert_eq!((levels[0][0], levels[1][0]), (255, 0));
}

#[test]
fn a_pitched_block_gtf_keeps_its_blocks_with_the_rows_packed_tight() {
    // DXT1 8x4: one row of two blocks padded to 32 bytes, at every level.
    let mut payload = vec![0u8; 64];
    payload[0..16].fill(1);
    payload[32..40].fill(2);
    let texture =
        ModelTexture::from_gtf("pitched", &gtf(0xa6, (8, 4), 2, 32, &payload)).expect("decodes");
    let Texels::Blocks { levels, .. } = &texture.texels else {
        panic!("a pitched chain keeps its blocks");
    };
    assert_eq!(levels, &[vec![1; 16], vec![2; 8]]);
}

#[test]
fn an_off_grid_gnf_chain_is_decoded_as_authored() {
    let (texture, form) = ModelTexture::from_gnf_form("off", &sized_gnf(18, 2)).expect("decodes");
    assert_eq!(form, GnfForm::Decoded);
    assert_eq!(
        chain_of(&texture).iter().map(Vec::len).collect::<Vec<_>>(),
        [18 * 18 * 4, 9 * 9 * 4]
    );
}

#[test]
fn a_composite_of_a_block_chain_decodes_every_level_first() {
    let texture = ModelTexture::from_gnf("chain", &gnf(2)).expect("decodes");
    let out = texture
        .mapped("opaque".into(), |[r, g, b, _]| [r, g, b, 255])
        .expect("reads");
    assert_eq!(
        chain_of(&out).iter().map(Vec::len).collect::<Vec<_>>(),
        [16 * 16 * 4, 8 * 8 * 4]
    );
}
