use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::super::*;
use super::{MAX_DEPTH, MAX_ENTRIES, Tree};

fn scratch(name: &str) -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir(&format!("install-folder-{name}"))
}

/// Every file and folder under `dir`, `name:length` for a file.
fn walk(dir: &Path) -> Vec<String> {
    fn into(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(root).unwrap().to_string_lossy();
            let name = name.replace('\\', "/");
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                out.push(format!("{name}/"));
                into(root, &path, out);
            } else {
                out.push(format!("{name}:{}", entry.metadata().unwrap().len()));
            }
        }
    }
    let mut out = Vec::new();
    into(dir, dir, &mut out);
    out.sort();
    out
}

const UPDATE: [&str; 4] = ["UP/", "UP/PARAM:3", "UP/USRDIR/", "UP/USRDIR/data07:5000"];

/// A game file and a folder beside it, and an empty games folder.
struct Layout {
    _root: oag_testdata::scratch::TempDir,
    from: PathBuf,
    games: PathBuf,
}

fn layout(name: &str) -> Layout {
    let root = scratch(name);
    let from = root.join("from");
    let games = root.join("games");
    std::fs::create_dir_all(from.join("UP/USRDIR")).unwrap();
    std::fs::create_dir_all(&games).unwrap();
    std::fs::write(from.join("hd.iso"), vec![1u8; 9000]).unwrap();
    std::fs::write(from.join("UP/PARAM"), "sfo").unwrap();
    std::fs::write(from.join("UP/USRDIR/data07"), vec![2u8; 5000]).unwrap();
    Layout {
        _root: root,
        from,
        games,
    }
}

impl Layout {
    fn untouched(&self) -> bool {
        walk(&self.from)
            == [
                "UP/",
                "UP/PARAM:3",
                "UP/USRDIR/",
                "UP/USRDIR/data07:5000",
                "hd.iso:9000",
            ]
    }

    /// Adds the game and its folder by `ways`, the folder recognised by `accept`.
    fn add(
        &self,
        mode: Mode,
        ways: Ways,
        progress: &Progress,
        accept: &dyn Fn(&Path) -> bool,
    ) -> Outcome {
        let game = FileSource::new(self.from.join("hd.iso")).unwrap();
        let folders = [Folder {
            path: self.from.join("UP"),
            accept,
        }];
        let job = Job {
            sources: &[&game],
            folders: &folders,
            mode,
            progress,
            judge: &|_| Ok(self.games.clone()),
        };
        add_with(&job, &self.games, ways)
    }
}

fn yes(path: &Path) -> bool {
    path.join("PARAM").is_file()
}

fn copying() -> Ways {
    Ways {
        rename: false,
        ..Ways::default()
    }
}

fn whole_in_games(games: &Path) -> Vec<String> {
    let mut all: Vec<String> = UPDATE.iter().map(ToString::to_string).collect();
    all.push("hd.iso:9000".to_string());
    all.sort();
    assert_eq!(walk(games), all);
    all
}

fn skipped(out: &Outcome) -> &[(PathBuf, String)] {
    let Outcome::Added { skipped, .. } = out else {
        panic!("{out:?}")
    };
    skipped
}

#[test]
fn a_copy_takes_the_folder_along_and_counts_it() {
    let l = layout("copy");
    let progress = Progress::default();
    let out = l.add(Mode::Copy, Ways::default(), &progress, &yes);
    assert!(skipped(&out).is_empty(), "{out:?}");
    whole_in_games(&l.games);
    assert!(l.untouched());
    assert_eq!(progress.total.load(Ordering::Relaxed), 14_003);
    assert_eq!(progress.done.load(Ordering::Relaxed), 14_003);

    let game = FileSource::new(l.from.join("hd.iso")).unwrap();
    let mut priced = plan(&[&game], &l.games);
    priced.include(&l.from.join("UP"), &l.games);
    assert_eq!(priced.total, 14_003, "the question counts both");
}

#[test]
fn a_move_takes_both_whether_it_renames_or_copies() {
    for (name, ways) in [("move-rename", Ways::default()), ("move-copy", copying())] {
        let l = layout(name);
        let out = l.add(Mode::Move, ways, &Progress::default(), &yes);
        assert!(skipped(&out).is_empty(), "{out:?}");
        let Outcome::Added {
            files, left_behind, ..
        } = out
        else {
            unreachable!()
        };
        assert_eq!(files, [l.games.join("hd.iso")], "the files, not the folder");
        assert!(left_behind.is_empty(), "{left_behind:?}");
        whole_in_games(&l.games);
        assert_eq!(walk(&l.from), Vec::<String>::new(), "{name}");
    }
}

/// A game that raises the cancel flag as its last byte is read: the next chunk to be copied is the
/// folder's.
struct CancelAtEnd {
    path: PathBuf,
    progress: Arc<Progress>,
}

struct Reader(std::fs::File, Arc<Progress>);

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(buf)?;
        if n == 0 {
            self.1.cancel.store(true, Ordering::Relaxed);
        }
        Ok(n)
    }
}

impl Source for CancelAtEnd {
    fn name(&self) -> String {
        "hd.iso".into()
    }
    fn len(&self) -> u64 {
        9000
    }
    fn open(&self) -> std::io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(Reader(
            std::fs::File::open(&self.path)?,
            self.progress.clone(),
        )))
    }
    fn path(&self) -> Option<&Path> {
        Some(&self.path)
    }
}

#[test]
fn a_cancel_while_the_folder_is_copied_places_nothing_and_keeps_both() {
    let l = layout("cancel");
    let progress = Arc::new(Progress::default());
    let game = CancelAtEnd {
        path: l.from.join("hd.iso"),
        progress: progress.clone(),
    };
    let folders = [Folder {
        path: l.from.join("UP"),
        accept: &yes,
    }];
    let job = Job {
        sources: &[&game],
        folders: &folders,
        mode: Mode::Move,
        progress: &progress,
        judge: &|_| Ok(l.games.clone()),
    };
    assert_eq!(add_with(&job, &l.games, copying()), Outcome::Cancelled);
    assert_eq!(walk(&l.games), Vec::<String>::new());
    assert!(l.untouched());
}

#[test]
fn a_folder_that_fails_alone_leaves_the_game_and_every_original() {
    let refused = |path: &Path| !path.components().any(|c| c.as_os_str() == STAGING);
    for (name, mode, ways) in [
        ("fails-copy", Mode::Copy, Ways::default()),
        ("fails-move", Mode::Move, copying()),
    ] {
        let l = layout(name);
        let out = l.add(mode, ways, &Progress::default(), &refused);
        assert_eq!(skipped(&out).len(), 1, "{out:?}");
        assert_eq!(walk(&l.games), ["hd.iso:9000"], "no part of the folder");
        assert!(l.untouched(), "{name}: a move with one left out is a copy");
    }
}

#[test]
fn a_folder_not_recognised_where_it_lies_makes_a_move_a_copy() {
    let l = layout("unrecognised");
    let out = l.add(Mode::Move, Ways::default(), &Progress::default(), &|_| {
        false
    });
    assert_eq!(skipped(&out).len(), 1);
    assert_eq!(walk(&l.games), ["hd.iso:9000"]);
    assert!(l.untouched());
}

#[cfg(unix)]
#[test]
fn a_link_is_never_followed_and_refuses_the_whole_folder() {
    let l = layout("link");
    let outside = l.from.parent().unwrap().join("secret");
    std::fs::write(&outside, "not ours").unwrap();
    std::os::unix::fs::symlink(&outside, l.from.join("UP/USRDIR/link")).unwrap();
    let out = l.add(Mode::Move, Ways::default(), &Progress::default(), &yes);
    assert_eq!(skipped(&out).len(), 1, "{out:?}");
    assert_eq!(walk(&l.games), ["hd.iso:9000"]);
    assert!(l.from.join("hd.iso").exists() && l.from.join("UP/USRDIR/data07").exists());

    let linked = l.from.join("LINKED");
    std::os::unix::fs::symlink(l.from.join("UP"), &linked).unwrap();
    assert!(
        Tree::scan(&linked).is_err(),
        "a linked folder is not walked"
    );
}

#[test]
fn a_folder_past_the_bounds_is_refused_whole() {
    let root = scratch("bounds");
    let deep = root.join("deep");
    let mut at = deep.clone();
    for _ in 0..MAX_DEPTH {
        at = at.join("d");
    }
    std::fs::create_dir_all(&at).unwrap();
    assert!(Tree::scan(&deep).is_err());
    let wide = root.join("wide");
    std::fs::create_dir_all(&wide).unwrap();
    for n in 0..=MAX_ENTRIES {
        std::fs::write(wide.join(n.to_string()), "").unwrap();
    }
    assert!(Tree::scan(&wide).is_err());
}

#[test]
fn a_taken_folder_name_gets_a_number_and_what_was_there_stays() {
    let l = layout("taken");
    std::fs::create_dir_all(l.games.join("UP")).unwrap();
    std::fs::write(l.games.join("UP/mine"), "kept").unwrap();
    let out = l.add(Mode::Copy, Ways::default(), &Progress::default(), &yes);
    assert!(skipped(&out).is_empty());
    assert_eq!(walk(&l.games.join("UP")), ["mine:4"]);
    assert!(l.games.join("UP (2)/USRDIR/data07").is_file());
}

fn drives(from: &Path, to: &Path) -> std::io::Result<()> {
    let games = |p: &Path| p.components().any(|c| c.as_os_str() == "games");
    if games(from) != games(to) {
        return Err(std::io::ErrorKind::CrossesDevices.into());
    }
    std::fs::rename(from, to)
}

/// A bind mount: one volume by its number, and a rename across it fails.
#[test]
fn a_move_that_cannot_rename_across_copies_the_folder_and_then_removes_it() {
    let l = layout("drives");
    let ways = Ways {
        mv: drives,
        ..Ways::default()
    };
    let out = l.add(Mode::Move, ways, &Progress::default(), &yes);
    assert!(skipped(&out).is_empty(), "{out:?}");
    whole_in_games(&l.games);
    assert_eq!(walk(&l.from), Vec::<String>::new());
}

fn game_stays(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.extension().is_some_and(|e| e == "iso") {
        return Err(std::io::Error::other("the game would not move"));
    }
    std::fs::rename(from, to)
}

#[test]
fn a_game_that_fails_to_move_puts_the_folder_back() {
    let l = layout("game-fails");
    let ways = Ways {
        mv: game_stays,
        ..Ways::default()
    };
    let out = l.add(Mode::Move, ways, &Progress::default(), &yes);
    assert!(matches!(out, Outcome::Failed(_)), "{out:?}");
    assert!(l.untouched());
    assert_eq!(walk(&l.games), Vec::<String>::new());
}

/// A read that fails part way through the folder, as a damaged disk or a full one does.
#[cfg(unix)]
#[test]
fn a_folder_whose_copy_fails_is_removed_from_staging_and_the_game_still_goes_in() {
    use std::os::unix::fs::PermissionsExt;
    for (name, mode) in [("unread-copy", Mode::Copy), ("unread-move", Mode::Move)] {
        let l = layout(name);
        let unreadable = l.from.join("UP/USRDIR/data07");
        let access = |bits| {
            std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(bits)).unwrap();
        };
        access(0o000);
        let out = l.add(mode, copying(), &Progress::default(), &yes);
        access(0o644);
        assert_eq!(skipped(&out).len(), 1, "{out:?}");
        assert_eq!(walk(&l.games), ["hd.iso:9000"], "no part of the folder");
        assert!(l.untouched(), "{name}");
    }
}

fn folder_stays(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.ends_with("from/UP") {
        return Err(std::io::Error::other("the folder would not rename"));
    }
    std::fs::rename(from, to)
}

#[test]
fn a_move_whose_folder_will_not_rename_copies_both_and_still_removes_them() {
    let l = layout("folder-stays");
    let ways = Ways {
        mv: folder_stays,
        ..Ways::default()
    };
    let out = l.add(Mode::Move, ways, &Progress::default(), &yes);
    assert!(skipped(&out).is_empty(), "{out:?}");
    whole_in_games(&l.games);
    assert_eq!(walk(&l.from), Vec::<String>::new());
}

/// One file goes along as a folder does: counted, placed beside the game, and under a free name
/// that keeps its extension.
#[test]
fn one_file_beside_the_game_goes_along_and_keeps_its_extension() {
    for (name, mode, ways) in [
        ("file-copy", Mode::Copy, Ways::default()),
        ("file-move", Mode::Move, Ways::default()),
        ("file-move-copying", Mode::Move, copying()),
    ] {
        let l = layout(name);
        std::fs::write(l.from.join("up.pkg"), vec![3u8; 700]).unwrap();
        std::fs::write(l.games.join("up.pkg"), "mine").unwrap();
        let game = FileSource::new(l.from.join("hd.iso")).unwrap();
        let mut priced = plan(&[&game], &l.games);
        assert!(priced.include(&l.from.join("up.pkg"), &l.games));
        assert_eq!(priced.total, 9700);
        let folders = [Folder {
            path: l.from.join("up.pkg"),
            accept: &|path: &Path| path.is_file(),
        }];
        let job = Job {
            sources: &[&game],
            folders: &folders,
            mode,
            progress: &Progress::default(),
            judge: &|_| Ok(l.games.clone()),
        };
        let out = add_with(&job, &l.games, ways);
        assert!(skipped(&out).is_empty(), "{name}: {out:?}");
        assert_eq!(
            walk(&l.games),
            ["hd.iso:9000", "up (2).pkg:700", "up.pkg:4"],
            "{name}"
        );
        assert_eq!(l.from.join("up.pkg").exists(), mode == Mode::Copy, "{name}");
    }
}
