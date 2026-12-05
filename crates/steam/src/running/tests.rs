use super::*;
use oag_testdata::scratch;

fn proc_with(procs: &[(u32, &str)]) -> scratch::TempDir {
    let dir = scratch::dir("proc");
    for (pid, comm) in procs {
        let p = dir.path().join(pid.to_string());
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("comm"), format!("{comm}\n")).unwrap();
    }
    dir
}

#[test]
fn a_pid_file_naming_a_live_steam_means_running() {
    let proc = proc_with(&[(41, "steam"), (7, "bash")]);
    let files = scratch::dir("pid");
    let pid = files.path().join("steam.pid");
    std::fs::write(&pid, "41\n").unwrap();
    let probe = Probe {
        pid_files: vec![pid],
        proc: proc.path().into(),
    };
    assert!(probe.steam_running());
}

#[test]
fn a_stale_pid_file_is_not_steam() {
    let proc = proc_with(&[(41, "firefox")]);
    let files = scratch::dir("pid");
    let pid = files.path().join("steam.pid");
    std::fs::write(&pid, "41").unwrap();
    let probe = Probe {
        pid_files: vec![pid],
        proc: proc.path().into(),
    };
    assert!(!probe.steam_running());
}

#[test]
fn a_steam_process_without_a_pid_file_is_found_by_scanning() {
    let proc = proc_with(&[(9, "steam")]);
    let probe = Probe {
        pid_files: vec![],
        proc: proc.path().into(),
    };
    assert!(probe.steam_running());
}

#[test]
fn no_steam_anywhere_is_not_running() {
    let proc = proc_with(&[(9, "sh")]);
    let probe = Probe {
        pid_files: vec!["/nonexistent".into()],
        proc: proc.path().into(),
    };
    assert!(!probe.steam_running());
}

#[test]
fn a_game_started_by_steam_knows_it() {
    assert!(started_by_steam(
        |n| (n == "SteamGameId").then(|| "123".into())
    ));
    assert!(!started_by_steam(|_| None));
    assert!(!started_by_steam(|_| Some(String::new())));
}
