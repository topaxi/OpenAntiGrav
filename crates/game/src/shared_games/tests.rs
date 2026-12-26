use super::*;

fn shared(origin: Origin, name: &str, len: Option<u64>) -> Shared {
    Shared {
        origin,
        group: "mount-test".into(),
        name: name.into(),
        len,
        modified_ms: 2,
        key: name.into(),
    }
}

#[test]
fn readable_games_are_listed_and_only_the_players_gone_ones_are_reported() {
    let list = [
        shared(Origin::Document, "a.iso", Some(3)),
        shared(Origin::Document, "lost.iso", None),
        shared(Origin::Document, "notes.txt", Some(3)),
        shared(Origin::Release, "r.iso", Some(3)),
        shared(Origin::Release, "gone.iso", None),
    ];
    let gone = mount(&list, |_| Err(io::ErrorKind::NotFound.into()));
    assert_eq!(gone, [list[1].clone()]);
    let at = path_of(&list[0]);
    assert_eq!(origin_of(&at), Some(Origin::Document));
    assert!(oag_source::source::candidates().contains(&at));
    assert_eq!(mount::identity(&at), Some((3, 2_000_000)));
    assert!(!mount::is_file(&path_of(&list[1])));
    assert!(!mount::is_file(&path_of(&list[2])));
    let released = path_of(&list[3]);
    assert_eq!(origin_of(&released), Some(Origin::Release));
    assert!(mount::is_file(&released));
    assert!(!mount::is_file(&path_of(&list[4])));
    mount::unregister(&released);
    mount::unregister(&at);
}

fn row(source: &str, state: State) -> Candidate {
    Candidate {
        source: source.into(),
        name: source.into(),
        platform: Platform::Psp,
        serial: Some("UCES-00465".into()),
        state,
    }
}

#[test]
fn the_players_own_copy_wins_and_junk_read_in_place_is_left_out() {
    let play = || State::Playable(oag_pulse::TITLE);
    let why = || State::Unavailable("no".into());
    let rows = vec![
        row("/games/pulse.chd", play()),
        row("/oag-mounted/doc/a/pulse.chd", play()),
        row("/oag-mounted/doc/a/junk.iso", why()),
        row("/games/junk.iso", why()),
    ];
    let kept: Vec<String> = shown(rows).into_iter().map(|r| r.source).collect();
    assert_eq!(kept, ["/games/pulse.chd", "/games/junk.iso"]);
    let only_shared = vec![row("/oag-mounted/doc/a/pulse.chd", play())];
    assert_eq!(shown(only_shared).len(), 1);
}

#[test]
fn a_picked_file_stands_for_the_releases_and_the_releases_alone_is_listed() {
    let play = || State::Playable(oag_pulse::TITLE);
    let release = || row("/oag-mounted/release/release/pulse.chd", play());
    let kept: Vec<String> = shown(vec![release(), row("/oag-mounted/doc/a/pulse.chd", play())])
        .into_iter()
        .map(|r| r.source)
        .collect();
    assert_eq!(kept, ["/oag-mounted/doc/a/pulse.chd"]);
    assert_eq!(shown(vec![release()]).len(), 1);
}
