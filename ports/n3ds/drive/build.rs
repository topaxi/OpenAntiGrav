//! Hashes the sources of the crates a speed plan is learned by, so a saved plan of another
//! planner is learned again (`src/plans.rs`), and reads Pure's loading layout file into the
//! program (`src/loading.rs`).

use std::path::{Path, PathBuf};

const PURE_LAYOUT: &str = "../../../assets/fallback/Data/XML/LoadingScreen_Pure.toml";

fn optional<T: std::fmt::Debug>(value: Option<T>) -> String {
    value.map_or_else(|| "None".to_string(), |value| format!("Some({value:?})"))
}

/// The layout a race load of Pure's takes, as the `Frame` of `oag_ui_screens::loading::layout`.
fn bake_pure() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(PURE_LAYOUT);
    println!("cargo::rerun-if-changed={}", path.display());
    let text = std::fs::read_to_string(&path).expect("Pure's loading layout");
    let file = oag_hud::loading_layout::LoadingLayouts::parse(&text).expect("it parses");
    let [layout] = file.layouts.as_slice() else {
        panic!("{PURE_LAYOUT}: a console takes one layout, for every race");
    };
    assert!(
        layout.modes.is_empty() && layout.aspect.is_none(),
        "{PURE_LAYOUT}: a console takes one layout, for every race"
    );
    let images: String = layout
        .elements
        .iter()
        .filter(|element| element.draw == oag_hud::loading_layout::Draw::Image)
        .map(|element| {
            format!(
                "Image {{ asset: {:?}, at: {:?}, size: {:?}, uv: {}, colour: {} }},",
                element
                    .asset
                    .as_deref()
                    .expect("an image names its picture"),
                element.at,
                element.size,
                optional(element.uv),
                optional(element.colour.as_deref()),
            )
        })
        .collect();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let frame = format!(
        "const PURE: Frame<'static> = Frame {{ grid: {:?}, ground: {}, images: &[{images}] }};",
        layout.grid,
        optional(layout.ground.as_deref()),
    );
    std::fs::write(out.join("pure_loading.rs"), frame).expect("OUT_DIR is writable");
}

const PLANNER_CRATES: [&str; 12] = [
    "ai", "core", "formats", "gameplay", "physics", "pulse", "race", "raceplay", "tables", "title",
    "vex", "weapons",
];

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder)
        .expect("a source folder")
        .flatten()
    {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

fn main() {
    bake_pure();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../crates");
    let mut found = Vec::new();
    for name in PLANNER_CRATES {
        let folder = crates.join(name).join("src");
        println!("cargo::rerun-if-changed={}", folder.display());
        sources(&folder, &mut found);
    }
    found.sort();
    // FNV-1a; the name in the file and its length keep one file from passing as two.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for path in found {
        let name = path.strip_prefix(&crates).expect("under crates").display();
        let bytes = std::fs::read(&path).expect("a source file");
        for byte in format!("{name}\0{}\0", bytes.len()).bytes().chain(bytes) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    println!("cargo::rustc-env=OAG_PLANNER={hash:016x}");
}
