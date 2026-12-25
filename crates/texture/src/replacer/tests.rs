use std::collections::HashMap;

use super::*;
use crate::png::encode_rgba;

struct Memory(HashMap<String, Vec<u8>>);

impl Files for Memory {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.get(name).cloned()
    }
}

const PALETTE: [u8; 1024] = [7; 1024];
const TEXELS: [u8; 256] = [3; 256];

fn stored<'a>(palette: &'a [u8], texels: &'a [u8]) -> Stored<'a> {
    Stored {
        width: 16,
        height: 16,
        bits_per_pixel: 8,
        mip_levels: 1,
        swizzled: false,
        palette,
        texels,
        pad_level0: true,
    }
}

fn files(names: &[&str]) -> Box<dyn Files> {
    // A 2x2 picture of one grey per file, so which file was read shows in the pixels.
    Box::new(Memory(
        names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let grey = 40 * (i as u8 + 1);
                let rgba: Vec<u8> = (0..4).flat_map(|_| [grey, grey, grey, 255]).collect();
                ((*name).to_string(), encode_rgba(2, 2, &rgba))
            })
            .collect(),
    ))
}

fn ini(lines: &[String]) -> String {
    format!(
        "[options]\nhash = xxh64\nignoreAddress = true\n[games]\nUCES00465 = textures.ini\n[hashes]\n{}\n",
        lines.join("\n")
    )
}

#[test]
fn a_full_key_finds_its_png_and_the_picture_is_read_once_it_is_asked_for() {
    let texture = stored(&PALETTE, &TEXELS);
    let key = texture.replacement().unwrap().key.unwrap();
    let pack =
        Replacements::new("t", &ini(&[format!("{key} = a.png")]), files(&["a.png"])).unwrap();
    assert_eq!(pack.replaced(), 0);
    let image = pack.find(&texture).expect("the key names a.png");
    assert_eq!((image.width, image.height), (2, 2));
    assert_eq!(&image.rgba[..4], &[40, 40, 40, 255]);
    assert_eq!(pack.replaced(), 1);
}

#[test]
fn lookup_runs_full_key_then_cache_key_then_data_alone_like_ppsspp() {
    let texture = stored(&PALETTE, &TEXELS);
    let found = texture.replacement().unwrap();
    let key = found.key.unwrap();
    let full = format!("{key}");
    let cache_only = format!("{:016x}", u64::from(key.dim_clut));
    let data_only = format!("{:016x}{:08x}", 0, found.data);
    let grey = |lines: &[&String]| {
        let lines: Vec<String> = lines
            .iter()
            .zip(["a.png", "b.png", "c.png"])
            .map(|(k, v)| format!("{k} = {v}"))
            .collect();
        let pack =
            Replacements::new("t", &ini(&lines), files(&["a.png", "b.png", "c.png"])).unwrap();
        pack.find(&texture).map(|image| image.rgba[0])
    };
    assert_eq!(grey(&[&full, &cache_only, &data_only]), Some(40));
    assert_eq!(
        grey(&[&cache_only, &data_only]),
        Some(40),
        "a.png is the first line left"
    );
    assert_eq!(grey(&[&data_only]), Some(40));
    assert_eq!(grey(&[]), None);
}

#[test]
fn a_blank_line_leaves_the_texture_alone_even_when_a_later_line_would_match() {
    let texture = stored(&PALETTE, &TEXELS);
    let found = texture.replacement().unwrap();
    let key = found.key.unwrap();
    let pack = Replacements::new(
        "t",
        &ini(&[
            format!("{key} ="),
            format!("{:016x}{:08x} = a.png", 0, found.data),
        ]),
        files(&["a.png"]),
    )
    .unwrap();
    assert!(pack.find(&texture).is_none());
}

#[test]
fn a_texture_whose_palette_hash_reads_the_heap_is_found_by_data_hash_alone() {
    // 4-bit, 64 palette bytes and 256 texel bytes: under the 1,024-byte palette window.
    let palette = [9u8; 64];
    let texels = [5u8; 256];
    let texture = Stored {
        bits_per_pixel: 4,
        ..stored(&palette, &texels)
    };
    let found = texture.replacement().unwrap();
    assert!(found.key.is_none());
    let by_data = format!("{:016x}{:08x} = a.png", 0, found.data);
    let by_cache = format!("{:016x}{:08x} = a.png", found.dim, found.data);
    let pack =
        |line: &str| Replacements::new("t", &ini(&[line.to_string()]), files(&["a.png"])).unwrap();
    assert!(pack(&by_data).find(&texture).is_some());
    assert!(
        pack(&by_cache).find(&texture).is_none(),
        "no cache key can name it"
    );
}

#[test]
fn a_png_the_pack_does_not_ship_replaces_nothing() {
    let texture = stored(&PALETTE, &TEXELS);
    let key = texture.replacement().unwrap().key.unwrap();
    let pack = Replacements::new("t", &ini(&[format!("{key} = gone.png")]), files(&[])).unwrap();
    assert!(pack.find(&texture).is_none());
    assert_eq!(pack.replaced(), 0);
}

#[test]
fn a_pack_that_hashes_another_way_is_refused_by_name() {
    let none = || files(&[]);
    let text =
        |options: &str, tail: &str| format!("[options]\n{options}\n[games]\n[hashes]\n{tail}");
    assert_eq!(
        Replacements::new("t", &text("hash = quick\nignoreAddress = true", ""), none())
            .unwrap_err(),
        Refused::Hash("quick".to_string())
    );
    assert_eq!(
        Replacements::new("t", &text("ignoreAddress = true", ""), none()).unwrap_err(),
        Refused::Hash("quick".to_string()),
        "no hash line is PPSSPP's quick hash"
    );
    assert_eq!(
        Replacements::new("t", &text("hash = xxh64", ""), none()).unwrap_err(),
        Refused::Address
    );
    assert_eq!(
        Replacements::new(
            "t",
            &text("hash = xxh64\nignoreAddress = true", "[hashranges]\n1 = 2"),
            none()
        )
        .unwrap_err(),
        Refused::Section("hashranges".to_string())
    );
}

#[test]
fn a_pack_serves_the_serials_it_names_in_either_spelling() {
    let pack = Replacements::new("t", &ini(&[]), files(&[])).unwrap();
    assert!(pack.serves("UCES00465") && pack.serves("UCES-00465") && pack.serves("uces-00465"));
    assert!(!pack.serves("UCUS-98712"));
}

#[test]
fn the_active_pack_is_what_find_asks_and_none_asks_nobody() {
    let texture = stored(&PALETTE, &TEXELS);
    let key = texture.replacement().unwrap().key.unwrap();
    let pack = Arc::new(
        Replacements::new("t", &ini(&[format!("{key} = a.png")]), files(&["a.png"])).unwrap(),
    );
    install(vec![pack]);
    assert!(find(&texture).is_some());
    install(Vec::new());
    assert!(find(&texture).is_none());
    assert!(active().is_none());
}

#[test]
fn a_zim_picture_is_read_like_a_png_and_a_corrupt_one_is_left_alone() {
    let texture = stored(&PALETTE, &TEXELS);
    let key = texture.replacement().unwrap().key.unwrap();
    // 1x2 RGBA8888, raw: opaque red over opaque blue.
    let mut zim = b"ZIMG".to_vec();
    for word in [1u32, 2, 0] {
        zim.extend_from_slice(&word.to_le_bytes());
    }
    zim.extend_from_slice(&[255, 0, 0, 255, 0, 0, 255, 255]);
    let files = || -> Box<dyn Files> {
        Box::new(Memory(HashMap::from([
            ("a.zim".to_string(), zim.clone()),
            ("bad.zim".to_string(), b"ZIMGnope".to_vec()),
        ])))
    };
    let pack = Replacements::new("t", &ini(&[format!("{key} = a.zim")]), files()).unwrap();
    let image = pack.find(&texture).expect("a.zim decodes");
    assert_eq!((image.width, image.height), (1, 2));
    assert_eq!(image.rgba, [255, 0, 0, 255, 0, 0, 255, 255]);
    let pack = Replacements::new("t", &ini(&[format!("{key} = bad.zim")]), files()).unwrap();
    assert!(pack.find(&texture).is_none());
}

#[test]
fn every_png_colour_type_expands_to_the_same_rgba_it_names() {
    let encode = |colour: ::png::ColorType, pixels: &[u8]| {
        let mut out = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut out, 2, 1);
        encoder.set_color(colour);
        encoder.set_depth(::png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(pixels).unwrap();
        writer.finish().unwrap();
        out
    };
    let cases: [(::png::ColorType, &[u8], [u8; 8]); 4] = [
        (
            ::png::ColorType::Rgba,
            &[1, 2, 3, 4, 5, 6, 7, 8],
            [1, 2, 3, 4, 5, 6, 7, 8],
        ),
        (
            ::png::ColorType::Rgb,
            &[1, 2, 3, 5, 6, 7],
            [1, 2, 3, 255, 5, 6, 7, 255],
        ),
        (
            ::png::ColorType::GrayscaleAlpha,
            &[9, 4, 6, 8],
            [9, 9, 9, 4, 6, 6, 6, 8],
        ),
        (
            ::png::ColorType::Grayscale,
            &[9, 6],
            [9, 9, 9, 255, 6, 6, 6, 255],
        ),
    ];
    for (colour, pixels, want) in cases {
        let image = decode_png(&encode(colour, pixels)).expect("a valid PNG decodes");
        assert_eq!((image.width, image.height), (2, 1), "{colour:?}");
        assert_eq!(image.rgba, want, "{colour:?}");
    }
}

/// A PCSX2 picture's alpha is the GS's (128 opaque); the engine reads 0-255.
#[test]
fn a_pcsx2_picture_alpha_is_doubled() {
    let blob = crate::ps2_texture::tests::blob(64, 64, 8, 32, 32);
    let name = format!("{}.png", crate::replacement_pcsx2::name(&blob).unwrap());
    let rgba: Vec<u8> = (0..4).flat_map(|_| [10, 20, 30, 128]).collect();
    let files = Box::new(Memory(HashMap::from([(
        name.clone(),
        encode_rgba(2, 2, &rgba),
    )])));
    let pack = Replacements::pcsx2("t", "SCES-54748", [name], files);
    let image = pack.find_ps2(&blob).expect("the pack names the blob");
    assert_eq!(&image.rgba[..4], &[10, 20, 30, 255]);
}

#[test]
fn the_decoded_cache_never_holds_more_than_its_cap() {
    let image = |bytes: usize| {
        Some(Arc::new(Image {
            width: 1,
            height: 1,
            rgba: vec![0; bytes],
        }))
    };
    let mut cache = Cache::default();
    cache.hold("oversize", image(CACHE_CAP + 4));
    assert_eq!(cache.bytes, 0, "a picture past the cap is not kept");
    for name in ["a", "b", "c"] {
        cache.hold(name, image(CACHE_CAP / 2));
        assert!(cache.bytes <= CACHE_CAP, "{}", cache.bytes);
    }
    assert_eq!(
        cache.bytes,
        CACHE_CAP / 2,
        "the third picture dropped the first two"
    );
}

#[test]
fn the_first_pack_with_a_picture_wins_and_the_next_is_asked_for_what_it_lacks() {
    let shared = stored(&PALETTE, &TEXELS);
    let second = stored(&PALETTE, &[9; 256]);
    let blank = stored(&PALETTE, &[11; 256]);
    let unshipped = stored(&PALETTE, &[13; 256]);
    let key = |texture: &Stored| texture.replacement().unwrap().key.unwrap();
    let pack = |name: &str, lines: &[String], pictures: &[&str]| {
        Arc::new(Replacements::new(name, &ini(lines), files(pictures)).unwrap())
    };
    let first = pack(
        "first",
        &[
            format!("{} = a.png", key(&shared)),
            format!("{} =", key(&blank)),
            format!("{} = gone.png", key(&unshipped)),
        ],
        &["a.png"],
    );
    // Grey 80: the second file the helper draws.
    let next = pack(
        "next",
        &[
            format!("{} = b.png", key(&shared)),
            format!("{} = b.png", key(&second)),
            format!("{} = b.png", key(&blank)),
            format!("{} = b.png", key(&unshipped)),
        ],
        &["a.png", "b.png"],
    );
    let stack = Stack {
        packs: vec![first, next],
    };
    let grey = |texture: &Stored| {
        stack
            .find(&Picture::unnamed(), texture)
            .map(|image| image.rgba[0])
    };
    assert_eq!(grey(&shared), Some(40), "the first pack wins");
    assert_eq!(grey(&second), Some(80), "a key only the next pack has");
    assert_eq!(grey(&blank), Some(80), "a blank line has no picture");
    assert_eq!(grey(&unshipped), Some(80), "nor does a file the pack lacks");
    assert_eq!(grey(&stored(&PALETTE, &[1; 256])), None);
}

fn named(lines: &[(&str, &str)]) -> Names {
    let mut names = Names::default();
    for (name, file) in lines {
        names.add(named::Written::parse(name).expect("a name"), file);
    }
    names
}

/// Mod order holds whichever kind of table a mod has, and inside one mod the name beats the key.
#[test]
fn the_higher_mod_wins_by_name_or_key_and_inside_one_mod_the_name_does() {
    let texture = stored(&PALETTE, &TEXELS);
    let key = texture.replacement().unwrap().key.unwrap();
    let line = [format!("{key} = a.png")];
    // Grey 40 is `a.png`, grey 80 `b.png`.
    let ini_pack = || Replacements::new("ini", &ini(&line), files(&["a.png", "b.png"])).unwrap();
    let names = || named(&[("data/x", "b.png")]);
    let toml_pack = || Replacements::by_name("toml", names(), files(&["a.png", "b.png"]));
    let picture = Picture::path("data/x.mip");
    let grey = |packs: Vec<Replacements>| {
        let stack = Stack {
            packs: packs.into_iter().map(Arc::new).collect(),
        };
        stack.find(&picture, &texture).map(|image| image.rgba[0])
    };
    assert_eq!(grey(vec![ini_pack(), toml_pack()]), Some(40));
    assert_eq!(grey(vec![toml_pack(), ini_pack()]), Some(80));
    let mut both = ini_pack();
    both.add_names(names());
    assert_eq!(grey(vec![both]), Some(80));
}

#[test]
fn a_named_picture_past_the_limit_or_missing_is_left_to_the_next_table() {
    let wide = encode_rgba(
        MAX_NAMED_SIDE + 1,
        1,
        &vec![9; (MAX_NAMED_SIDE as usize + 1) * 4],
    );
    let files = Box::new(Memory(HashMap::from([("wide.png".to_string(), wide)])));
    let pack = Replacements::by_name(
        "toml",
        named(&[("data/x", "wide.png"), ("data/y", "gone.png")]),
        files,
    );
    assert!(pack.find_named(&Picture::path("data/x.mip")).is_none());
    assert!(pack.find_named(&Picture::path("data/y.mip")).is_none());
    assert_eq!(pack.replaced(), 0);
}
