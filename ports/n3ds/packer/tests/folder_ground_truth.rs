//! A converted folder is read as the disc it was made from.

use std::process::Command;

#[test]
#[ignore = "needs a Wipeout Pure disc image in data/images/"]
fn a_pure_folders_archives_open_as_pure() {
    let Some(image) = oag_testdata::image("pure-psp-eu.chd") else {
        return;
    };
    let out = oag_testdata::scratch::dir("pure-folder");
    let done = Command::new(env!("CARGO_BIN_EXE_convert"))
        .arg(&image)
        .arg(out.path())
        .args(["Vineta K", "Assegai", "VENOM"])
        .status()
        .expect("convert runs");
    assert!(done.success(), "{done}");
    let disc = out.path().join("disc");
    let opened = oag_source::title::open_server_source(
        disc.to_str().expect("a path"),
        Vec::new(),
        Vec::new(),
    )
    .expect("the folder opens");
    assert_eq!(opened.title.name, oag_pure::TITLE.name);

    // And hold the race-ending pages, which the console reads as it starts.
    let folder = disc.to_str().expect("a path");
    let shell = n3ds_drive::shell::load(
        folder,
        n3ds_drive::menu::SUPPORT,
        opened.title,
        &mut Vec::new(),
    )
    .expect("the menu reads off the folder");
    shell
        .pure_pages
        .expect("Pure names its pages")
        .read(folder, opened.title, &shell.strings)
        .expect("the pages read off the folder");
}
