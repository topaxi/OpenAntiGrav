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
#[path = "src/licences/records.rs"]
#[allow(dead_code)]
mod records;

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
        "src/licences/records.rs",
        "../../assets/ui/licences-psp.toml",
        "../../assets/ui/licences-3ds.toml",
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
    for port in ["psp", "3ds"] {
        let name = format!("licences-{port}");
        let path = format!("../../assets/ui/{name}.toml");
        let text = std::fs::read_to_string(&path).expect("the port's licence list");
        std::fs::write(out.join(format!("{name}.bin")), licences(&text)).expect("writes the list");
    }
}

/// One port's licence list as the records `oag_ui_screens::licences` reads: the targets, the
/// project and the components as one list, and the texts by key.
fn licences(text: &str) -> Vec<u8> {
    let table: toml::Table = toml::from_str(text).expect("the licence list parses");
    let strings = |value: Option<&toml::Value>| -> Vec<String> {
        value
            .and_then(toml::Value::as_array)
            .map_or_else(Vec::new, |values| {
                (values.iter())
                    .map(|v| v.as_str().expect("a string").to_owned())
                    .collect()
            })
    };
    let mut out = records::Write::default();
    let targets = strings(table.get("targets"));
    out.strings(targets.iter().map(String::as_str));
    let project = table.get("project").expect("[project]");
    let components = table["component"].as_array().expect("[[component]]");
    out.count(1 + components.len());
    for entry in std::iter::once(project).chain(components) {
        let entry = entry.as_table().expect("a table");
        let string = |key: &str| entry.get(key).and_then(toml::Value::as_str).unwrap_or("");
        out.string(string("name"));
        out.string(string("version"));
        out.string(string("license"));
        for key in ["copyright", "source", "texts", "targets"] {
            if key == "source" {
                out.string(string(key));
            } else {
                out.strings(strings(entry.get(key)).iter().map(String::as_str));
            }
        }
        out.string(string("notice"));
    }
    let texts = table["text"].as_table().expect("[text]");
    out.count(texts.len());
    for (key, value) in texts {
        out.string(key);
        out.string(value.as_str().expect("a text"));
    }
    let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    std::io::Write::write_all(&mut packed, &out.0).expect("compresses");
    packed.finish().expect("compresses")
}

/// The save notice's own drawing, at the size the originals' stick is.
fn save_icon() -> String {
    const SIDE: u32 = 64;
    let svg = include_str!("../../assets/ui/save/icon.svg");
    let tree = raster::tree(svg.as_bytes()).expect("our own icon parses");
    let rgba = raster::raster(&tree, SIDE, SIDE).expect("a size");
    format!("const OWN_SIDE: u32 = {SIDE};\nstatic OWN_RGBA: &[u8] = &{rgba:?};\n")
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
