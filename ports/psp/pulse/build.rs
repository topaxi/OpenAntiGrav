//! Writes the 3DS race tick and view so that they build for the PSP, and the physics rows.
//!
//! `ports/n3ds/drive/src/lib.rs` and `app/src/view.rs` are used as they are, but for what
//! reaches `oag-pulse` and `oag-title`, which need files and threads: the three title values
//! are read from `oag_pulse::TITLE` here, and `field` (the eight-craft race) is left out.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.join("../../..").canonicalize().unwrap();
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let read = |path: &str| {
        let path = root.join(path);
        println!("cargo:rerun-if-changed={}", path.display());
        std::fs::read_to_string(&path).unwrap()
    };
    let drive_dir = root.join("ports/n3ds/drive/src");
    let replace = |text: String, from: &str, to: &str| {
        assert!(text.contains(from), "no `{from}` to replace");
        text.replace(from, to)
    };
    let code = |text: String| {
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with("//!")).collect();
        lines.join("\n")
    };

    let mut drive = code(read("ports/n3ds/drive/src/lib.rs"));
    drive = replace(drive, "pub mod field;\n", "");
    for module in ["pub mod replay;", "mod spline;"] {
        let name = module.split_whitespace().last().unwrap().trim_end_matches(';');
        let file = drive_dir.join(format!("{name}.rs"));
        println!("cargo:rerun-if-changed={}", file.display());
        let at = format!("#[path = \"{}\"]\n{module}\n", file.display());
        drive = replace(drive, &format!("{module}\n"), &at);
    }
    drive = replace(drive, "../../../../crates", &format!("{}/crates", root.display()));
    drive = replace(drive, "oag_pulse::TITLE", "crate::title::TITLE");
    drive = drive.replace("oag_title::", "crate::title::");
    std::fs::write(out.join("drive.rs"), drive).unwrap();

    let mut view = code(read("ports/n3ds/app/src/view.rs"));
    view = replace(view, "oag_title::", "crate::title::");
    // The 3DS's screen; the PSP's has the authored shape.
    view = replace(view, "(400.0 / 240.0)", "(480.0 / 272.0)");
    std::fs::write(out.join("view.rs"), view).unwrap();

    std::fs::write(out.join("title.rs"), title()).unwrap();

    let test = read("crates/physics/tests/determinism.rs");
    let start = test.find("const REFERENCE:").expect("the test has its rows");
    let end = start + test[start..].find("\n];").expect("the rows close") + "\n];".len();
    std::fs::write(out.join("reference.rs"), &test[start..end]).unwrap();
}

/// The values the tick and the view read of Pulse, under the names they read them by.
fn title() -> String {
    let title = oag_pulse::TITLE;
    let rig = title.race.look_back_rig;
    let destroyed = title.destroyed.value;
    let settle = match destroyed.settle {
        Some(s) => format!(
            "Some(Settle {{ after_secs: {:?}, speed_squared: {:?} }})",
            s.after_secs, s.speed_squared
        ),
        None => "None".into(),
    };
    format!(
        "pub const TITLE: Title = Title {{
    race: Race {{
        later_collider_wins_tie: Value {{ value: {:?} }},
        look_back_rig: look_back::LookBackRig {{
            rise: Value {{ value: {:?} }},
            speed_widen: Value {{ value: {:?} }},
            hides_hull_fx: Value {{ value: {:?} }},
            hides_absorb: Value {{ value: {:?} }},
        }},
    }},
    destroyed: Value {{
        value: Destroyed {{ explosion_secs: {:?}, dwell_secs: {:?}, settle: {settle} }},
    }},
}};\n",
        title.race.later_collider_wins_tie.value,
        rig.rise.value,
        rig.speed_widen.value,
        rig.hides_hull_fx.value,
        rig.hides_absorb.value,
        destroyed.explosion_secs,
        destroyed.dwell_secs,
    )
}
