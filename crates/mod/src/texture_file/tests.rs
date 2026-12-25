use oag_texture::replacer::named::Picture;

use super::*;

const HEADER: &str = "[toml-schema]\n\
location = \"https://openantigrav.pages.dev/mods/schemas/v1/textures.tosd\"\n\
version = \"1.0.0\"\n";

const PSP: For<'static> = For {
    title: "wipeout-pulse",
    platform: Some("psp"),
};

const PS2: For<'static> = For {
    title: "wipeout-pulse",
    platform: Some("ps2"),
};

fn read_for(body: &str, disc: For<'_>) -> Read {
    parse(&format!("{HEADER}{body}"), disc, &|path| {
        path.starts_with("art/")
    })
    .expect("a file")
}

fn file<'a>(read: &'a Read, path: &str) -> Option<&'a str> {
    read.names.file(&Picture::path(path))
}

#[test]
fn a_title_table_serves_its_title_and_no_other() {
    let body =
        "[wipeout-pulse]\n\"data/a\" = \"art/a.png\"\n[wipeout-pure]\n\"data/b\" = \"art/b.png\"\n";
    let read = read_for(body, PSP);
    assert_eq!(file(&read, "data/a.mip"), Some("art/a.png"));
    assert_eq!(file(&read, "data/b.mip"), None);
    assert!(read.problems.is_empty(), "{:?}", read.problems);
}

#[test]
fn a_platform_table_beats_the_title_table() {
    let body = "[wipeout-pulse]\n\"data/a\" = \"art/both.png\"\n[wipeout-pulse.ps2]\n\"data/a\" = \"art/ps2.png\"\n";
    assert_eq!(
        file(&read_for(body, PSP), "data/a.mip"),
        Some("art/both.png")
    );
    let ps2 = read_for(body, PS2);
    assert_eq!(file(&ps2, "data/a.pct"), Some("art/ps2.png"));
    assert!(ps2.problems.is_empty(), "{:?}", ps2.problems);
}

#[test]
fn a_bad_line_is_said_with_its_number_and_costs_only_itself() {
    let body = "[wipeout-pulse]\n\
\"#12\" = \"art/a.png\"\n\
\"data/b\" = \"art/b.jpg\"\n\
\"data/c\" = \"other/c.png\"\n\
\"data/d\" = 4\n\
\"data/e\" = \"art/e.png\"\n\
\"DATA\\\\E.mip\" = \"art/f.png\"\n\
[wipeout-puls]\n";
    let read = read_for(body, PSP);
    assert_eq!(file(&read, "data/e.mip"), Some("art/e.png"));
    let lines: Vec<&str> = read
        .problems
        .iter()
        .filter_map(|p| p.split(':').next())
        .collect();
    assert_eq!(
        lines,
        [5, 6, 7, 8, 10, 11].map(|n| format!("{FILE} line {n}")),
        "{:#?}",
        read.problems
    );
}

#[test]
fn a_model_is_refused_on_ps2_and_read_on_psp() {
    let body = "[wipeout-pulse]\n\"data/a@data/ship_fe\" = \"art/a.png\"\n";
    let psp = read_for(body, PSP);
    assert!(psp.problems.is_empty(), "{:?}", psp.problems);
    let ps2 = read_for(body, PS2);
    assert!(ps2.names.is_empty());
    assert!(ps2.problems[0].contains("line 5"), "{:?}", ps2.problems);
}

#[test]
fn a_file_that_is_not_toml_or_has_no_header_is_refused_whole() {
    let holds = |_: &str| true;
    let broken = parse(
        &format!("{HEADER}[wipeout-pulse]\ndata/a = \"x.png\"\n"),
        PSP,
        &holds,
    );
    assert!(broken.is_err_and(|why| why.contains("line 5")));
    assert!(parse("[wipeout-pulse]\n", PSP, &holds).is_err());
}

#[test]
fn the_schema_accepts_what_the_reader_reads() {
    let text = format!(
        "{HEADER}[wipeout-pulse]\n\"data/a\" = \"art/a.png\"\n[wipeout-pulse.ps2]\n\"#F47C198E\" = \"art/b.png\"\n\
[wipeout-omega-collection]\n\"data/c:2\" = \"art/c.png\"\n"
    );
    oag_schema::validate::accepts(SCHEMA_KIND, SCHEMA_MAJOR, &text).expect("accepted");
    let wrong = format!("{HEADER}[wipeout-pulse]\n\"data/a\" = 4\n");
    assert!(oag_schema::validate::accepts(SCHEMA_KIND, SCHEMA_MAJOR, &wrong).is_err());
}
