//! Assembles the vertex shader with devkitPro's `picasso` and draws the programs' icon.

use resvg::{tiny_skia, usvg};

fn main() {
    let devkitpro = std::env::var("DEVKITPRO").unwrap_or_default();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=shaders/circuit.v.pica");
    let status = std::process::Command::new(format!("{devkitpro}/tools/bin/picasso"))
        .arg("-o")
        .arg(out.join("circuit.shbin"))
        .arg("shaders/circuit.v.pica")
        .status()
        .expect("picasso runs (set DEVKITPRO)");
    assert!(status.success(), "picasso failed");
    link_without_libsysbase(&out);
    draw_icon(&maps_folder(&out));
}

/// Where `build.sh` wants the programs' side files; `OUT_DIR` without it.
fn maps_folder(out: &std::path::Path) -> std::path::PathBuf {
    println!("cargo:rerun-if-env-changed=OAG_N3DS_MAPS");
    std::env::var("OAG_N3DS_MAPS").map_or(out.to_path_buf(), Into::into)
}

/// The 48x48 `icon.png` of the `.smdh`: the project's own icon, the bolder 16 pixel drawing,
/// on an opaque dark ground because the `.smdh` stores no transparency.
fn draw_icon(folder: &std::path::Path) {
    const SOURCE: &str = "../../../assets/icons/16x16.svg";
    const SIDE: u32 = 48;
    println!("cargo:rerun-if-changed={SOURCE}");
    let svg = std::fs::read(SOURCE).expect("the icon's drawing");
    let tree = usvg::Tree::from_data(&svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .expect("the drawing parses");
    let mut picture = tiny_skia::Pixmap::new(SIDE, SIDE).expect("a picture");
    picture.fill(tiny_skia::Color::from_rgba8(0x10, 0x14, 0x1c, 0xff));
    let scale = tiny_skia::Transform::from_scale(
        SIDE as f32 / tree.size().width(),
        SIDE as f32 / tree.size().height(),
    );
    resvg::render(&tree, scale, &mut picture.as_mut());
    let png = oag_texture::png::encode_rgba(SIDE, SIDE, picture.data());
    std::fs::write(folder.join("icon.png"), png).expect("the icon is written");
}

/// Keeps devkitARM's `libsysbase` out of the link, `n3ds-sys` standing in for it, and writes
/// each program's link map for `check-link.sh`.
fn link_without_libsysbase(out: &std::path::Path) {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rerun-if-changed=nosysbase.specs");
    println!("cargo:rustc-link-arg-bins=-specs={manifest}/nosysbase.specs");
    let maps = maps_folder(out);
    for bin in ["race", "soundtest", "hello", "sim", "circuit"] {
        println!(
            "cargo:rustc-link-arg-bin={bin}=-Wl,-Map={}/{bin}.map",
            maps.display()
        );
    }
}
