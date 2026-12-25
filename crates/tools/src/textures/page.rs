//! The listing as a page: a small picture, the size and the line to copy.

use std::fmt::Write;

use super::{Listing, Section};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// The page listing `listing`, to be written beside its `thumbnails/` folder.
#[must_use]
pub fn write_page(listing: &Listing) -> String {
    let mut out = String::from(
        "<!doctype html><meta charset=\"utf-8\"><title>Pictures</title><style>\
         body{font:14px sans-serif;background:#222;color:#eee}\
         figure{display:inline-block;vertical-align:top;width:20em;margin:4px}\
         img{max-width:128px;max-height:128px;background:repeating-conic-gradient(#888 0 25%,#aaa 0 50%) 0 0/16px 16px}\
         code{user-select:all;overflow-wrap:anywhere}</style>\n",
    );
    let table = &listing.title;
    let _ = writeln!(
        out,
        "<p>These pictures are the game's. Keep this page on your machine.</p>\
         <p>Copy a line under <code>[{table}]</code> in <code>oag-textures.toml</code> and put \
         your PNG where it says. A PNG keeps the shape shown, at most {} a side.</p>",
        oag_texture::replacer::MAX_NAMED_SIDE
    );
    let mut section = None;
    for picture in &listing.pictures {
        if section != Some(picture.section) {
            section = Some(picture.section);
            let heading = match picture.section {
                Section::Model => "Drawn by 3D models (rows as the model reads them)",
                Section::Skin => "Ship paint",
                Section::Font => "Fonts (a whole multiple of the size)",
                Section::Other => {
                    "Menu, HUD and other pictures (the game does not read every one of them from \
                     a file yet, so a line may do nothing)"
                }
            };
            let _ = writeln!(out, "<h2>{heading}</h2>");
        }
        // The whole path in the file name, so two pictures of one leaf do not collide.
        let file: String = picture
            .line
            .split('@')
            .next()
            .unwrap_or_default()
            .trim_start_matches("data/")
            .trim_start_matches('#')
            .replace(['/', ':'], "-");
        let image = picture.thumbnail.as_ref().map_or_else(String::new, |name| {
            format!("<img loading=\"lazy\" src=\"{name}\" alt=\"\">")
        });
        let large = if picture.width.max(picture.height) > oag_texture::replacer::MAX_NAMED_SIDE {
            " (larger than a PNG may be: give a smaller one of the same shape)"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "<figure>{image}<figcaption>{} x {}{large}<br><code>\"{}\" = \"art/{}.png\"</code>\
             </figcaption></figure>",
            picture.width,
            picture.height,
            escape(&picture.line),
            escape(&file),
        );
    }
    out
}
