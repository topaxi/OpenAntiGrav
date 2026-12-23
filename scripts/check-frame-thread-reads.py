#!/usr/bin/env python3
"""A ratchet on disc, archive and file reads outside a worker closure.

A read on the frame thread is a stalled frame. A static check cannot know which
thread a function runs on, so this counts every read call outside the places
that are known to be workers, and freezes the count per file in `BASELINE`. The
runtime counter (`oag_thread::frame`, debug builds) logs the reads the frame
thread really makes (`docs/architecture/frame-thread-reads.md`).

What counts: each `TOKENS` call in the production `.rs` files of `CRATES`, with
comments and string literals dropped. A count may fall, never rise, and a row
above the measured count must be lowered.

What does not count, one rule each:

- **definition**: `fn open_source(` declares a reader, it does not call one;
- **test code**: `#[cfg(test)]` items, `tests/` directories, `tests.rs`,
  `*_tests.rs` and files declared `#[cfg(test)] mod x;`;
- **worker argument**: anything between the parentheses of `spawn(`,
  `spawn_gpu(`, `spawn_scoped(`, `on_big_stack(` or `par_map(` (`Task::spawn` and
  `Prepared::spawn` included);
- **worker file**: `WORKER_FILES`, directories that run wholly on a worker;
- **worker function**: `WORKER_FNS`, a named function a worker calls, in a file
  that mixes worker and frame code.

It is a proxy, not a proof: a read behind a function pointer or trait object, a
read in a crate not listed, and a worker-only helper not named above are all
counted wrongly or missed.

Run: `just check-frame-thread-reads` (no build). `--table` prints the measured
counts, `--list FILE` the counted lines of one file, `--selftest` breaks each
rule on made-up input.
"""

from __future__ import annotations

import importlib.util
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

CRATES = ("game", "raceplay", "sound", "ui", "ui-screens", "hud", "mesh", "mesh-render")

TOKENS = (
    "open_source(",
    "open_title_archives(",
    "with_menu_archives(",
    "open_archives(",
    "load_shell(",
    "Archive::open(",
    "Archives::open(",
    "open_file(",
    "read_entry(",
    "read_name(",
    "read_name_authoring(",
    "read_every_name(",
    "read_following(",
    "read_preceding(",
    "read_hash(",
    "read_path(",
    "read_range_name(",
    "read_loose_file(",
    "peek_name(",
    "read_image(",
    "packs_from_defaults(",
    "read_texture(",
    "read_font(",
    "locate(",
    "std::fs::read",
    "read_to_string(",
    "read_dir(",
    "File::open(",
)

WORKER_FILES = ("crates/raceplay/src/load/",)

# file -> the functions in it that only ever run on a worker. Each name is
# followed by the spawn that reaches it.
WORKER_FNS: dict[str, tuple[str, ...]] = {
    # `games_folder_holds_package`: from `verdict`, which only the `check-files` and `add-game`
    # jobs (`launcher_stage/adding.rs`) call.
    "crates/game/src/launcher/add.rs": ("games_folder_holds_package",),
    # `open`: the closure of the `clip::Player::spawn` in `UnlockMovie::pump`.
    "crates/game/src/unlock_movie.rs": ("open",),
    # `Reader::model`: from `build`, inside `TeamHull::start`'s `team-hull` job
    # (the web build's inline `start` has one thread).
    "crates/game/src/team_hull.rs": ("model",),
    # `Disk`'s reads: only `Scan::start_within`'s `music-folder` task and the
    # song job (`fetch_track`'s `fetch_extra`) reach them.
    "crates/sound/src/folders.rs": ("read_cache", "list_dir", "read"),
    # `read_in`: the `replay-read` job. `files` and `read_head`: from `list` (the
    # `replay-list` job) and from the prune of a `replay-keep` write.
    "crates/game/src/replays.rs": ("read_in", "read_head", "files"),
    # `Inputs::read`, `open` and `read_stats`: the `campaign-read` job.
    "crates/game/src/app/session/campaign_read.rs": ("read", "read_stats", "open"),
    # `load`, `load_flow` and `PureDisc::read`: the `campaign-read` job and the boot
    # (`load_shell`, which a language reload runs on the `shell-reload` job; a still's capture
    # has no frames).
    "crates/game/src/campaign/pure_list.rs": ("load", "load_flow", "read"),
    # `poll` and `read_into`: the `screen-scan` job (and `Catalogue::load` at start-up, before
    # the first frame).
    "crates/game/src/screen.rs": ("poll", "read_into"),
    # `read`: the `disc-data` job.
    "crates/game/src/app/session/disc_data.rs": ("read",),
    # `catalogue`, `catalogue_of` and `plugin_xml`: the `disc-data` job (and the headless
    # `--demo` command line, which has no window and no frames).
    "crates/game/src/title_lists.rs": ("catalogue", "catalogue_of", "plugin_xml"),
    # `fetch_track`: the body of the `RaceJob::spawn` task.
    "crates/sound/src/race_music.rs": ("fetch_track",),
    # `load_streamed_speech` (with its `load_bank_lines`), `read_lines` and `read_stream`: from `banks_and_announcers`, inside
    # the `race-banks` job (`raceplay/src/load/audio.rs`; the web's load already runs on a worker).
    "crates/sound/src/sfx/streamed.rs": (
        "load_streamed_speech",
        "load_bank_lines",
        "read_lines",
        "read_stream",
    ),
}

BASELINE: dict[str, int] = {
    "crates/game/src/app.rs": 1,
    "crates/game/src/app/args.rs": 3,
    "crates/game/src/app/cli/extra.rs": 4,
    "crates/game/src/app/device_loss.rs": 1,
    "crates/game/src/app/from_png.rs": 1,
    "crates/game/src/app/pose.rs": 2,
    "crates/game/src/app/prepare.rs": 2,
    "crates/game/src/app/race_cache.rs": 1,
    "crates/game/src/app/session/endrace/prefetch.rs": 2,
    "crates/game/src/app/session/menu_source.rs": 2,
    "crates/game/src/app/session/picker.rs": 4,
    "crates/game/src/app/session/pilot_editor.rs": 2,
    "crates/game/src/app/session/placeholder.rs": 6,
    "crates/game/src/benchmark.rs": 2,
    "crates/game/src/benchmark/presets.rs": 1,
    "crates/game/src/boot.rs": 4,
    "crates/game/src/boot/campaign2048.rs": 2,
    "crates/game/src/boot/demo_config.rs": 1,
    "crates/game/src/boot/fonts.rs": 6,
    "crates/game/src/boot/fury.rs": 2,
    "crates/game/src/boot/headings.rs": 1,
    "crates/game/src/boot/includes.rs": 1,
    "crates/game/src/boot/movies.rs": 3,
    "crates/game/src/boot/pack_strings.rs": 1,
    "crates/game/src/boot/reveals2048.rs": 3,
    "crates/game/src/boot/roster.rs": 4,
    "crates/game/src/boot/scene.rs": 2,
    "crates/game/src/boot/screens.rs": 9,
    "crates/game/src/boot/sprites.rs": 4,
    "crates/game/src/campaign.rs": 14,
    "crates/game/src/campaign/custom.rs": 1,
    "crates/game/src/campaign/medal_art.rs": 1,
    "crates/game/src/campaign/pure_art.rs": 1,
    "crates/game/src/capture.rs": 1,
    "crates/game/src/capture/disc_screen_page.rs": 3,
    "crates/game/src/capture/menu_page.rs": 2,
    "crates/game/src/capture/preview_pass.rs": 1,
    "crates/game/src/capture/video.rs": 1,
    "crates/game/src/custom_tracks/cache.rs": 1,
    "crates/game/src/endrace.rs": 6,
    "crates/game/src/endrace/pure.rs": 2,
    "crates/game/src/endrace/touch.rs": 1,
    "crates/game/src/flyer.rs": 1,
    "crates/game/src/flyer/shell.rs": 2,
    "crates/game/src/front_end_style.rs": 2,
    "crates/game/src/ghosts.rs": 1,
    "crates/game/src/identity.rs": 1,
    "crates/game/src/loading/assets.rs": 7,
    "crates/game/src/loading/track.rs": 2,
    "crates/game/src/music_state.rs": 1,
    "crates/game/src/prefetch.rs": 1,
    "crates/game/src/preview.rs": 7,
    "crates/game/src/preview/psp2_scene.rs": 5,
    "crates/game/src/preview/track_model.rs": 1,
    "crates/game/src/profile.rs": 2,
    "crates/game/src/race_capture/pose_flaps.rs": 1,
    "crates/game/src/race_capture/pose_lean.rs": 1,
    "crates/game/src/records.rs": 1,
    "crates/game/src/rejoin_record.rs": 1,
    "crates/game/src/rumble.rs": 2,
    "crates/game/src/settings.rs": 1,
    "crates/game/src/sound.rs": 2,
    "crates/game/src/water_setting.rs": 2,
    "crates/mesh/src/mesh.rs": 1,
    "crates/mesh/src/mesh/rcs.rs": 2,
    "crates/mesh-render/src/mesh_render/astc.rs": 1,
    "crates/raceplay/src/adverts.rs": 1,
    "crates/raceplay/src/assets.rs": 9,
    "crates/raceplay/src/breadcrumbs.rs": 2,
    "crates/raceplay/src/catalogue.rs": 3,
    "crates/raceplay/src/catalogue/modes.rs": 1,
    "crates/raceplay/src/demo_overlay.rs": 2,
    "crates/raceplay/src/env_probes.rs": 1,
    "crates/raceplay/src/field.rs": 2,
    "crates/raceplay/src/finished_thrust.rs": 1,
    "crates/raceplay/src/foreign/art.rs": 4,
    "crates/raceplay/src/gantry.rs": 4,
    "crates/raceplay/src/hud.rs": 10,
    "crates/raceplay/src/leach_strip.rs": 1,
    "crates/raceplay/src/load.rs": 2,
    "crates/raceplay/src/missile_smoke.rs": 1,
    "crates/raceplay/src/models.rs": 1,
    "crates/raceplay/src/now_playing.rs": 1,
    "crates/raceplay/src/original_tables.rs": 3,
    "crates/raceplay/src/pilots.rs": 3,
    "crates/raceplay/src/replay/recording.rs": 1,
    "crates/raceplay/src/rocket_smoke.rs": 2,
    "crates/raceplay/src/rumble_library.rs": 2,
    "crates/raceplay/src/score_law.rs": 1,
    "crates/raceplay/src/sh_probes.rs": 1,
    "crates/raceplay/src/shadow.rs": 1,
    "crates/raceplay/src/stages.rs": 1,
    "crates/raceplay/src/taken_effects.rs": 1,
    "crates/raceplay/src/track_panel.rs": 2,
    "crates/raceplay/src/transit.rs": 1,
    "crates/raceplay/src/visibility.rs": 1,
    "crates/raceplay/src/weapons/repulser.rs": 1,
    "crates/raceplay/src/weapons/single_instance.rs": 1,
    "crates/raceplay/src/wingtip.rs": 1,
    "crates/sound/src/hd_mix.rs": 1,
    "crates/sound/src/lib.rs": 2,
    "crates/sound/src/sfx/announcer.rs": 2,
    "crates/sound/src/sfx/banks.rs": 5,
    "crates/sound/src/sfx/name_voice.rs": 1,
    "crates/sound/src/sfx/track.rs": 4,
    "crates/sound/src/sfx/wwise_cues.rs": 2,
    "crates/sound/src/sfx/xfade.rs": 2,
    "crates/ui/src/font.rs": 2,
    "crates/ui/src/language/load.rs": 6,
}


def _wgpu_reach():
    """`check-wgpu-reach.py`'s comment and string blanking and brace matching."""
    spec = importlib.util.spec_from_file_location(
        "oag_wgpu_reach", ROOT / "scripts" / "check-wgpu-reach.py"
    )
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


_REACH = _wgpu_reach()
code_only = _REACH.code_only

TOKEN = re.compile(
    "|".join(
        (r"(?<![A-Za-z0-9_])" if token[0].isalpha() else "") + re.escape(token)
        for token in TOKENS
    )
)
DEFINITION = re.compile(r"\bfn\s+$")
WORKER_CALL = re.compile(r"\b(?:spawn|spawn_gpu|spawn_scoped|on_big_stack|par_map)\s*(?:::\s*<[^()]*>)?\(")
TEST_ATTR = re.compile(r"#\s*\[\s*cfg\s*\(\s*(?:all\s*\(\s*)?test\b[^\]]*\]")
TEST_MOD = re.compile(
    r"#\s*\[\s*cfg\s*\(\s*(?:all\s*\(\s*)?test\b[^\]]*\]\s*"
    r"(?:#\s*\[[^\]]*\]\s*)*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(\w+)\s*;"
)


def matching(text: str, start: int) -> int:
    """The index of the bracket closing the one at `text[start]`."""
    opening = text[start]
    closing = {"{": "}", "(": ")", "[": "]"}[opening]
    depth = 0
    for i in range(start, len(text)):
        if text[i] == opening:
            depth += 1
        elif text[i] == closing:
            depth -= 1
            if depth == 0:
                return i
    return len(text) - 1


def item_body(text: str, start: int) -> tuple[int, int] | None:
    """The brace group of the item starting at `start`, `None` if it ends at `;` first."""
    depth = 0
    for i in range(start, len(text)):
        char = text[i]
        if char in "([":
            depth += 1
        elif char in ")]":
            depth -= 1
        elif depth == 0 and char == ";":
            return None
        elif depth == 0 and char == "{":
            return i, matching(text, i)
    return None


def blank(text: str, spans: list[tuple[int, int]]) -> str:
    out = list(text)
    for start, end in spans:
        for i in range(start, end + 1):
            if out[i] != "\n":
                out[i] = " "
    return "".join(out)


def production(code: str, worker_fns: tuple[str, ...]) -> tuple[str, list[str]]:
    """`code` with everything a rule excludes blanked, and the `worker_fns` not found."""
    spans: list[tuple[int, int]] = []
    for found in TEST_ATTR.finditer(code):
        body = item_body(code, found.end())
        if body:
            spans.append(body)
    for found in WORKER_CALL.finditer(code):
        if DEFINITION.search(code[: found.start()][-16:]):
            continue
        open_paren = found.end() - 1
        spans.append((open_paren, matching(code, open_paren)))
    missing = []
    for name in worker_fns:
        found_any = False
        for found in re.finditer(rf"\bfn\s+{name}\b", code):
            body = item_body(code, found.end())
            if body:
                spans.append(body)
                found_any = True
        if not found_any:
            missing.append(name)
    return blank(code, spans), missing


def hits(source: str, worker_fns: tuple[str, ...] = ()) -> tuple[list[int], list[str]]:
    """(1-based line numbers of counted reads, `worker_fns` not found) in one file."""
    code, missing = production(code_only_keeping_lines(source), worker_fns)
    lines = []
    for found in TOKEN.finditer(code):
        if DEFINITION.search(code[: found.start()][-16:]):
            continue
        lines.append(code.count("\n", 0, found.start()) + 1)
    return lines, missing


def code_only_keeping_lines(source: str) -> str:
    """`code_only` with every dropped newline put back, so line numbers hold."""
    out = []
    at = 0
    while found := _REACH.LITERAL_OR_COMMENT.search(source, at):
        out.append(source[at : found.start()])
        end = found.end()
        if found.group(0) == "/*":
            depth = 1
            while depth and (edge := _REACH.BLOCK_EDGE.search(source, end)):
                depth += 1 if edge.group(0) == "/*" else -1
                end = edge.end()
            if depth:
                end = len(source)
        out.append(" " + "\n" * source.count("\n", found.start(), end))
        at = end
    out.append(source[at:])
    return "".join(out)


def is_test_path(path: str) -> bool:
    parts = path.split("/")
    name = parts[-1]
    return "tests" in parts[:-1] or name == "tests.rs" or name.endswith("_tests.rs")


def test_mod_paths(path: str, source: str) -> list[str]:
    """The files and directories `path` declares as `#[cfg(test)] mod x;`."""
    folder, _, name = path.rpartition("/")
    stem = name.removesuffix(".rs")
    base = folder if stem in ("lib", "main", "mod") else f"{folder}/{stem}"
    out = []
    for found in TEST_MOD.finditer(code_only(source)):
        out += [f"{base}/{found.group(1)}.rs", f"{base}/{found.group(1)}/"]
    return out


def scan(files: dict[str, str], worker_fns: dict[str, tuple[str, ...]]) -> tuple[dict[str, list[int]], list[str]]:
    """Counted lines per file over `files` (repo-relative path to source), and problems."""
    test_only = [p for path, source in files.items() for p in test_mod_paths(path, source)]
    measured: dict[str, list[int]] = {}
    problems: list[str] = []
    seen_fns: set[str] = set()
    for path, source in sorted(files.items()):
        if is_test_path(path) or any(
            path == p or (p.endswith("/") and path.startswith(p)) for p in test_only
        ):
            continue
        if path.startswith(WORKER_FILES):
            continue
        lines, missing = hits(source, worker_fns.get(path, ()))
        seen_fns.add(path)
        problems += [f"{path}: WORKER_FNS names `{name}`, which is not there" for name in missing]
        if lines:
            measured[path] = lines
    problems += [
        f"{path}: has a WORKER_FNS row but is no counted file; delete it."
        for path in sorted(set(worker_fns) - seen_fns)
    ]
    return measured, problems


def count_problems(measured: dict[str, int], baseline: dict[str, int], known: set[str]) -> list[str]:
    problems: list[str] = []
    for path in sorted(measured.keys() | baseline.keys()):
        count, row = measured.get(path, 0), baseline.get(path)
        if row is not None and path not in known:
            problems.append(f"{path}: has a BASELINE row but no such file; delete it.")
        elif count > (row or 0):
            problems.append(
                f"{path}: {count} read call(s) outside a worker, the ceiling is {row or 0}. "
                "Read on a worker, or through what is already prepared; a ceiling is never raised."
            )
        elif row is not None and count < row:
            problems.append(f"{path}: down to {count}; lower its BASELINE row from {row}.")
    return problems


def sources() -> dict[str, str]:
    files: dict[str, str] = {}
    for crate in CRATES:
        directory = ROOT / "crates" / crate / "src"
        for path in sorted(directory.rglob("*.rs")):
            files[path.relative_to(ROOT).as_posix()] = path.read_text(encoding="utf-8")
    return files


def selftest() -> None:
    def count(source: str, fns: tuple[str, ...] = ()) -> int:
        return len(hits(source, fns)[0])

    silent = [
        "// open_source(a)\n/// open_source(b)\nfn f() {}",
        "/* open_source(a) /* read_name(b) */ */ fn f() {}",
        'const A: &str = "open_source(a)";',
        "pub fn open_source(a: &str) {}\nfn read_name(b: u8) {}",
        "#[cfg(test)]\nmod tests {\n    fn f() { open_source(a); }\n}",
        "#[cfg(all(test, unix))]\nfn f() { open_source(a); }",
        'fn f() { Task::spawn("a", move || open_source(a)); }',
        'fn f() { oag_thread::Task::spawn("a", move || { let x = open_source(a); }); }',
        "fn f() { std::thread::spawn(|| File::open(p)); }",
        'fn f() { Prepared::spawn_gpu("a", move || open_source(a)); }',
        "fn f() { scope.spawn_scoped(s, move || read_dir(p)); }",
        'fn f() { on_big_stack("a", || Archive::open(p)); }',
        "fn f() { oag_thread::par_map(&items, |i| archives.read_name(i)); }",
        "fn f() { reopen_source(a); }",
    ]
    for source in silent:
        assert count(source) == 0, source
    counted = [
        "fn f() { open_source(a); }",
        "fn f() { x.with_menu_archives(|a| a.read_name(n)); }",
        "fn f() { oag_assets::Archive::open(p); std::fs::read(p); profile::read_to_string(p); }",
        'fn f() { Task::spawn("a", g); open_source(a); }',
        "#[cfg(test)]\nmod tests;\nfn f() { open_source(a); }",
        "fn spawn(x: u8) { open_source(a); }",
        "#[cfg(any(test, debug_assertions))]\nfn f() { open_source(a); }",
    ]
    for source, expected in zip(counted, [1, 2, 3, 1, 1, 1, 1]):
        assert count(source) == expected, (source, count(source))
    mixed = "impl R {\n    fn run(&self) { open_source(a); }\n    fn frame(&self) { open_source(b); }\n}"
    assert hits(mixed, ("run",)) == ([3], [])
    assert hits(mixed, ("gone",))[1] == ["gone"]
    assert hits("fn f() {}\n/* a\nb */\nfn g() { open_source(a); }")[0] == [4]
    files = {
        "crates/game/src/a.rs": "#[cfg(test)]\nmod helpers;\nfn f() { open_source(a); }",
        "crates/game/src/a/helpers.rs": "fn f() { open_source(a); }",
        "crates/game/src/tests.rs": "fn f() { open_source(a); }",
        "crates/game/src/b_tests.rs": "fn f() { open_source(a); }",
        "crates/game/src/tests/c.rs": "fn f() { open_source(a); }",
        "crates/raceplay/src/load/d.rs": "fn f() { open_source(a); }",
    }
    measured, problems = scan(files, {})
    assert list(measured) == ["crates/game/src/a.rs"] and not problems, (measured, problems)
    assert scan(files, {"crates/game/src/a.rs": ("nope",)})[1]
    assert scan(files, {"crates/game/src/gone.rs": ("f",)})[1]
    known = {"a", "b", "c"}
    assert not count_problems({"a": 2}, {"a": 2, "b": 0}, known)
    assert len(count_problems({"a": 3, "b": 1}, {"a": 2, "c": 2, "gone": 1}, known)) == 4
    print("check-frame-thread-reads: selftest ok")


def main() -> int:
    args = sys.argv[1:]
    if "--selftest" in args:
        selftest()
        return 0
    files = sources()
    measured, problems = scan(files, WORKER_FNS)
    if "--list" in args:
        path = args[args.index("--list") + 1]
        text = files[path].splitlines()
        for line in measured.get(path, []):
            print(f"{path}:{line}: {text[line - 1].strip()}")
        return 0
    counts = {path: len(lines) for path, lines in measured.items()}
    if "--table" in args:
        for path, count in sorted(counts.items()):
            print(f'    "{path}": {count},')
        print(f"# {sum(counts.values())} in {len(counts)} file(s)")
        return 0
    problems += count_problems(counts, BASELINE, set(files))
    if problems:
        print("check-frame-thread-reads: reads outside a worker may only shrink\n", file=sys.stderr)
        print("\n".join(f"  {line}" for line in problems), file=sys.stderr)
        return 1
    print(f"OK: {sum(counts.values())} read call(s) outside a worker in {len(counts)} file(s), none grown")
    return 0


if __name__ == "__main__":
    sys.exit(main())
