//! Where the game comes from and the boot movie.

/// Where the game comes from and the boot movie.
#[derive(clap::Args, Debug)]
pub(crate) struct BootArgs {
    /// Your game: a disc image (`.chd` or `.iso`, for Pulse, Pure or HD/Fury),
    /// or an unpacked folder (2048 or Omega, from their `.pkg`s), for example
    /// `data/images/pulse-psp-eu.chd`. See `oag_assets::Layout`.
    ///
    /// Left out, it is searched for: `data/images/` in the current directory,
    /// then beside the program (AppImage or executable), then
    /// `<data dir>/oag/images`. Europe is opened before the USA; name the USA
    /// one here to play it. `$OAG_IMAGE` short-circuits the search, and finding
    /// more than one title opens the chooser - see `--launcher`.
    pub(crate) source: Option<String>,

    /// Show the disc chooser, even when a source would resolve on its own.
    ///
    /// Without this the chooser appears only when nothing named a source and
    /// the search path holds more than one image; one image boots straight in,
    /// as it always did. With it the screen is shown for a single image too.
    ///
    /// **It lists the search path, and only the search path.** A source named
    /// on the command line, in `$OAG_IMAGE` or in `settings.toml` is not a row:
    /// this is how to reach something *other* than the one configured, not a
    /// list of everything reachable. An empty search path is still the ordinary
    /// "no disc image found" error rather than an empty screen.
    ///
    /// Needs a window: `--race`, `--dry-run` and `--screenshot` all name their
    /// own source and are refused. `--drive` can walk it, with no window.
    #[arg(long)]
    pub(crate) launcher: bool,

    /// Show the chooser as a list of every disc image (platform, serial, file
    /// name) instead of one card per title, for this run. `[launcher] style =
    /// "list"` in settings.toml does the same for every run.
    #[arg(long)]
    pub(crate) launcher_list: bool,

    /// Which movie to play: an archive entry name, or `hash:XXXXXXXX` for one of
    /// the reels whose name is not recovered.
    ///
    /// Defaults to `Data\Movies\Intro.PMF`, which is what the `LogoFMV` screen
    /// plays and the only movie the disc's own boot opens, or to the European
    /// cut of the dev/pub reel under `--reel`.
    #[arg(long)]
    pub(crate) movie: Option<String>,

    /// Boot into `Intro Screen->IntroMovie1` instead of `LogoFMV`.
    ///
    /// The code-side state with the frame-counted holds at 144, 231 and 260,
    /// playing the 260-frame dev/pub reel those counters describe. The disc's
    /// own boot never enters it - see `docs/architecture/frontend-boot.md` - so
    /// this is a way to watch a real, evidenced code path, not the boot order.
    #[arg(long)]
    pub(crate) reel: bool,

    /// Play only the first this many frames of the movie, rather than all of
    /// them. `--movie-frames 261` is enough for the reel leg.
    #[arg(long)]
    pub(crate) movie_frames: Option<usize>,

    /// Do not decode the movie's picture at all. The sequence still plays,
    /// without a picture.
    #[arg(long)]
    pub(crate) no_video: bool,

    /// Where a movie's files go: the copy a container-hosted audio track is
    /// decoded from, and the `ffmpeg` executable's input on a build that has no
    /// decoder of its own.
    #[arg(long)]
    pub(crate) cache: Option<std::path::PathBuf>,

    /// Convert every sound on the disc up front, on a background thread,
    /// instead of one at a time on first use. Movies are not converted: they
    /// decode as they play.
    ///
    /// **Off by default.** Converting lazily is what makes a cold boot fast;
    /// this is the opposite trade, taken once. Measured on this workspace:
    /// 5.5 s for all 93 ATRAC3+ streams.
    ///
    /// The game boots and runs normally while it happens, and progress goes to
    /// stdout. Interrupting is safe: the cache is keyed by content, so the
    /// next run picks up whatever finished. With `--dry-run` it is the whole run, no window: `crate::prefetch`.
    #[arg(long)]
    pub(crate) prefetch: bool,
}
