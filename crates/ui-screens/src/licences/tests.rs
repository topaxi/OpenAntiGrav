use super::*;
use oag_ui::menu::Skin;

fn skin() -> Skin {
    Skin::new(
        oag_pulse::FRONT_END.menu.unwrap(),
        oag_display::space::Space::PSP,
        12.0,
    )
}

fn labels() -> Labels {
    Labels {
        license: "LICENCE:".into(),
        source: "SOURCE:".into(),
        back: "BACK".into(),
    }
}

fn component(name: &str) -> &'static Component {
    (Document::embedded().components.iter())
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no component {name}"))
}

fn reader(name: &str) -> Reader {
    Reader::new(component(name), &labels(), &skin(), oag_ui::font::builtin())
}

fn press(button: Button) -> Input {
    let mut input = Input::new();
    input.inject_press(button);
    input
}

#[test]
fn every_component_has_its_texts_and_a_holder() {
    let desktop = Document::embedded();
    assert!(desktop.components.len() > 300);
    every_component_is_complete(desktop);
}

/// Each console port's list, which only its own build embeds: what a program under that
/// console's libraries must name.
#[test]
fn the_console_lists_are_complete_and_name_their_libraries() {
    for (label, text, libraries) in [
        (
            "psp",
            include_str!("../../../../assets/ui/licences-psp.toml"),
            &[
                "psp",
                "libunwind (LLVM)",
                "Unbounded",
                "compiler_builtins",
                "rustc-demangle",
            ][..],
        ),
        (
            "3ds",
            include_str!("../../../../assets/ui/licences-3ds.toml"),
            &[
                "ctru-rs",
                "libctru",
                "citro3d",
                "newlib",
                "devkitARM start-up code (crtls)",
                "GCC runtime (libgcc and start files)",
                "compiler_builtins",
                "rustc-demangle",
            ][..],
        ),
    ] {
        let document = Document::parse(text).unwrap_or_else(|e| panic!("{label}: {e}"));
        assert_eq!(document.targets, [label]);
        every_component_is_complete(&document);
        let shipped: Vec<&str> = (document.shipped(label).iter())
            .map(|c| c.name.as_str())
            .collect();
        for name in ["PromptFont", "Rust std library"].iter().chain(libraries) {
            assert!(shipped.contains(name), "{label}: no {name}");
        }
        assert!(!shipped.contains(&"wgpu"), "{label}: a desktop crate");
    }
}

fn every_component_is_complete(document: &Document) {
    for component in std::iter::once(&document.project).chain(&document.components) {
        let name = heading(component);
        assert!(!component.license.is_empty(), "{name}: no licence");
        assert!(!component.copyright.is_empty(), "{name}: no holder line");
        assert!(
            !component.texts.is_empty() || component.notice.is_some(),
            "{name}: nothing to read"
        );
        for id in &component.texts {
            assert!(document.text.contains_key(id), "{name}: no text {id}");
        }
        for target in &component.targets {
            assert!(document.targets.contains(target), "{name}: {target}");
        }
    }
}

/// What a console program reads is what the file says: every field and every text.
#[test]
fn a_ports_baked_records_read_as_its_file_does() {
    for (label, file, packed) in [
        (
            "psp",
            include_str!("../../../../assets/ui/licences-psp.toml"),
            &include_bytes!(concat!(env!("OUT_DIR"), "/licences-psp.bin"))[..],
        ),
        (
            "3ds",
            include_str!("../../../../assets/ui/licences-3ds.toml"),
            &include_bytes!(concat!(env!("OUT_DIR"), "/licences-3ds.bin"))[..],
        ),
    ] {
        let read = Document::parse(file).unwrap_or_else(|e| panic!("{label}: {e}"));
        let baked = Document::unpack(packed).unwrap_or_else(|| panic!("{label}: records"));
        assert_eq!(baked.targets, read.targets, "{label}");
        assert_eq!(baked.project, read.project, "{label}");
        assert_eq!(baked.components, read.components, "{label}");
        assert_eq!(baked.text, read.text, "{label}");
        assert!(baked.components.len() > 50, "{label}");
        assert!(packed.len() * 3 < file.len(), "{label}: {} B", packed.len());
    }
}

/// What each build carries follows its own features and `cfg`s, and the bundled art with it.
#[test]
fn each_build_lists_what_it_carries() {
    let document = Document::embedded();
    let names = |target: &str| -> Vec<&str> {
        (document.shipped(target).iter())
            .map(|c| c.name.as_str())
            .collect()
    };
    for target in &document.targets {
        let names = names(target);
        assert_eq!(names[0], "OpenAntiGrav", "{target}");
        for always in ["wgpu", "atrac9dec", "PromptFont", "Rust std library"] {
            assert!(names.contains(&always), "{target}: no {always}");
        }
    }
    assert!(names("linux").contains(&"wasmtime"));
    assert!(!names("web").contains(&"wasmtime"));
    assert!(!names("ios").contains(&"wasmtime"));
    assert!(names("web").contains(&"wasm-bindgen"));
    assert!(names("android").contains(&"libc++"));
    assert!(!names("linux").contains(&"libc++"));
}

#[test]
fn a_rows_id_reads_back_to_its_component() {
    let rows = rows();
    assert!(rows.len() > 150);
    assert_eq!(rows[0].label, "OpenAntiGrav");
    for row in &rows {
        let component = component_of(&row.id).unwrap();
        let named = component.name.chars().take(3).collect::<String>();
        assert!(
            row.label.starts_with(&named),
            "{} {}",
            row.label,
            component.name
        );
    }
    // No two rows read alike: a crate linked at two versions says which.
    let labels: std::collections::BTreeSet<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    let mut seen = std::collections::BTreeMap::new();
    for row in &rows {
        if let Some(first) = seen.insert(row.label.as_str(), component_of(&row.id).unwrap()) {
            panic!("{:?} reads for {} and {}", row.label, first.name, row.id);
        }
    }
    assert_eq!(labels.len(), rows.len());
    assert!(component_of(&rows.len().to_string()).is_none());
}

/// A component's whole licence text reaches the screen: every word of it is on some line.
#[test]
fn the_reader_carries_the_whole_text() {
    let reader = reader("atrac9dec");
    let all: Vec<String> = reader.lines.iter().map(|l| l.text.clone()).collect();
    let all = all.join(" ");
    let words: Vec<&str> = all.split_whitespace().collect();
    let document = Document::embedded();
    // The crate ships its own licence file, so that file is what is read, under its name.
    let [key] = component("atrac9dec").texts.as_slice() else {
        panic!("one file");
    };
    assert!(key.starts_with("LICENSE-LibAtrac9#"), "{key}");
    for word in document.text[key].split_whitespace() {
        assert!(words.contains(&word), "{word} is nowhere");
    }
    assert!(all.contains("LICENCE: MIT"));
    assert!((reader.lines.iter()).any(|l| l.heading && l.text == "LICENSE-LibAtrac9"));
}

#[test]
fn the_reader_scrolls_by_line_and_screen_and_stops_at_both_ends() {
    let mut reader = reader("ring");
    let visible = reader.layout.visible;
    assert!(visible > 3 && reader.len() > visible * 3, "{visible}");
    assert_eq!(reader.update(&mut press(Button::Up)), Outcome::Pending);
    assert_eq!(reader.top(), 0);
    reader.update(&mut press(Button::Down));
    assert_eq!(reader.top(), 1);
    reader.update(&mut press(Button::R));
    assert_eq!(reader.top(), visible);
    for _ in 0..reader.len() {
        reader.update(&mut press(Button::R));
    }
    assert_eq!(reader.top(), reader.len() - visible);
}

#[test]
fn the_wheel_and_a_drag_scroll_the_reader() {
    let mut reader = reader("ring");
    let wheel = Pointer {
        scroll: 1,
        ..Pointer::default()
    };
    reader.pointer(&wheel);
    assert_eq!(reader.top(), 3);
    let pitch = reader.layout.pitch;
    let down = Pointer {
        pressed: true,
        press_at: Some((100.0, 100.0)),
        ..Pointer::default()
    };
    reader.pointer(&down);
    let drag = Pointer {
        drag: (0.0, -pitch * 4.0),
        ..Pointer::default()
    };
    reader.pointer(&drag);
    reader.tick(1.0 / 60.0);
    assert_eq!(reader.top(), 7);
}

#[test]
fn back_leaves_by_the_pad_the_secondary_button_and_the_back_words() {
    let mut reader = reader("atrac9dec");
    assert_eq!(
        reader.update(&mut press(Button::Circle)),
        Outcome::Cancelled
    );
    let secondary = Pointer {
        back: true,
        ..Pointer::default()
    };
    assert_eq!(reader.pointer(&secondary), Outcome::Cancelled);
    let [x, y, width, height] = reader.layout.back;
    let click = Pointer {
        at: Some((x + width * 0.5, y + height * 0.5)),
        clicked: true,
        ..Pointer::default()
    };
    assert_eq!(reader.pointer(&click), Outcome::Cancelled);
    let elsewhere = Pointer {
        at: Some((x + width * 0.5, 40.0)),
        clicked: true,
        ..Pointer::default()
    };
    assert_eq!(reader.pointer(&elsewhere), Outcome::Pending);
}

#[test]
fn a_word_wider_than_the_screen_is_cut_to_fit() {
    let atlas = oag_ui::font::builtin();
    let long = "https://example.invalid/".repeat(8);
    let fitted = fit_words(atlas, &long, 1.0, 120.0, Pens::Advance);
    assert_eq!(fitted.replace(' ', ""), long);
    for word in fitted.split(' ') {
        assert!(font::run_width(atlas, word, 1.0, Pens::Advance) <= 120.0);
    }
}

/// KDE's protocol files are LGPL though the crate that compiles them says MIT.
#[test]
fn a_copyleft_protocol_file_marks_the_crate_that_compiles_it() {
    let plasma = component("wayland-protocols-plasma");
    assert_eq!(plasma.license, "MIT AND LGPL-2.1-or-later");
    // The list column says the whole of it, not a cut name.
    assert!(
        rows()
            .iter()
            .any(|row| row.values[0].label == "MIT + LGPL-2.1+")
    );
    let document = Document::embedded();
    assert!(
        (plasma.texts.iter())
            .any(|key| document.text[key].contains("GNU LESSER GENERAL PUBLIC LICENSE"))
    );
    // The sibling crate ships no LGPL file, so the standard text stands in.
    let misc = component("wayland-protocols-misc");
    assert!(misc.texts.iter().any(|key| key == "LGPL-2.1-or-later"));
    assert_eq!(plasma.targets, ["linux"]);
}
