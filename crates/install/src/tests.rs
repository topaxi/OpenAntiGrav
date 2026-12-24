use super::*;
use std::sync::Arc;

fn scratch(name: &str) -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir(&format!("install-{name}"))
}

fn file(dir: &Path, name: &str, len: usize) -> FileSource {
    let path = dir.join(name);
    std::fs::write(&path, vec![7u8; len]).unwrap();
    FileSource::new(path).unwrap()
}

fn always(_: &[PathBuf]) -> Result<(), String> {
    Ok(())
}

fn job<'a>(
    sources: &'a [&'a dyn Source],
    mode: Mode,
    progress: &'a Progress,
    judge: &'a dyn Fn(&[PathBuf]) -> Result<PathBuf, String>,
) -> Job<'a> {
    Job {
        sources,
        folders: &[],
        mode,
        progress,
        judge,
    }
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A source that raises the cancel flag part way through its bytes.
struct Cancelling {
    progress: Arc<Progress>,
}
struct Reader {
    sent: usize,
    progress: Arc<Progress>,
}
impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.sent >= 3 {
            self.progress.cancel.store(true, Ordering::Relaxed);
        }
        self.sent += 1;
        buf[..10].fill(1);
        Ok(10)
    }
}
impl Source for Cancelling {
    fn name(&self) -> String {
        "big.iso".into()
    }
    fn len(&self) -> u64 {
        1 << 40
    }
    fn open(&self) -> io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(Reader {
            sent: 0,
            progress: self.progress.clone(),
        }))
    }
}

#[test]
fn a_copy_keeps_the_original_and_leaves_only_the_new_file() {
    let from = scratch("copy-from");
    let to = scratch("copy-to");
    let source = file(&from, "pulse.chd", 5000);
    let progress = Progress::default();
    let out = add(
        &[&source],
        &to.join("images"),
        Mode::Copy,
        &progress,
        &always,
    );
    let Outcome::Added {
        files, left_behind, ..
    } = out
    else {
        panic!("{out:?}")
    };
    assert!(left_behind.is_empty());
    assert_eq!(files, [to.join("images").join("pulse.chd")]);
    assert_eq!(std::fs::read(&files[0]).unwrap().len(), 5000);
    assert!(from.join("pulse.chd").exists(), "a copy keeps the original");
    assert_eq!(
        listing(&to.join("images")),
        ["pulse.chd"],
        "no staging left"
    );
    assert_eq!(progress.done.load(Ordering::Relaxed), 5000);
}

#[test]
fn a_move_removes_the_original_only_after_the_file_is_accepted() {
    let from = scratch("move-from");
    let to = scratch("move-to");
    let source = file(&from, "g.iso", 100);
    let seen = std::sync::Mutex::new(Vec::new());
    let accept = |staged: &[PathBuf]| {
        // The original is where the player left it while the caller looks, and the games folder
        // shows nothing.
        seen.lock().unwrap().push((
            from.join("g.iso").exists(),
            listing(to.path()),
            staged[0].exists(),
        ));
        Ok(())
    };
    let out = add(
        &[&source],
        to.path(),
        Mode::Move,
        &Progress::default(),
        &accept,
    );
    assert!(matches!(out, Outcome::Added { .. }), "{out:?}");
    assert!(!from.join("g.iso").exists());
    assert_eq!(listing(to.path()), ["g.iso"]);
    let seen = seen.lock().unwrap();
    assert!(seen[0].0, "the original is untouched while it is judged");
    assert!(seen[0].1.is_empty(), "no game is listed while it is judged");
    assert!(seen[0].2);
}

#[test]
fn a_refused_file_leaves_the_original_and_nothing_in_the_folder() {
    for mode in [Mode::Copy, Mode::Move] {
        let from = scratch("refuse-from");
        let to = scratch("refuse-to");
        let source = file(&from, "x.iso", 100);
        let out = add(&[&source], to.path(), mode, &Progress::default(), &|_| {
            Err("not a game".into())
        });
        assert_eq!(out, Outcome::Failed("not a game".into()));
        assert_eq!(
            std::fs::read(from.join("x.iso")).unwrap().len(),
            100,
            "{mode:?}"
        );
        assert!(listing(to.path()).is_empty(), "{mode:?}");
    }
}

#[test]
fn a_cancelled_copy_leaves_the_original_and_no_partial_file() {
    let to = scratch("cancel-to");
    let progress = Arc::new(Progress::default());
    let source = Cancelling {
        progress: progress.clone(),
    };
    let out = add(&[&source], to.path(), Mode::Copy, &progress, &always);
    assert_eq!(out, Outcome::Cancelled);
    assert!(listing(to.path()).is_empty(), "{:?}", listing(to.path()));
}

#[test]
fn a_file_cut_short_is_not_taken_for_a_game() {
    struct Liar;
    impl Source for Liar {
        fn name(&self) -> String {
            "a.chd".into()
        }
        fn len(&self) -> u64 {
            100
        }
        fn open(&self) -> io::Result<Box<dyn Read + Send>> {
            Ok(Box::new(&[1u8; 40][..]))
        }
    }
    let to = scratch("short-to");
    let out = add(
        &[&Liar],
        to.path(),
        Mode::Copy,
        &Progress::default(),
        &always,
    );
    assert!(matches!(out, Outcome::Failed(_)), "{out:?}");
    assert!(listing(to.path()).is_empty());
}

#[test]
fn a_vpk_zip_is_stored_as_a_vpk_and_a_name_in_use_is_not_overwritten() {
    assert_eq!(stored_name("2048.VPK.ZIP"), "2048.VPK");
    assert_eq!(stored_name("2048.zip"), "2048.zip");
    assert_eq!(stored_name("../../g.iso"), "..-..-g.iso");
    assert_eq!(stored_name(".."), "game");
    let from = scratch("name-from");
    let to = scratch("name-to");
    std::fs::write(to.join("g.vpk"), b"mine").unwrap();
    let source = file(&from, "g.vpk.zip", 10);
    let out = add(
        &[&source],
        to.path(),
        Mode::Copy,
        &Progress::default(),
        &always,
    );
    let Outcome::Added { files, .. } = out else {
        panic!()
    };
    assert_eq!(files, [to.join("g (2).vpk")]);
    assert_eq!(std::fs::read(to.join("g.vpk")).unwrap(), b"mine");
}

#[test]
fn several_files_are_added_as_one_batch_and_one_refusal_places_none() {
    let from = scratch("batch-from");
    let to = scratch("batch-to");
    let a = file(&from, "base.pkg", 10);
    let b = file(&from, "patch.pkg", 20);
    let out = add(
        &[&a, &b],
        to.path(),
        Mode::Copy,
        &Progress::default(),
        &|staged| {
            assert_eq!(staged.len(), 2, "the recogniser sees the pair together");
            Err("no".into())
        },
    );
    assert!(matches!(out, Outcome::Failed(_)));
    assert!(listing(to.path()).is_empty());
    let out = add(
        &[&a, &b],
        to.path(),
        Mode::Copy,
        &Progress::default(),
        &always,
    );
    assert!(matches!(out, Outcome::Added { ref files, .. } if files.len() == 2));
    assert_eq!(listing(to.path()), ["base.pkg", "patch.pkg"]);
}

#[test]
fn a_move_on_the_same_volume_costs_no_space_and_a_copy_costs_all_of_it() {
    let from = scratch("plan-from");
    let source = file(&from, "g.iso", 1000);
    let plan = plan(&[&source], from.path());
    assert!(plan.same_volume);
    assert_eq!(
        (plan.needed(Mode::Move), plan.needed(Mode::Copy)),
        (0, 1000)
    );
    let tight = Plan {
        free: Some(500),
        ..plan.clone()
    };
    assert!(tight.fits(Mode::Move) && !tight.fits(Mode::Copy));
    let elsewhere = Plan {
        same_volume: false,
        ..tight
    };
    assert!(
        !elsewhere.fits(Mode::Move),
        "a move across volumes copies first"
    );
    assert!(plan.free.is_some(), "the system answers for this folder");
    assert!(Plan { free: None, ..plan }.fits(Mode::Copy));
}

#[test]
fn a_target_that_does_not_exist_yet_is_planned_from_its_nearest_folder() {
    let from = scratch("ghost-from");
    let source = file(&from, "g.iso", 10);
    let plan = plan(&[&source], &from.join("a/b/c"));
    assert!(plan.free.is_some() && plan.same_volume);
}

/// Not renamed, so copied: a move whose file is not a path, or is on another volume, removes the
/// original only after the copy is placed.
#[test]
fn a_move_that_has_to_copy_judges_a_staged_copy_and_removes_the_original_last() {
    let from = scratch("copy-move-from");
    let to = scratch("copy-move-to");
    let source = file(&from, "g.iso", 64);
    let seen = std::sync::Mutex::new(Vec::new());
    let out = add_with(
        &job(
            &[&source],
            Mode::Move,
            &Progress::default(),
            &|staged: &[PathBuf]| {
                seen.lock().unwrap().push((
                    staged[0].starts_with(to.join(STAGING)),
                    from.join("g.iso").exists(),
                ));
                Ok(to.to_path_buf())
            },
        ),
        to.path(),
        Ways {
            rename: false,
            ..Ways::default()
        },
    );
    assert!(matches!(out, Outcome::Added { .. }), "{out:?}");
    assert_eq!(
        *seen.lock().unwrap(),
        [(true, true)],
        "staged, original still there"
    );
    assert!(!from.join("g.iso").exists(), "removed after it was placed");
    assert_eq!(listing(to.path()), ["g.iso"]);
}

/// "Your original file was not changed" is said after every failure, so it must hold after every
/// failure: a refused judge, a rename that fails half way, and a refused copying move.
#[test]
fn every_failed_move_leaves_the_originals_where_and_as_they_were() {
    let bytes = |dir: &Path, name: &str| std::fs::read(dir.join(name)).unwrap();

    // The second file vanishes before its rename: the first goes back.
    let from = scratch("fail-from");
    let to = scratch("fail-to");
    let a = file(&from, "a.iso", 10);
    let b = file(&from, "b.iso", 20);
    std::fs::write(from.join("a.iso"), b"first").unwrap();
    std::fs::remove_file(from.join("b.iso")).unwrap();
    let out = add(
        &[&a, &b],
        to.path(),
        Mode::Move,
        &Progress::default(),
        &always,
    );
    assert!(matches!(out, Outcome::Failed(_)), "{out:?}");
    assert_eq!(bytes(&from, "a.iso"), b"first");
    assert!(listing(to.path()).is_empty(), "{:?}", listing(to.path()));

    // A refused copying move, and a copying move that is cut short.
    let from = scratch("fail2-from");
    let to = scratch("fail2-to");
    let a = file(&from, "a.iso", 10);
    let out = add_with(
        &job(&[&a], Mode::Move, &Progress::default(), &|_| {
            Err("no".into())
        }),
        to.path(),
        Ways {
            rename: false,
            ..Ways::default()
        },
    );
    assert_eq!(out, Outcome::Failed("no".into()));
    assert_eq!(bytes(&from, "a.iso"), vec![7u8; 10]);
    assert!(listing(to.path()).is_empty());
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_copied_not_renamed_and_a_move_removes_the_link_only() {
    let from = scratch("link-from");
    let real = scratch("link-real");
    let to = scratch("link-to");
    let target = file(&real, "g.iso", 30);
    std::os::unix::fs::symlink(target.path().unwrap(), from.join("g.iso")).unwrap();
    let link = FileSource::new(from.join("g.iso")).unwrap();
    assert!(!plan(&[&link], to.path()).same_volume);
    let out = add(
        &[&link],
        to.path(),
        Mode::Move,
        &Progress::default(),
        &always,
    );
    assert!(matches!(out, Outcome::Added { .. }), "{out:?}");
    assert_eq!(std::fs::read(to.join("g.iso")).unwrap(), vec![7u8; 30]);
    assert!(!from.join("g.iso").exists(), "the link is gone");
    assert!(
        real.join("g.iso").exists(),
        "what it pointed at is not touched"
    );
}

#[test]
fn a_copy_killed_midway_leaves_nothing_after_the_next_start() {
    let to = scratch("killed");
    std::fs::write(to.path().join("pulse.chd"), b"a whole game").unwrap();
    let staging = to.path().join(STAGING);
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::write(staging.join("big.chd"), b"half of a gam").unwrap();

    clean_leftovers(to.path());

    assert_eq!(
        listing(to.path()),
        ["pulse.chd"],
        "the game stays, the half file goes"
    );
    clean_leftovers(to.path());
    clean_leftovers(&to.path().join("no-such-folder"));
}

/// What a document picker's file is: bytes with a name, no path.
fn stream(name: &str, bytes: &'static [u8]) -> StreamSource {
    StreamSource::new(name, bytes.len() as u64, move || Ok(Box::new(bytes)))
}

#[test]
fn a_stream_is_copied_into_the_games_folder_and_judged_staged() {
    let to = scratch("stream");
    let source = stream("Pulse.chd", b"a game as a stream");
    let seen = std::sync::Mutex::new(Vec::new());
    let out = add(
        &[&source],
        to.path(),
        Mode::Copy,
        &Progress::default(),
        &|staged: &[PathBuf]| {
            seen.lock()
                .unwrap()
                .push(std::fs::read(&staged[0]).unwrap());
            Ok(())
        },
    );
    let Outcome::Added {
        files, left_behind, ..
    } = out
    else {
        panic!("{out:?}")
    };
    assert_eq!(std::fs::read(&files[0]).unwrap(), b"a game as a stream");
    assert!(left_behind.is_empty());
    assert_eq!(*seen.lock().unwrap(), [b"a game as a stream".to_vec()]);
    assert_eq!(listing(to.path()), ["Pulse.chd"]);
}

#[test]
fn a_stream_has_no_path_so_a_move_is_a_copy_and_the_plan_says_it_costs_space() {
    let to = scratch("stream-plan");
    let source = stream("g.chd", b"12345");
    let p = plan(&[&source], to.path());
    assert!(!p.same_volume, "no path, no rename");
    assert_eq!(p.needed(Mode::Move), 5);
}

#[test]
fn a_stream_that_fails_midway_or_is_cut_short_places_nothing() {
    struct Dies(usize);
    impl Read for Dies {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0 == 0 {
                return Err(io::Error::other("the document is gone"));
            }
            self.0 -= 1;
            buf[0] = 1;
            Ok(1)
        }
    }
    let to = scratch("stream-dies");
    let dying = StreamSource::new("g.chd", 10, || Ok(Box::new(Dies(3))));
    let out = add(
        &[&dying],
        to.path(),
        Mode::Copy,
        &Progress::default(),
        &always,
    );
    assert!(
        matches!(&out, Outcome::Failed(why) if why.contains("gone")),
        "{out:?}"
    );
    assert!(
        listing(to.path()).is_empty(),
        "no half file: {:?}",
        listing(to.path())
    );

    let short = stream("s.chd", b"abc");
    let lying = StreamSource::new("s.chd", 99, move || short.open());
    let out = add(
        &[&lying],
        to.path(),
        Mode::Copy,
        &Progress::default(),
        &always,
    );
    assert!(
        matches!(&out, Outcome::Failed(why) if why.contains("cut short")),
        "{out:?}"
    );
    assert!(listing(to.path()).is_empty());
}

#[test]
fn a_set_judged_whole_is_placed_in_the_folder_the_judge_names_and_staged_beside_the_games() {
    let from = scratch("into-from");
    let root = scratch("into-root");
    let images = root.join("images");
    let dlc = root.join("dlc");
    let source = file(&from, "pack.zip", 4000);
    let staged_seen = std::sync::Mutex::new(Vec::new());
    let out = add_into(
        &job(&[&source], Mode::Copy, &Progress::default(), &|staged| {
            *staged_seen.lock().unwrap() = staged.to_vec();
            Ok(dlc.clone())
        }),
        &images,
    );
    let Outcome::Added { files, .. } = out else {
        panic!("added: {out:?}")
    };
    assert_eq!(files, vec![dlc.join("pack.zip")]);
    assert!(staged_seen.lock().unwrap()[0].starts_with(images.join(STAGING)));
    assert_eq!(
        listing(&images),
        Vec::<String>::new(),
        "nothing of it left in images"
    );
    assert_eq!(listing(&dlc), ["pack.zip"]);
    assert!(from.join("pack.zip").exists(), "a copy keeps the original");
}

#[test]
fn a_set_the_judge_refuses_leaves_no_folder_and_the_original_where_it_was() {
    let from = scratch("into-refused-from");
    let root = scratch("into-refused-root");
    let source = file(&from, "notes.zip", 100);
    let out = add_into(
        &job(&[&source], Mode::Move, &Progress::default(), &|_| {
            Err("not for this".to_string())
        }),
        &root.join("images"),
    );
    assert_eq!(out, Outcome::Failed("not for this".to_string()));
    assert!(!root.join("dlc").exists());
    assert!(
        from.join("notes.zip").exists(),
        "a refused move keeps the original"
    );
    assert_eq!(listing(&root.join("images")), Vec::<String>::new());
}

/// Two drives on one file system: a rename between `a` and `b` fails as a real one does, and a
/// rename inside either works.
fn two_drives_apart(from: &Path, to: &Path) -> io::Result<()> {
    let drive = |p: &Path| p.components().any(|c| c.as_os_str() == "drive-b");
    if drive(from) != drive(to) {
        return Err(io::ErrorKind::CrossesDevices.into());
    }
    std::fs::rename(from, to)
}

fn across() -> Ways {
    Ways {
        mv: two_drives_apart,
        ..Ways::default()
    }
}

#[test]
fn a_destination_on_another_drive_is_copied_to_whole_before_it_has_its_name() {
    let root = scratch("drives-copy");
    let images = root.join("drive-a/images");
    let dlc = root.join("drive-b/dlc");
    let from = root.join("drive-a/downloads");
    std::fs::create_dir_all(&from).unwrap();
    let source = file(&from, "pack.zip", 9000);
    let progress = Progress::default();
    let seen = std::sync::Mutex::new(Vec::new());
    let out = add_with(
        &job(&[&source], Mode::Copy, &progress, &|_| Ok(dlc.clone())),
        &images,
        across(),
    );
    let Outcome::Added { files, .. } = out else {
        panic!("added: {out:?}")
    };
    seen.lock().unwrap().extend(files.iter().cloned());
    assert_eq!(files, vec![dlc.join("pack.zip")]);
    assert_eq!(std::fs::metadata(&files[0]).unwrap().len(), 9000);
    assert_eq!(listing(&dlc), ["pack.zip"], "no staging left on drive b");
    assert_eq!(listing(&images), Vec::<String>::new(), "none on drive a");
    assert_eq!(
        progress.total.load(Ordering::Relaxed),
        18000,
        "two copies were made, and the percentage counts both"
    );
    assert_eq!(progress.done.load(Ordering::Relaxed), 18000);
    assert!(from.join("pack.zip").exists());
}

#[test]
fn a_move_to_another_drive_removes_the_original_only_after_the_copy_is_in_place() {
    let root = scratch("drives-move");
    let from = root.join("drive-a/downloads");
    let mods = root.join("drive-b/mods");
    std::fs::create_dir_all(&from).unwrap();
    let source = file(&from, "m.oagmod", 500);
    let original_there = std::sync::atomic::AtomicBool::new(false);
    let out = add_with(
        &job(&[&source], Mode::Move, &Progress::default(), &|originals| {
            original_there.store(originals[0].exists(), Ordering::Relaxed);
            Ok(mods.clone())
        }),
        &root.join("drive-a/images"),
        across(),
    );
    assert!(matches!(out, Outcome::Added { .. }), "{out:?}");
    assert!(
        original_there.load(Ordering::Relaxed),
        "judged where it lay"
    );
    assert_eq!(listing(&mods), ["m.oagmod"]);
    assert!(!from.join("m.oagmod").exists(), "removed after the copy");
}

#[test]
fn a_cancel_while_copying_across_drives_leaves_nothing_on_either() {
    let root = scratch("drives-cancel");
    let from = root.join("drive-a/downloads");
    let dlc = root.join("drive-b/dlc");
    std::fs::create_dir_all(&from).unwrap();
    let source = file(&from, "pack.zip", 100);
    let progress = Arc::new(Progress::default());
    let out = add_with(
        &job(&[&source], Mode::Move, &progress, &|_| {
            // The player stops it once the file is judged: the copy across never starts.
            progress.cancel.store(true, Ordering::Relaxed);
            Ok(dlc.clone())
        }),
        &root.join("drive-a/images"),
        across(),
    );
    assert_eq!(out, Outcome::Cancelled);
    assert_eq!(listing(&dlc), Vec::<String>::new());
    assert_eq!(listing(&root.join("drive-a/images")), Vec::<String>::new());
    assert!(from.join("pack.zip").exists(), "the original stays");
}

#[test]
fn a_copy_across_drives_that_cannot_start_places_nothing_and_keeps_the_original() {
    let root = scratch("drives-fail");
    let from = root.join("drive-a/downloads");
    let dlc = root.join("drive-b/dlc");
    std::fs::create_dir_all(&from).unwrap();
    let source = file(&from, "pack.zip", 100);
    std::fs::create_dir_all(&dlc).unwrap();
    std::fs::write(dlc.join(STAGING), "in the way").unwrap();
    let out = add_with(
        &job(&[&source], Mode::Move, &Progress::default(), &|_| {
            Ok(dlc.clone())
        }),
        &root.join("drive-a/images"),
        across(),
    );
    assert!(matches!(out, Outcome::Failed(_)), "{out:?}");
    assert_eq!(listing(&dlc), [STAGING], "only what was already there");
    assert!(from.join("pack.zip").exists());
}
