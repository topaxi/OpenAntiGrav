//! A conversion stopped part way leaves a folder the console refuses: no `version` file, not
//! even the one an earlier conversion left there.

use std::path::Path;

use n3ds_packer::{Folder, Listener, Request, Step, convert};

struct StopAt(usize);

impl Listener for StopAt {
    fn step(&mut self, _step: &Step<'_>) -> bool {
        self.0 = self.0.saturating_sub(1);
        self.0 > 0
    }

    fn line(&mut self, _text: &str) {}
}

#[test]
#[ignore = "needs a disc image under data/images"]
fn a_stopped_conversion_has_no_version_file() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let out = oag_testdata::scratch::dir("cancel");
    std::fs::write(out.join("version"), "an earlier conversion").expect("seed");
    let mods = n3ds_packer::official_mods().expect("official mods");
    let request = Request {
        image: image.to_str().expect("a path"),
        circuits: "16_Track",
        teams: "Assegai",
        classes: "VENOM",
        songs: Some(0),
        mods: &mods,
    };
    let stopped = convert(&request, &Folder(out.to_path_buf()), &mut StopAt(3));
    assert!(stopped.is_err());
    assert!(!Path::new(&out.join("version")).exists());
}
