//! A build without `test-words` takes no word, however the files on the card or in the RomFS
//! ask: nothing is unlocked, no race runs by itself, records go to the player's file and no save
//! is rigged. With the feature the same files are taken. Run both ways: `cargo test` and
//! `cargo test --features test-words`.

use std::path::{Path, PathBuf};

use n3ds_drive::saving::{File, Rigged};
use n3ds_drive::words::{self, Marks, Words};

/// What the build was asked for, told apart from what [`words::ON`] says.
const TEST_BUILD: bool = cfg!(feature = "test-words");

const ASKED: &str = "unlockall autopilot testrecords savefail race=16_Track front noweapons";

fn rigged<'a>(words: impl Iterator<Item = &'a str>) -> Rigged {
    let mut rigged = Rigged::default();
    for word in words {
        rigged.take(word);
    }
    rigged
}

#[test]
fn the_psp_takes_quick_txt_only_in_a_test_build() {
    let dir = oag_testdata::scratch::dir("words-psp");
    let path = dir.join(words::QUICK);
    std::fs::write(&path, ASKED).expect("written");
    let path = path.to_str().expect("a path");

    let quick = Words::of(path);
    assert_eq!(words::there(path), TEST_BUILD);
    for word in ["unlockall", "autopilot", "testrecords", "front"] {
        assert_eq!(quick.has(word), TEST_BUILD, "{word}");
    }
    assert_eq!(quick.value("race="), TEST_BUILD.then_some("16_Track"));
    assert_eq!(rigged(quick.iter()).fails(File::Records), TEST_BUILD);
}

#[test]
fn the_3ds_takes_its_files_only_in_a_test_build() {
    let dir = oag_testdata::scratch::dir("words-3ds");
    for (name, text) in [
        ("unlockall", ""),
        ("autopilot", ""),
        ("testrecords", ""),
        ("save", "savefail"),
    ] {
        std::fs::write(dir.join(name), text).expect("written");
    }
    let root = format!("{}/", dir.to_str().expect("a path"));
    let rom = Marks::at(&root);

    for word in ["unlockall", "autopilot", "testrecords"] {
        assert_eq!(rom.given(word), TEST_BUILD, "{word}");
    }
    let save = rom.read("save").unwrap_or_default();
    assert_eq!(
        rigged(save.split_whitespace()).fails(File::Records),
        TEST_BUILD
    );
    // Data built into the program without `play` is a test build's, never a player's.
    assert_eq!(rom.testing(&root), TEST_BUILD);
    assert!(!rom.testing("sdmc:/oag-n3ds/"));
    std::fs::write(dir.join("play"), "").expect("written");
    assert!(!rom.testing(&root));
}

/// Neither port asks the card or the RomFS for a word on its own: a new direct read would be
/// taken by a player's build too.
#[test]
fn the_ports_read_words_through_this_module() {
    // Data a port reads out of its RomFS, which a player's build may carry.
    const DATA: [&str; 4] = [
        "\"romfs:/\"",
        "\"romfs:/version\"",
        "\"romfs:/circuit.pack\"",
        "starts_with(\"romfs:\")",
    ];
    let ports = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    let mut read = 0;
    for dir in ["psp/race/src", "n3ds/app/src"] {
        for path in sources(&ports.join(dir)) {
            read += 1;
            let text = std::fs::read_to_string(&path).expect("read");
            for (at, line) in text.lines().enumerate() {
                let code = DATA
                    .iter()
                    .fold(line.trim().to_owned(), |code, data| code.replace(data, ""));
                let asks = ["\"quick.txt\"", "\"romfs:", "\"field.bin\").is_ok"]
                    .iter()
                    .any(|word| code.contains(word));
                if asks && !code.starts_with("//") {
                    found.push(format!("{}:{}: {}", path.display(), at + 1, line.trim()));
                }
            }
        }
    }
    assert!(read > 40, "{read} files read");
    assert!(found.is_empty(), "{found:#?}");
}

fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("the folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    found
}
