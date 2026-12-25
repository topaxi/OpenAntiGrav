//! Reports and one-off actions that run in place of the game.

/// Reports and one-off actions that run in place of the game.
#[derive(clap::Args, Debug)]
pub(crate) struct DiagnosticsArgs {
    /// Show the language picker even when a language is already chosen.
    ///
    /// Without this the picker is skipped once `settings.toml` names a
    /// language, which is what a player wants and what makes the second run
    /// shorter than the first.
    #[arg(long)]
    pub(crate) pick_language: bool,

    /// Show the boot notices (an encrypted Pure DLC pack, for one) in a run that skips them.
    ///
    /// A run nobody answers (`--drive`, `--script`, `--benchmark`, `--demo`,
    /// `--replay-png`, `--measure-race-load`) never waits on a notice; a drive script that tests
    /// one turns it on with this and presses its buttons (`docs/architecture/menus.md`, "Boot
    /// notices").
    #[arg(long)]
    pub(crate) boot_notice: bool,

    /// Print every state transition as it happens, exits included.
    #[arg(long)]
    pub(crate) trace: bool,

    /// Report what was loaded and exit, without rendering. With `--prefetch`: convert everything, write the cache manifest, then exit.
    #[arg(long)]
    pub(crate) dry_run: bool,

    /// Print each connected pad's button presses with the value `[controls.music]` takes for them
    /// (a button name, or `raw:CODE`), until stopped with Ctrl-C. Opens no window and no audio.
    /// See docs/tools/oag-game.md, "Music controls in a race".
    #[arg(long, conflicts_with_all = ["race", "screenshot", "dry_run", "trace_out", "launcher", "drive", "drive_file"])]
    pub(crate) probe_pad: bool,

    /// Write a team's own hull textures as a player-skin picture to start painting from, then
    /// exit: `<TEAM>-skin.png` in the working folder, or `--skin-template-out`. TEAM is the
    /// name the game shows, such as "AG Systems"; on Pure, "AG Systems/classic" asks for the
    /// Classic league's hull. See docs/gameplay/player-skins.md.
    #[arg(long, value_name = "TEAM", conflicts_with_all = ["race", "screenshot", "dry_run", "trace_out", "launcher", "drive", "drive_file"])]
    pub(crate) skin_template: Option<String>,

    /// Write the info file beside a skin picture into the picture itself, then exit. See
    /// docs/gameplay/player-skins.md, "One file".
    #[arg(long, value_name = "PNG", conflicts_with_all = ["race", "screenshot", "dry_run", "trace_out", "launcher", "drive", "drive_file", "skin_template"])]
    pub(crate) skin_pack: Option<std::path::PathBuf>,

    /// Where `--skin-template` writes.
    #[arg(long, value_name = "PNG", requires = "skin_template")]
    pub(crate) skin_template_out: Option<std::path::PathBuf>,
}
