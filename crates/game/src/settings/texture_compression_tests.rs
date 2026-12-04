//! `graphics.texture_compression` in the settings file: default and what a file keeps.

use super::tests::load_text;
use oag_display::display::TextureCompression;

/// A file written without the key reads `auto` and is written back saying so.
#[test]
fn a_file_without_texture_compression_is_auto_and_says_so_on_write_back() {
    let (loaded, after) = load_text("[graphics]\nanisotropy = \"4x\"\n");
    assert_eq!(
        loaded.graphics.texture_compression,
        TextureCompression::Auto
    );
    assert!(
        after.contains("texture_compression = \"auto\""),
        "written back: {after}"
    );
}

/// A player's own `original` or `astc` is not turned into the default.
#[test]
fn every_written_texture_compression_is_kept() {
    for compression in TextureCompression::ALL {
        let (loaded, after) = load_text(&format!(
            "[graphics]\ntexture_compression = \"{compression}\"\n"
        ));
        assert_eq!(loaded.graphics.texture_compression, compression);
        assert!(
            after.contains(&format!("texture_compression = \"{compression}\"")),
            "written back: {after}"
        );
    }
}
