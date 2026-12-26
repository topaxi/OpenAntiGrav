//! What [`super::apply`] does to a model's texture slots. No game data in any
//! test: the skin and the hull are both built by hand.

use super::*;

/// A skin whose four blocks are distinguishable: block `n`'s palette entry 0
/// is `[n, n, n, 255]`, so `to_rgba()`'s first pixel names which block it
/// came from.
fn skin() -> ship_skin::Skin {
    let sizes = [
        (ship_skin::LARGE_SIDE, ship_skin::LARGE_SIDE),
        (ship_skin::LARGE_SIDE, ship_skin::LARGE_SIDE),
        (ship_skin::LARGE_SIDE, ship_skin::LARGE_SIDE),
        (ship_skin::SMALL_SIDE, ship_skin::SMALL_SIDE),
    ];
    let blocks = std::array::from_fn(|n| {
        let (width, height) = sizes[n];
        let mut palette = [[0u8, 0, 0, 255]; 16];
        palette[0] = [n as u8, n as u8, n as u8, 255];
        ship_skin::Block {
            width,
            height,
            palette,
            indices: vec![0u8; width * height],
        }
    });
    ship_skin::Skin {
        team_name: "Test".to_string(),
        blocks,
    }
}

/// One texture slot, with a label and a tiny distinct picture so a test can
/// tell a replaced slot from an untouched one.
fn texture(label: &str) -> Option<std::sync::Arc<ModelTexture>> {
    Some(std::sync::Arc::new(ModelTexture::rgba8(
        label.to_string(),
        2,
        2,
        vec![9, 9, 9, 255, 9, 9, 9, 255, 9, 9, 9, 255, 9, 9, 9, 255],
        None,
    )))
}

fn rgba(texture: &ModelTexture) -> &[u8] {
    match &texture.texels {
        Texels::Rgba8(bytes) => bytes,
        Texels::Chain(_)
        | Texels::Authored(_)
        | Texels::Blocks { .. }
        | Texels::Uploaded { .. } => {
            panic!("apply never produces a block-compressed, chained or uploaded texture")
        }
    }
}

/// The ordinary case: four slots named the way a race hull's own model
/// authors them, all four replaced.
#[test]
fn all_four_named_slots_are_replaced() {
    let mut hull = Model::none("test hull");
    hull.textures = vec![
        texture("texture1.tga"),
        texture("texture2.tga"),
        texture("texture3.tga"),
        texture("texture4.tga"),
    ];
    let skin = skin();

    let applied = apply(&mut hull, &skin, "skin.dat");
    assert_eq!(applied, 4);
    for (index, slot) in hull.textures.iter().enumerate() {
        let texture = slot.as_ref().expect("still Some after replacement");
        assert_eq!(texture.width, skin.blocks[index].width as u32);
        assert_eq!(texture.height, skin.blocks[index].height as u32);
        // Block n's first pixel is palette entry 0, [n, n, n, 255].
        assert_eq!(
            &rgba(texture)[..4],
            &[index as u8, index as u8, index as u8, 255]
        );
    }
}

/// The match is on the last path component, case-insensitively - the same
/// rule `ship-skin.md` traces `Skin_ApplyToModel` using, and the one real
/// models exercise: the table spells `\TEXTURE1.TGA` and shipped hulls spell
/// `texture1.tga`.
#[test]
fn the_match_is_case_insensitive_on_the_slot_name() {
    let mut hull = Model::none("test hull");
    hull.textures = vec![texture("TEXTURE1.TGA")];
    let applied = apply(&mut hull, &skin(), "skin.dat");
    assert_eq!(applied, 1);
}

/// The front-end preview model is the real case this covers: it names only
/// `texture1`..`texture3`, so block 4 is never uploaded anywhere and that is
/// not an error - it is what the disc's own data does.
#[test]
fn an_unmatched_slot_and_a_model_with_no_fourth_slot_are_both_left_alone() {
    let mut hull = Model::none("preview hull");
    hull.textures = vec![
        texture("texture1.tga"),
        texture("texture2.tga"),
        texture("texture3.tga"),
        None,
        texture("normalmap.tga"),
    ];
    let applied = apply(&mut hull, &skin(), "skin.dat");
    assert_eq!(applied, 3);
    assert!(hull.textures[3].is_none());
    assert_eq!(hull.textures[4].as_ref().unwrap().label, "normalmap.tga");
    assert_eq!(
        rgba(hull.textures[4].as_ref().unwrap()),
        [9, 9, 9, 255].repeat(4).as_slice()
    );
}

/// A hull with no `\TEXTUREn.TGA`-named slots at all - a skin handed to the
/// wrong model - replaces nothing rather than guessing at a slot.
#[test]
fn a_hull_with_no_matching_slots_is_left_untouched() {
    let mut hull = Model::none("unrelated hull");
    hull.textures = vec![texture("something_else.tga")];
    let applied = apply(&mut hull, &skin(), "skin.dat");
    assert_eq!(applied, 0);
    assert_eq!(
        hull.textures[0].as_ref().unwrap().label,
        "something_else.tga"
    );
}

/// The three skin file names the PS2 applier knows, and the sibling each one
/// builds - read off `Skin_SwapAtlasSibling`'s string table.
#[test]
fn each_ps2_skin_name_builds_its_own_sibling() {
    let atlas = r"Data\Ships\Alpha\Textures\ALL_Textures.tga";
    assert_eq!(
        ps2_atlas_sibling(atlas, r"Data\Ships\Alpha\ship_alt.dat").as_deref(),
        Some(r"Data\Ships\Alpha\Textures\livery.mip")
    );
    assert_eq!(
        ps2_atlas_sibling(atlas, r"Data\Ships\Alpha\SHIP_ELIMINATOR.DAT").as_deref(),
        Some(r"Data\Ships\Alpha\Textures\ALL_Textures_eliminator.mip")
    );
    assert_eq!(
        ps2_atlas_sibling(atlas, "ship.dat").as_deref(),
        Some(r"Data\Ships\Alpha\Textures\ALL_Textures2.mip")
    );
    assert_eq!(
        ps2_atlas_sibling(atlas, r"Data\Ships\Alpha\other.dat"),
        None
    );
}

/// Both atlas spellings are the atlas, in any case; nothing else is.
#[test]
fn both_atlas_spellings_match_case_insensitively() {
    assert!(is_ps2_atlas("ALL_Textures.tga"));
    assert!(is_ps2_atlas("all_textures.tga"));
    assert!(is_ps2_atlas("Textures_All.tga"));
    assert!(!is_ps2_atlas("texture1.tga"));
    assert!(!is_ps2_atlas("Lights_GLOW.tga"));
}

/// Only the atlas slot is replaced, and only by a same-sized picture.
#[test]
fn the_atlas_slot_alone_is_replaced_and_only_at_its_own_size() {
    let mut hull = Model::none("test hull");
    hull.textures = vec![
        texture("Lights_GLOW.tga"),
        texture("ALL_Textures.tga"),
        None,
    ];
    let painted = [1u8; 16];
    assert_eq!(apply_ps2_atlas(&mut hull, 4, 1, &painted), 0);
    assert_eq!(apply_ps2_atlas(&mut hull, 2, 2, &painted), 1);
    assert_eq!(rgba(hull.textures[0].as_ref().unwrap())[0], 9);
    let atlas = hull.textures[1].as_ref().unwrap();
    assert_eq!(atlas.label, "ALL_Textures.tga");
    assert_eq!(rgba(atlas), painted);
}

/// A pack's picture lands in a slot of the disc's size or a whole multiple of it, and nowhere else.
#[test]
fn a_replaced_sibling_lands_in_slots_of_the_disc_size_or_a_multiple() {
    let image = oag_texture::replacer::Image {
        width: 4,
        height: 4,
        rgba: vec![7u8; 64],
    };
    let mut hull = Model::none("test hull");
    hull.textures = vec![texture("ALL_Textures.tga"), texture("Lights_GLOW.tga")];
    assert_eq!(apply_ps2_atlas_replaced(&mut hull, (3, 3), &image), 0);
    assert_eq!(apply_ps2_atlas_replaced(&mut hull, (2, 2), &image), 1);
    let atlas = hull.textures[0].as_ref().unwrap();
    assert_eq!((atlas.width, atlas.height), (4, 4));
    assert_eq!(rgba(atlas), vec![7u8; 64]);
    assert_eq!(rgba(hull.textures[1].as_ref().unwrap())[0], 9);
    assert_eq!(apply_ps2_atlas_replaced(&mut hull, (2, 2), &image), 1);
}

/// A pack that has one 512x512 picture for the first block of `blob`, keyed as the real pack
/// keys it: the file's texels with each byte's nibbles swapped, swizzled, under the block's
/// own palette.
fn pack_for(blob: &[u8]) -> std::sync::Arc<oag_texture::replacer::Replacements> {
    struct One(Vec<u8>);
    impl oag_texture::replacer::Files for One {
        fn read(&self, name: &str) -> Option<Vec<u8>> {
            (name == "skin.png").then(|| self.0.clone())
        }
    }
    let at = ship_skin::HEADER_LEN;
    let palette = &blob[at..at + ship_skin::PALETTE_LEN];
    let swapped: Vec<u8> = blob[at + ship_skin::PALETTE_LEN..at + ship_skin::BLOCK_STRIDE]
        .iter()
        .map(|byte| byte.rotate_left(4))
        .collect();
    let key = oag_texture::replacement::Stored::from_vex((128, 128), 4, 1, 0, palette, &swapped)
        .replacement()
        .and_then(|r| r.key)
        .expect("a 128x128 block holds its own palette window");
    let ini = format!(
        "[options]\nversion = 1\nhash = xxh64\nignoreAddress = true\n[games]\nUCES00465 = \
         textures.ini\n[hashes]\n00000000{:08x}{:08x} = skin.png\n",
        key.dim_clut, key.data
    );
    let png = oag_texture::png::encode_rgba(512, 512, &vec![7u8; 512 * 512 * 4]);
    std::sync::Arc::new(
        oag_texture::replacer::Replacements::new("test", &ini, Box::new(One(png)))
            .expect("a well-formed pack"),
    )
}

/// A skin file whose texels differ left from right, so a key made from the wrong order misses.
fn blob() -> Vec<u8> {
    let mut blob = vec![0u8; ship_skin::FILE_LEN];
    for (at, byte) in blob.iter_mut().enumerate().skip(ship_skin::HEADER_LEN) {
        *byte = (at % 251) as u8;
    }
    blob
}

/// A hull as a race builds it under a pack that drew `texture1.tga` four times over: a 512
/// wide chain whose level-selection code includes the two levels that scale added.
fn pack_drawn_hull() -> Model {
    let mut slot = ModelTexture::chain(
        "texture1.tga".into(),
        512,
        512,
        (0..7)
            .map(|level| vec![9; ((512 >> level) * (512 >> level) * 4) as usize])
            .collect(),
    );
    slot.lod_code = 66.0;
    let mut hull = Model::none("test hull");
    hull.textures = vec![Some(std::sync::Arc::new(slot))];
    hull.vertices = vec![bytemuck::Zeroable::zeroed()];
    hull.indices = vec![0];
    hull.draws = vec![crate::mesh::DrawCall {
        look: Default::default(),
        range: 0..1,
        texture: Some(0),
        writes_depth: true,
        moving: false,
        blend: None,
        blend_state: None,
        depth_point: None,
        layer: oag_vex::vex::LAYER_DEFAULT,
        culled: false,
        bounds: crate::mesh::Bounds {
            centre: [0.0; 3],
            radius: 1.0,
        },
        node: None,
        chunk: None,
        alpha_test_ref: None,
    }];
    hull
}

/// With a pack on, a skin's block draws the pack's picture, in the form the slot took and with
/// the level code its width calls for.
#[test]
fn a_pack_that_keys_a_skin_block_draws_in_its_place() {
    let blob = blob();
    let skin = ship_skin::parse(&blob).expect("parses");
    oag_texture::replacer::install(vec![pack_for(&blob)]);
    let mut hull = pack_drawn_hull();
    let applied = apply(&mut hull, &skin, "skin.dat");
    oag_texture::replacer::install(Vec::new());
    assert_eq!(applied, 1);
    let slot = hull.textures[0].as_ref().unwrap();
    assert_eq!((slot.width, slot.height), (512, 512));
    assert!(matches!(&slot.texels, Texels::Chain(levels) if levels[0][0] == 7));
    assert_eq!(hull.vertices[0].texcoord2[1], 66.0);
}

/// With no pack, the 128 wide block takes back the two levels the wider picture's code added,
/// on the vertices that carry it.
#[test]
fn a_skin_block_in_a_wider_slot_takes_the_codes_of_its_own_width() {
    let skin = ship_skin::parse(&blob()).expect("parses");
    let mut hull = pack_drawn_hull();
    assert_eq!(apply(&mut hull, &skin, "skin.dat"), 1);
    assert_eq!(hull.textures[0].as_ref().unwrap().width, 128);
    assert_eq!(hull.vertices[0].texcoord2[1], 64.0);
}
