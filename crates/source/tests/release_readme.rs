//! The `README.txt` the Windows zip and the Linux tar.gz carry (`docs/tools/releases.md`,
//! "The player README").

const README: &str = include_str!("../../../packaging/release/README.txt");
const RELEASE: &str = include_str!("../../../.github/workflows/release.yml");

#[test]
fn the_player_readme_is_short_plain_text() {
    assert!(README.lines().count() < 40);
    assert!(README.is_ascii());
    assert!(!README.contains('\r'), "the zip step adds the CR itself");
}

#[test]
fn both_desktop_archives_stage_the_player_readme() {
    assert!(RELEASE.contains(r#"cp packaging/release/README.txt "$stage/README.txt""#));
    assert!(
        RELEASE
            .contains(r#"sed 's/$/\r/' packaging/release/README.txt > "stage/${name}/README.txt""#)
    );
}
