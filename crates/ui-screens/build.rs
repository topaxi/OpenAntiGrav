//! Draws the launcher's vector icons for `shell::launcher::baked`, with the launcher's own
//! documents and `oag-hud`'s own rasteriser.

use std::fmt::Write as _;

#[path = "src/shell/launcher/icons.rs"]
#[allow(dead_code)]
mod icons;
#[path = "src/shell/launcher/lettering.rs"]
#[allow(dead_code)]
mod lettering;
#[path = "../hud/src/svg/raster.rs"]
mod raster;

/// The disc's sheet key (`cards::DISC_KEY`).
const DISC_KEY: &str = "card:disc";

fn main() {
    for path in [
        "build.rs",
        "src/shell/launcher/icons.rs",
        "src/shell/launcher/lettering.rs",
        "src/shell/launcher/route/unbounded.txt",
        "../hud/src/svg/raster.rs",
        "../../assets/ui/launcher-disc.svg",
        "../../assets/ui/save/icon.svg",
    ] {
        println!("cargo::rerun-if-changed={path}");
    }
    let face = lettering::parse(lettering::TEXT);
    let mut table = String::from("static ICONS: &[(&str, u32, u32, &[u8])] = &[\n");
    for pixels in icons::BAKED {
        let side = icons::disc_side(pixels);
        let disc = (
            DISC_KEY.to_string(),
            side,
            side,
            icons::DISC_SVG.to_string(),
        );
        let primitives = icons::primitives(pixels)
            .into_iter()
            .map(|(key, side, svg)| (key, side, side, svg));
        let letters = lettering::letters(&face, pixels);
        for (key, width, height, svg) in primitives.chain(letters).chain([disc]) {
            let tree = raster::tree(svg.as_bytes()).expect("the launcher's own icon parses");
            let rgba = raster::raster(&tree, width, height).expect("a size");
            let runs = runs(rgba.as_chunks::<4>().0.iter().map(|texel| texel[3]));
            writeln!(table, "    ({key:?}, {width}, {height}, &{runs:?}),").expect("a string");
        }
    }
    table.push_str("];\n");
    let out = std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR");
    let out = std::path::Path::new(&out);
    std::fs::write(out.join("launcher_icons.rs"), table).expect("writes the table");
    std::fs::write(out.join("save_icon.rs"), save_icon()).expect("writes the icon");
}

/// The save notice's own drawing, at the size the originals' stick is.
fn save_icon() -> String {
    const SIDE: u32 = 64;
    let svg = include_str!("../../assets/ui/save/icon.svg");
    let tree = raster::tree(svg.as_bytes()).expect("our own icon parses");
    let rgba = raster::raster(&tree, SIDE, SIDE).expect("a size");
    format!(
        "const OWN_SIDE: u32 = {SIDE};\nstatic OWN_RGBA: &[u8] = &{rgba:?};\n"
    )
}

/// `coverage` as pairs of a length and the value it repeats: nearly all of it is solid or clear.
fn runs(coverage: impl Iterator<Item = u8>) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for value in coverage {
        match out.as_mut_slice() {
            [.., length, last] if *last == value && *length < u8::MAX => *length += 1,
            _ => out.extend([1, value]),
        }
    }
    out
}
