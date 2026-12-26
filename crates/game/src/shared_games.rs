//! The games read where they are, made visible to the scan: each is registered
//! under [`oag_disc::mount::VIRTUAL_ROOT`], where it lists, opens and caches
//! like a file (`docs/tools/android.md`, "Playing a game where it is").

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use oag_disc::mount::{self, Deferred, VIRTUAL_ROOT};
use oag_mobile::shared::{Origin, Shared};

/// The extensions a game file can have. Anything else in a folder the player
/// added is left alone without a word.
const KINDS: [&str; 5] = ["iso", "chd", "vpk", "zip", "pkg"];

/// The folder name under [`VIRTUAL_ROOT`] of an origin.
const fn folder_of(origin: Origin) -> &'static str {
    match origin {
        Origin::Document => "doc",
    }
}

/// Where `game` is registered.
#[must_use]
pub fn path_of(game: &Shared) -> PathBuf {
    Path::new(VIRTUAL_ROOT)
        .join(folder_of(game.origin))
        .join(&game.group)
        .join(&game.name)
}

/// The origin of a registered path, `None` for an ordinary file.
#[must_use]
pub fn origin_of(path: &Path) -> Option<Origin> {
    let rest = path.strip_prefix(VIRTUAL_ROOT).ok()?;
    match rest.components().next()?.as_os_str().to_str()? {
        "doc" => Some(Origin::Document),
        _ => None,
    }
}

fn is_game_file(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|x| KINDS.iter().any(|k| x.eq_ignore_ascii_case(k)))
}

/// Registers every game of `list` that can be read, opening none, and returns
/// the player's own documents that cannot: the screen says those are gone.
pub fn mount(
    list: &[Shared],
    open: impl Fn(&str) -> io::Result<File> + Send + Sync + Clone + 'static,
) -> Vec<Shared> {
    let mut gone = Vec::new();
    for game in list.iter().filter(|g| is_game_file(&g.name)) {
        let Some(len) = game.len else {
            gone.push(game.clone());
            continue;
        };
        let (open, key) = (open.clone(), game.key.clone());
        let modified = u128::from(game.modified_ms) * 1_000_000;
        mount::register(
            path_of(game),
            Arc::new(Deferred::new(len, modified, move || open(&key))),
        );
    }
    gone
}

#[cfg(all(test, unix))]
mod tests {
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
        ];
        let gone = mount(&list, |_| Err(io::ErrorKind::NotFound.into()));
        assert_eq!(gone, [list[1].clone()]);
        let at = path_of(&list[0]);
        assert_eq!(origin_of(&at), Some(Origin::Document));
        assert!(oag_source::source::candidates().contains(&at));
        assert_eq!(mount::identity(&at), Some((3, 2_000_000)));
        assert!(!mount::is_file(&path_of(&list[1])));
        assert!(!mount::is_file(&path_of(&list[2])));
        mount::unregister(&at);
    }
}
