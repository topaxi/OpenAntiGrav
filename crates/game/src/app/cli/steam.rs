//! `--launch-title` and the `--steam-*` commands: starting a title by id, and
//! putting it in (or taking it out of) the Steam library. `docs/tools/steam.md`.

/// Starting a title by id, and managing its Steam shortcut.
#[derive(clap::Args, Debug, Default)]
pub(crate) struct SteamArgs {
    /// Start the installed title with this id straight away, without the chooser
    /// (`wipeout-pulse-psp`; `--steam-list` prints the ids). This is what a Steam
    /// shortcut runs. An id that names nothing installed is an error that lists
    /// the ones that do.
    #[arg(long, value_name = "ID", conflicts_with_all = ["source", "launcher", "launcher_list", "steam_add", "steam_remove", "steam_list"])]
    pub(crate) launch_title: Option<String>,

    /// Add the installed title with this id to your Steam library as a non-Steam
    /// game, then exit; `all` adds every installed title. Steam must be closed
    /// (see `--steam-force`). Linux only.
    #[arg(long, value_name = "ID", conflicts_with_all = ["steam_remove", "steam_list"])]
    pub(crate) steam_add: Option<String>,

    /// Remove that title's Steam shortcut (`all`: every installed title's), then
    /// exit. Steam must be closed. The title's own files are not touched.
    #[arg(long, value_name = "ID", conflicts_with = "steam_list")]
    pub(crate) steam_remove: Option<String>,

    /// Print every installed title's id and whether Steam has a shortcut for it,
    /// then exit.
    #[arg(long)]
    pub(crate) steam_list: bool,

    /// With `--steam-add` or `--steam-remove`: write even while Steam is running.
    /// Steam keeps its shortcut list in memory and may write it back when it
    /// exits, losing this change; exit Steam from its menu afterwards and check
    /// the library. Not tested against every Steam version.
    #[arg(long)]
    pub(crate) steam_force: bool,

    /// With the `--steam-*` commands: the Steam account number (its folder under
    /// `userdata`) when several have signed in and none is the most recent.
    #[arg(long, value_name = "NUMBER")]
    pub(crate) steam_account: Option<u32>,
}

impl SteamArgs {
    /// Whether one of the `--steam-*` commands was given.
    pub(crate) fn is_command(&self) -> bool {
        self.steam_add.is_some() || self.steam_remove.is_some() || self.steam_list
    }
}

/// `--launch-title`: makes the title's image this run's source.
///
/// # Errors
///
/// No installed title has that id.
pub(crate) fn resolve_launch(args: &SteamArgs, source: &mut Option<String>) -> anyhow::Result<()> {
    let Some(id) = &args.launch_title else {
        return Ok(());
    };
    let rows = crate::launcher::survey(&oag_source::source::candidates());
    apply_launch(id, &rows, source)
}

/// [`resolve_launch`] over a survey already taken.
fn apply_launch(
    id: &str,
    rows: &[oag_ui_screens::shell::launcher::Candidate],
    source: &mut Option<String>,
) -> anyhow::Result<()> {
    let row = crate::steam::resolve(id, rows).inspect_err(|why| log::error!("{why}"))?;
    log::info!("{id}: {}", row.source);
    *source = Some(row.source.clone());
    Ok(())
}

/// Runs a `--steam-*` command. Returns whether one was given.
///
/// # Errors
///
/// The title is not installed, Steam cannot be found, or the change was refused.
pub(crate) fn run_command(args: &SteamArgs) -> anyhow::Result<bool> {
    use crate::steam;
    use oag_ui_screens::shell::launcher::steam::Report;
    if !args.is_command() {
        return Ok(false);
    }
    let mut steam_lib = steam::connect_here(args.steam_account)?;
    if args.steam_force {
        eprintln!(
            "--steam-force: writing while Steam may be running; Steam can overwrite this when it exits"
        );
        steam_lib.allow_running = true;
    }
    let rows = crate::launcher::survey(&oag_source::source::candidates());
    if args.steam_list {
        for id in steam::ids(&rows) {
            let mark = if steam::registered(&steam_lib, &id) {
                "in Steam"
            } else {
                "-"
            };
            println!("{id}\t{mark}");
        }
        return Ok(true);
    }
    let ids = |id: &String| -> Vec<String> {
        if id == "all" {
            steam::ids(&rows)
        } else {
            vec![id.clone()]
        }
    };
    let mut report = Report::NotAdded;
    let (adding, wanted) = match (&args.steam_add, &args.steam_remove) {
        (Some(id), _) => (true, ids(id)),
        (_, Some(id)) => (false, ids(id)),
        _ => return Ok(false),
    };
    if wanted.is_empty() {
        anyhow::bail!(
            "no installed title to {}",
            if adding { "add" } else { "remove" }
        );
    }
    let several = wanted.len() > 1;
    for id in &wanted {
        report = if adding {
            steam::add(&steam_lib, steam::resolve(id, &rows)?)
        } else {
            steam::remove(&steam_lib, id)
        };
        if several {
            println!("{id}: {}", summary(&report));
        }
        if matches!(report, Report::SteamRunning | Report::Failed(_)) {
            break;
        }
    }
    let (line, ok) = match &report {
        Report::Added => ("Added. Restart Steam to see it in your library.", true),
        Report::Updated => ("Updated. Restart Steam to see the change.", true),
        Report::AlreadyAdded => ("Already in your Steam library; nothing changed.", true),
        Report::Removed => ("Removed. Restart Steam for it to disappear.", true),
        Report::NotAdded => ("That title has no Steam shortcut; nothing changed.", true),
        Report::SteamRunning => (
            "Steam is running. Close it completely (Steam menu, Exit) and run this again.",
            false,
        ),
        Report::Failed(why) => anyhow::bail!("{why}"),
    };
    println!("{line}");
    if ok {
        Ok(true)
    } else {
        anyhow::bail!("{line}")
    }
}

/// One word for a report, for the lines `all` prints.
fn summary(report: &oag_ui_screens::shell::launcher::steam::Report) -> String {
    use oag_ui_screens::shell::launcher::steam::Report;
    match report {
        Report::Added => "added".into(),
        Report::Updated => "updated".into(),
        Report::AlreadyAdded => "already there".into(),
        Report::Removed => "removed".into(),
        Report::NotAdded => "no shortcut".into(),
        Report::SteamRunning => "Steam is running".into(),
        Report::Failed(why) => format!("failed: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::app::cli::Cli;
    use oag_ui_screens::shell::launcher::{Candidate, State};

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("oag-game").chain(args.iter().copied()))
    }

    fn rows() -> Vec<Candidate> {
        vec![Candidate {
            source: "pulse.chd".into(),
            name: "pulse.chd".into(),
            platform: oag_disc::Platform::Psp,
            serial: None,
            state: State::Playable(oag_pulse::TITLE),
        }]
    }

    #[test]
    fn a_title_id_starts_that_title_without_the_chooser() {
        let cli = parse(&["--launch-title", "wipeout-pulse-psp"]).unwrap();
        assert_eq!(cli.steam.launch_title.as_deref(), Some("wipeout-pulse-psp"));
        assert!(!cli.boot.launcher);
        let mut source = None;
        apply_launch("wipeout-pulse-psp", &rows(), &mut source).unwrap();
        assert_eq!(source.as_deref(), Some("pulse.chd"));
    }

    #[test]
    fn an_unknown_or_empty_id_is_an_error_that_leaves_the_source_alone() {
        for id in ["nope", ""] {
            let mut source = None;
            let err = apply_launch(id, &rows(), &mut source)
                .unwrap_err()
                .to_string();
            assert!(err.contains("wipeout-pulse-psp"), "{err}");
            assert_eq!(source, None);
        }
    }

    #[test]
    fn no_flag_changes_nothing() {
        let cli = parse(&[]).unwrap();
        let mut source = Some("kept".to_string());
        resolve_launch(&cli.steam, &mut source).unwrap();
        assert_eq!(source.as_deref(), Some("kept"));
        assert!(!cli.steam.is_command());
    }

    #[test]
    fn a_title_id_does_not_mix_with_a_named_source_or_the_chooser() {
        assert!(parse(&["--launch-title", "x", "pulse.chd"]).is_err());
        assert!(parse(&["--launch-title", "x", "--launcher"]).is_err());
        assert!(parse(&["--launch-title", "x", "--steam-add", "y"]).is_err());
        assert!(parse(&["--steam-add", "x", "--steam-remove", "y"]).is_err());
    }

    #[test]
    fn the_steam_commands_parse() {
        let cli = parse(&["--steam-add", "x", "--steam-account", "7"]).unwrap();
        assert!(cli.steam.is_command());
        assert_eq!(cli.steam.steam_account, Some(7));
        assert!(parse(&["--steam-list"]).unwrap().steam.is_command());
        let cli = parse(&["--steam-add", "all", "--steam-force"]).unwrap();
        assert!(cli.steam.steam_force);
    }
}
