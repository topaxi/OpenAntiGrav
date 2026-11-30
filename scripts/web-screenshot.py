#!/usr/bin/env python3
"""Boots the web build in headless Chromium on a disc image and screenshots it.

    uv run --with playwright python3 scripts/web-screenshot.py \\
        --dist target/web/dist --image data/images/pulse-psp-eu.chd \\
        --out data/web-shots --at 5,10,15 [--press Enter@12] [--pick 30] [--eval JS@20] [--grant clipboard-read@40] [--port 8000] [--software] [--resize 1280x720@12]

Serves `--dist` on 127.0.0.1, opens it in Chromium with WebGPU enabled
(`--chromium` names the binary, `/usr/bin/chromium` by default; Playwright's
own build has no WebGPU on Linux), hands the image to the page's file input
(`--also FILE` picks more files with it, a package's patch;
`--pick-file FILE@SECONDS` picks one on its own later), and writes `<out>/<seconds>s.png` at each `--at` time after the pick.
`--press KEY@SECONDS` presses a key into the canvas; `--down`/`--up KEY@SECONDS`
hold one and let it go (Playwright key names: `x`, `Enter`, `Space`, `ArrowLeft`).
`--click X,Y@SECONDS` clicks the mouse at a viewport position.
`--fps SECONDS` counts animation frames for that long at the end. The page's console goes to
stdout. The browser is muted. `--url` drives a page some other server already
serves (`npx wrangler pages dev`, which sends the Cloudflare `_headers`) instead
of serving `--dist`. `--audio-wav FILE` records `--audio-seconds` of exactly
what the page's audio worklet outputs (the page's `?audiotap=`), from its first
quantum, and writes it as a 32-bit float WAV with the worklet's under-run count;
the browser stays muted throughout. See docs/tools/web.md.
"""

from __future__ import annotations

import argparse
import base64
import http.server
import struct
import sys
import threading
import time
from pathlib import Path

from playwright.sync_api import sync_playwright

FLAGS = [
    "--enable-unsafe-webgpu",
    "--enable-features=Vulkan,WebGPU",
    "--use-angle=vulkan",
    "--ignore-gpu-blocklist",
    "--mute-audio",
    # No audio device at all: Chromium renders to a fake sink, which still
    # drives an AudioWorklet, so nothing reaches the host's sound server.
    "--disable-audio-output",
]


# Firefox on Linux ships WebGPU off; these two prefs turn it on (Firefox 155,
# 2026-10-09: a hardware adapter in headless mode). Muted like Chromium.
FIREFOX_PREFS = {
    "dom.webgpu.enabled": True,
    "gfx.webgpu.ignore-blocklist": True,
    "media.volume_scale": "0.0",
}


# `--software`: a CPU adapter that presents (swiftshader through Vulkan).
# `--software bare`: only `--use-webgpu-adapter=swiftshader`, which hands out
# the same `(cpu)` adapter but never presents the canvas (it stays white) and
# is where the grade buffer's `mappedAtCreation` RangeError reproduced.
SOFTWARE_FLAGS = {
    "vulkan": [
        "--enable-unsafe-webgpu",
        "--enable-features=Vulkan",
        "--use-vulkan=swiftshader",
        "--enable-unsafe-swiftshader",
        "--use-webgpu-adapter=swiftshader",
        "--mute-audio",
    # No audio device at all: Chromium renders to a fake sink, which still
    # drives an AudioWorklet, so nothing reaches the host's sound server.
    "--disable-audio-output",
    ],
    "bare": [
        "--enable-unsafe-webgpu",
        "--use-webgpu-adapter=swiftshader",
        "--mute-audio",
    # No audio device at all: Chromium renders to a fake sink, which still
    # drives an AudioWorklet, so nothing reaches the host's sound server.
    "--disable-audio-output",
    ],
}


def serve(directory: Path, port: int, isolated: bool = True) -> http.server.ThreadingHTTPServer:
    # The same server `just web --serve` runs, COOP/COEP included.
    sys.path.insert(0, str(Path(__file__).parent))
    import importlib

    server = importlib.import_module("serve-web").server(directory, port, isolated)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def write_tap(tap: dict, path: Path) -> None:
    """Writes the page's audio tap (interleaved stereo f32) as a float WAV."""
    data = base64.b64decode(tap["samples"])
    rate = int(tap["rate"])
    header = b"RIFF" + struct.pack("<I", 36 + len(data)) + b"WAVE"
    header += b"fmt " + struct.pack("<IHHIIHH", 16, 3, 2, rate, rate * 8, 8, 32)
    header += b"data" + struct.pack("<I", len(data))
    path.write_bytes(header + data)
    seconds = len(data) / 8 / rate if rate else 0.0
    print(
        f"audio: wrote {path}, {seconds:.2f} s at {rate} Hz (complete: {tap['done']}), "
        f"{tap['underruns']} under-run(s) in {tap['quanta']} quanta, "
        f"context {tap['state']} at {tap['currentTime']:.2f} s",
        flush=True,
    )


DROP_JS = """(names) => {
    const input = document.getElementById("oag-drop-files");
    const transfer = new DataTransfer();
    for (const file of input.files) if (names.includes(file.name)) transfer.items.add(file);
    for (const type of ["dragenter", "dragover", "drop"]) {
        document.body.dispatchEvent(new DragEvent(type, {
            dataTransfer: transfer, bubbles: true, cancelable: true }));
    }
}"""


def key_hex_text(path: Path) -> str:
    raw = path.read_bytes()
    return raw.hex() if len(raw) == 16 else raw.decode().strip()


def report_profile(session, path: Path) -> None:
    """Stops a CDP profile, writes it, and prints the heaviest functions by self time."""
    import json

    profile = session.send("Profiler.stop")["profile"]
    path.write_text(json.dumps(profile))
    nodes = {n["id"]: n for n in profile["nodes"]}
    self_us: dict[str, float] = {}
    deltas = profile["timeDeltas"]
    for node_id, delta in zip(profile["samples"], deltas):
        frame = nodes[node_id]["callFrame"]
        name = f"{frame['functionName'] or '(anonymous)'} {frame['url'].rsplit('/', 1)[-1]}"
        self_us[name] = self_us.get(name, 0.0) + delta
    total = sum(self_us.values()) or 1.0
    print(f"profile {path}: {total / 1000:.0f} ms sampled", flush=True)
    for name, us in sorted(self_us.items(), key=lambda kv: -kv[1])[:25]:
        print(f"  {us / 1000:8.1f} ms {100 * us / total:5.1f}%  {name[:110]}", flush=True)


def deliver(page, args) -> None:
    """Hands the image (and the key, by --key-mode) to the page."""
    if args.truncate is not None:
        # A cut-short copy of the image under its own name (a damaged download).
        with args.image.open("rb") as f:
            cut = f.read(args.truncate)
        page.set_input_files("#file", files=[{
            "name": args.image.name, "mimeType": "application/octet-stream", "buffer": cut}])
        print(f"handed {args.truncate} bytes of {args.image.name}", flush=True)
        return
    mode = args.key_mode if args.key or args.key_mode == "drop-image" else "none"
    if mode in ("drop", "drop-image", "key-first"):
        # A real drop needs real File objects: a hidden input yields them.
        page.evaluate(
            "() => { const i = document.createElement('input'); i.type = 'file';"
            " i.multiple = true; i.id = 'oag-drop-files'; i.hidden = true;"
            " document.body.append(i); }"
        )
        files = [args.image] + ([args.key] if mode == "drop" else [])
        if mode == "key-first":
            files = [args.key, args.image]
        page.set_input_files("#oag-drop-files", [str(f) for f in files])
        # key-first drops one file, waits, then the next.
        batches = [[f] for f in files] if mode == "key-first" else [files]
        for batch in batches:
            page.evaluate(DROP_JS, [f.name for f in batch])
            print(f"dropped {[f.name for f in batch]}", flush=True)
            page.wait_for_timeout(1500)
        return
    page.set_input_files("#file", [str(args.image), *map(str, args.also)])
    if mode == "pick":
        page.wait_for_selector("#keybox", state="visible", timeout=60000)
        page.screenshot(path=str(args.out / "keybox.png"))
        page.set_input_files("#keyfile", str(args.key))
    elif mode == "hex":
        page.wait_for_selector("#keybox", state="visible", timeout=60000)
        page.screenshot(path=str(args.out / "keybox.png"))
        page.fill("#keyhex", key_hex_text(args.key))
        page.screenshot(path=str(args.out / "keybox-filled.png"))
        page.click("#keygo")


def check_fault(page, args, console_errors: list[str], page_errors: list[str]) -> None:
    """Fails unless the page shows one report of the expected kind and nothing cascaded."""
    try:
        page.wait_for_selector("#oag-fault", timeout=30000)
    except Exception:  # noqa: BLE001 - reported below with the screenshot
        pass
    page.wait_for_timeout(1500)  # a cascade, if any, arrives after the first report
    kinds = page.evaluate("[...document.querySelectorAll('#oag-fault')].map(n => n.dataset.kind)")
    page.screenshot(path=str(args.out / "fault.png"))
    shown = page.evaluate("window.oagLastFault ? window.oagLastFault.text : ''")
    (args.out / "fault-details.txt").write_text(shown)
    title = page.evaluate("document.querySelector('#oag-fault h2')?.textContent ?? ''")
    print(f"report: kinds={kinds} title={title!r}", flush=True)
    problems = []
    if kinds != [args.expect_fault]:
        problems.append(f"expected one report of kind {args.expect_fault!r}, found {kinds}")
    ours = [line for line in console_errors if line.startswith("oag:")]
    if len(ours) != args.expect_reports:
        problems.append(f"expected {args.expect_reports} `oag:` console error(s), found {len(ours)}")
    if page_errors:
        problems.append(f"{len(page_errors)} uncaught page error(s): {page_errors[0]}")
    for line in console_errors:
        if not line.startswith("oag:"):
            print(f"other console error: {line[:160]}", flush=True)
    if problems:
        sys.exit("; ".join(problems))


def check_clean(page, args, console_errors: list[str], page_errors: list[str]) -> None:
    """Fails unless the page still draws and shows no report: a frozen page's screenshot times out."""
    page.screenshot(path=str(args.out / "clean.png"), timeout=15000)
    kinds = page.evaluate("[...document.querySelectorAll('#oag-fault')].map(n => n.dataset.kind)")
    problems = []
    if kinds:
        problems.append(f"expected no report, found {kinds}")
    ours = [line for line in console_errors if line.startswith("oag:")]
    if ours:
        problems.append(f"{len(ours)} `oag:` console error(s): {ours[0][:160]}")
    if page_errors:
        problems.append(f"{len(page_errors)} uncaught page error(s): {page_errors[0]}")
    if args.expect_saved:
        saved = page.evaluate("localStorage.getItem('oag:/config/oag/settings.toml') ?? ''")
        lines = {line.strip() for line in saved.splitlines()}
        missing = [line for line in args.expect_saved if line not in lines]
        if missing:
            problems.append(f"the saved settings lack {missing}: a key press missed its row")
    if problems:
        sys.exit("; ".join(problems))
    print("clean: the page draws, no report", flush=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--dist", type=Path, default=Path("target/web/dist"))
    parser.add_argument("--image", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument(
        "--also", type=Path, action="append", default=[],
        help="a file picked together with --image (a package's patch or DLC), repeatable",
    )
    parser.add_argument(
        "--pick-file", action="append", default=[], metavar="FILE@SECONDS",
        help="hand the page's file input this one file then, on its own; repeatable",
    )
    parser.add_argument("--at", default="5,10,15")
    parser.add_argument("--press", action="append", default=[])
    parser.add_argument("--down", action="append", default=[])
    parser.add_argument("--up", action="append", default=[])
    parser.add_argument("--click", action="append", default=[])
    parser.add_argument(
        "--swipe", action="append", default=[],
        help="X0,Y0,X1,Y1,MS@T: one finger from (X0,Y0) to (X1,Y1) over MS ms, lifted at the end",
    )
    parser.add_argument(
        "--tap", action="append", default=[], help="X,Y@T: one finger down and up in place",
    )
    parser.add_argument(
        "--resize",
        action="append",
        default=[],
        help="WxH@SECONDS: resize the viewport (a window resize, which rebuilds the output target)",
    )
    parser.add_argument(
        "--reload",
        action="append",
        default=[],
        help="SECONDS: reload the page then (leaving mid-load, say); repeatable",
    )
    parser.add_argument(
        "--pick",
        action="append",
        default=[],
        help="SECONDS: hand the image to the page's file input again then (after a quit reloads it)",
    )
    parser.add_argument(
        "--eval",
        action="append",
        default=[],
        help="JS@SECONDS: evaluate JS in the page then and print the result",
    )
    parser.add_argument(
        "--grant",
        action="append",
        default=[],
        metavar="PERMISSION",
        help="grant a Chromium permission to the page, repeatable, from the start or at "
        "PERMISSION@SECONDS. `clipboard-read@T`, after the COPY press, lets --eval read back "
        "what the page wrote with no permission of its own",
    )
    parser.add_argument("--fps", type=float, default=0.0)
    parser.add_argument(
        "--stalls",
        type=float,
        default=0.0,
        help="MS: at the end, list every gap between animation frames longer than this",
    )
    parser.add_argument(
        "--profile",
        action="append",
        default=[],
        metavar="FROM-TO",
        help="Chromium only: a CPU profile of the page's thread between these seconds after "
        "the pick, its 25 heaviest functions by self time printed (and <out>/profile-FROM.cpuprofile "
        "written). Wants a module with names: build with OAG_WEB_NO_OPT=1",
    )
    parser.add_argument("--log", default="", help="the page's ?log= level")
    parser.add_argument("--read", default="", help="the page's ?read= (memory: no slices)")
    parser.add_argument(
        "--key", type=Path, help="the disc key file of an encrypted PS3 image (data/ only, never committed)"
    )
    parser.add_argument(
        "--key-mode",
        choices=("pick", "drop", "hex", "drop-image", "key-first", "none"),
        default="none",
        help="how --key reaches the page: pick (the key file input after the image), "
        "drop (both files dropped at once), hex (its digits typed into the field), "
        "drop-image (the image alone dropped, --key not needed), "
        "key-first (the key alone dropped, then the image), none (the image alone, through its input)",
    )
    parser.add_argument("--port", type=int, default=8000)
    parser.add_argument(
        "--expect-fault",
        metavar="KIND",
        help="the run must end with the page's one error report of this kind (web/fault.js, "
        "the overlay's data-kind), exactly one `oag:` console error and no uncaught page error; "
        "writes <out>/fault.png and <out>/fault-details.txt. Then `uncaught page error` is "
        "the failure, not the expected outcome",
    )
    parser.add_argument(
        "--expect-clean", action="store_true",
        help="the run must end with the page still drawing (a screenshot within 15 s), no report "
        "on the page, no `oag:` console error and no uncaught page error; writes <out>/clean.png",
    )
    parser.add_argument(
        "--expect-saved", action="append", default=[], metavar="LINE",
        help="with --expect-clean: a line the saved settings.toml (`localStorage`) must hold at the "
        "end, such as `screen_filter = \"psp-3000\"`; repeatable. Proves a menu walk landed",
    )
    parser.add_argument(
        "--expect-reports", type=int, default=1,
        help="with --expect-fault: how many `oag:` console errors (reports) the run may raise; "
        "2 for a notice followed by the failure that replaces it",
    )
    parser.add_argument(
        "--no-isolation", action="store_true",
        help="serve without COOP/COEP, the page a host that drops them gets",
    )
    parser.add_argument(
        "--plain", action="store_true",
        help="launch the browser as a player's would be with no WebGPU switches: Chromium on Linux "
        "then has navigator.gpu and no adapter, Firefox has no navigator.gpu",
    )
    parser.add_argument(
        "--lose-image", type=float, metavar="SECONDS",
        help="delete --image then, so the browser's later reads of it fail "
        "(a file that went away under the page); refuses anything under data/images",
    )
    parser.add_argument(
        "--init-script", action="append", default=[],
        help="JS run in the page before its own scripts, repeatable "
        "(delete navigator.gpu, make requestAdapter() resolve null)",
    )
    parser.add_argument(
        "--block", action="append", default=[], metavar="GLOB",
        help="fail every request whose URL matches this glob (a missing module), repeatable",
    )
    parser.add_argument(
        "--truncate", type=int, metavar="BYTES",
        help="hand the page only the first BYTES of --image, under its own name",
    )
    parser.add_argument(
        "--crash-gpu", type=float, metavar="SECONDS",
        help="Chromium: crash the browser's GPU process then (Browser.crashGpuProcess), a real lost device",
    )
    parser.add_argument("--url", default="", help="a page already served elsewhere")
    parser.add_argument("--size", default="960x544")
    parser.add_argument("--dpr", type=float, default=1.0, help="the page's devicePixelRatio")
    parser.add_argument(
        "--software",
        nargs="?",
        const="vulkan",
        choices=sorted(SOFTWARE_FLAGS),
        help="force WebGPU's software (swiftshader) adapter, the CPU path of docs/tools/web.md; the "
        "page's notice about it keeps keys from the game until --eval 'oagDismissFault()@N'",
    )
    parser.add_argument(
        "--flag",
        action="append",
        default=[],
        help="an extra Chromium flag, repeatable (added after the default or --software set)",
    )
    parser.add_argument("--chromium", default="/usr/bin/chromium")
    parser.add_argument("--audio-wav", type=Path, help="write what the audio worklet output here")
    parser.add_argument("--audio-seconds", type=float, default=30.0)
    parser.add_argument(
        "--browser",
        choices=("chromium", "firefox"),
        default="chromium",
        help="firefox: Playwright's own build, WebGPU switched on by pref",
    )
    args = parser.parse_args()
    # Firefox has no fake audio sink: its stream would reach the host's sound
    # server, muted only by volume. So it runs silent, and records nothing.
    if args.browser == "firefox" and args.audio_wav:
        parser.error("--audio-wav needs Chromium's fake audio sink; Firefox has none")

    shots = sorted(float(t) for t in args.at.split(","))
    def keyed(specs: list[str], kind: str) -> list[tuple[float, str, str]]:
        return [(float(at), kind, key) for key, at in (s.rsplit("@", 1) for s in specs)]

    keys = (
        keyed(args.press, "press")
        + keyed(args.down, "down")
        + keyed(args.up, "up")
        + keyed(args.click, "click")
        + keyed(args.swipe, "swipe")
        + keyed(args.tap, "tap")
        + keyed(args.resize, "resize")
        + [(float(at), "reload", "") for at in args.reload]
        + [(float(at), "pick", "") for at in args.pick]
        + keyed(args.pick_file, "pickfile")
        + ([(args.crash_gpu, "crashgpu", "")] if args.crash_gpu is not None else [])
        + ([(args.lose_image, "lose", "")] if args.lose_image is not None else [])
        + [(float(at), "grant", p) for p, at in (g.split("@") for g in args.grant if "@" in g)]
        + keyed(args.eval, "eval")
        + [(float(w.split("-")[0]), "profstart", w) for w in args.profile]
        + [(float(w.split("-")[1]), "profstop", w) for w in args.profile]
    )
    width, height = (int(v) for v in args.size.split("x"))
    args.out.mkdir(parents=True, exist_ok=True)
    server = None if args.url else serve(args.dist, args.port, not args.no_isolation)
    page_errors: list[str] = []
    url = args.url or f"http://127.0.0.1:{args.port}/"
    try:
        with sync_playwright() as p:
            if args.browser == "firefox":
                prefs = {"media.volume_scale": "0.0"} if args.plain else FIREFOX_PREFS
                browser = p.firefox.launch(headless=True, firefox_user_prefs=prefs)
            else:
                flags = ["--mute-audio", "--disable-audio-output"] if args.plain else (
                    SOFTWARE_FLAGS[args.software] if args.software else FLAGS)
                if args.dpr != 1.0:
                    # Playwright's emulated ratio leaves `devicePixelContentBoxSize`, which
                    # sizes the canvas, in CSS pixels while pointer positions are scaled.
                    flags = flags + [f"--force-device-scale-factor={args.dpr:g}"]
                browser = p.chromium.launch(
                    executable_path=args.chromium, headless=True, args=flags + args.flag,
                )
            page = browser.new_page(
                viewport={"width": width, "height": height}, device_scale_factor=args.dpr
            )
            early = [g for g in args.grant if "@" not in g]
            if early:
                page.context.grant_permissions(early)
            if args.stalls > 0:
                # Every animation frame's time, from before the page's own
                # script runs: a gap is the page's thread busy, a load stall.
                page.add_init_script(
                    "window.oagFrames = []; const tick = (t) => {"
                    " window.oagFrames.push(t); requestAnimationFrame(tick); };"
                    " requestAnimationFrame(tick);"
                )
            console_errors: list[str] = []

            def console_line(message) -> None:
                print(f"console.{message.type}: {message.text}", flush=True)
                if message.type == "error":
                    console_errors.append(message.text)

            page.on("console", console_line)
            for script in args.init_script:
                page.add_init_script(script)
            for pattern in args.block:
                page.route(pattern, lambda route: route.abort())
            # The stack names the wasm function a trap is in (a module built without
            # wasm-opt keeps its names, `OAG_WEB_NO_OPT=1`). Any uncaught error
            # fails the run, so a trapped boot is never a green walk.
            def page_error(error) -> None:
                page_errors.append(str(error))
                print(f"pageerror: {error}\n{error.stack or ''}", flush=True)

            page.on("pageerror", page_error)
            query = "&".join(q for q in (
                args.log and f"log={args.log}",
                args.read and f"read={args.read}",
                args.audio_wav and f"audiotap={args.audio_seconds:g}",
                args.browser == "firefox" and "audio=off",
            ) if q)
            page.goto(url + (f"?{query}" if query else ""))
            print("webgpu:", page.evaluate("!!navigator.gpu"), flush=True)
            print("crossOriginIsolated:", page.evaluate("crossOriginIsolated"), flush=True)
            page.screenshot(path=str(args.out / "picker.png"))
            deliver(page, args)
            start = time.monotonic()
            picked = page.evaluate("performance.now()")
            events = [(t, "shot", "") for t in shots] + keys
            profiles: dict = {}
            for at, kind, key in sorted(events, key=lambda e: e[0]):
                wait = at - (time.monotonic() - start)
                if wait > 0:
                    page.wait_for_timeout(wait * 1000)
                if kind == "shot":
                    path = args.out / f"{at:g}s.png"
                    page.screenshot(path=str(path))
                    print(f"wrote {path}", flush=True)
                elif kind == "profstart":
                    prof = page.context.new_cdp_session(page)
                    prof.send("Profiler.enable")
                    prof.send("Profiler.setSamplingInterval", {"interval": 200})
                    prof.send("Profiler.start")
                    profiles[key] = prof
                elif kind == "profstop":
                    report_profile(profiles.pop(key), args.out / f"profile-{key}.cpuprofile")
                elif kind == "reload":
                    page.reload(wait_until="commit", timeout=60000)
                    print(f"reloaded at {at:g}s", flush=True)
                elif kind == "pick":
                    page.wait_for_selector("#file", state="attached")
                    page.set_input_files("#file", str(args.image))
                    print(f"picked again at {at:g}s", flush=True)
                elif kind == "pickfile":
                    page.set_input_files("#file", key)
                    print(f"picked {Path(key).name} at {at:g}s", flush=True)
                elif kind == "lose":
                    if "data/images" in str(args.image.resolve()):
                        sys.exit("--lose-image deletes the file: give it a copy, not data/images")
                    args.image.unlink()
                    print(f"deleted {args.image.name} at {at:g}s", flush=True)
                elif kind == "crashgpu":
                    browser.new_browser_cdp_session().send("Browser.crashGpuProcess")
                    print(f"crashed the GPU process at {at:g}s", flush=True)
                elif kind == "grant":
                    page.context.grant_permissions([key])
                    print(f"granted {key} at {at:g}s", flush=True)
                elif kind == "eval":
                    print(f"eval {key!r} at {at:g}s: {page.evaluate(key)}", flush=True)
                elif kind == "resize":
                    w, h = (int(v) for v in key.split("x"))
                    page.set_viewport_size({"width": w, "height": h})
                    print(f"resized {w}x{h} at {at:g}s", flush=True)
                elif kind in ("swipe", "tap"):
                    # A real touch through the page's input pipeline, which
                    # Chromium turns into `pointerType: touch` pointer events,
                    # the ones winit reports as `WindowEvent::Touch`.
                    cdp = page.context.new_cdp_session(page)
                    cdp.send("Emulation.setTouchEmulationEnabled", {"enabled": True, "maxTouchPoints": 1})
                    if kind == "tap":
                        x0, y0 = (float(v) for v in key.split(","))
                        x1, y1, ms = x0, y0, 60.0
                    else:
                        x0, y0, x1, y1, ms = (float(v) for v in key.split(","))
                    touch = lambda kind_, x, y: cdp.send(
                        "Input.dispatchTouchEvent",
                        {"type": kind_, "touchPoints": [{"x": x, "y": y, "id": 1}] if x is not None else []},
                    )
                    touch("touchStart", x0, y0)
                    steps = max(1, int(ms / 16))
                    for i in range(1, steps + 1):
                        page.wait_for_timeout(ms / steps)
                        f = i / steps
                        touch("touchMove", x0 + (x1 - x0) * f, y0 + (y1 - y0) * f)
                    touch("touchEnd", None, None)
                    print(f"{kind} {key} at {at:g}s", flush=True)
                elif kind == "click":
                    x, y = (float(v) for v in key.split(","))
                    page.mouse.move(x, y, steps=5)
                    page.wait_for_timeout(300)
                    page.mouse.click(x, y)
                    print(f"clicked {x:g},{y:g} at {at:g}s", flush=True)
                elif kind == "press":
                    # Held across a frame: a press and release inside one slow
                    # frame reach the menus as no press at all.
                    page.keyboard.press(key, delay=100)
                    print(f"press {key} at {at:g}s", flush=True)
                else:
                    getattr(page.keyboard, kind)(key)
                    print(f"{kind} {key} at {at:g}s", flush=True)
            if args.expect_fault:
                check_fault(page, args, console_errors, page_errors)
            if args.expect_clean:
                check_clean(page, args, console_errors, page_errors)
            if args.fps > 0:
                frames = page.evaluate(
                    """(ms) => new Promise((done) => {
                        let n = 0; const end = performance.now() + ms;
                        const tick = (t) => { n++; t < end ? requestAnimationFrame(tick) : done(n); };
                        requestAnimationFrame(tick);
                    })""",
                    args.fps * 1000,
                )
                print(f"fps: {frames / args.fps:.1f} over {args.fps:g}s", flush=True)
            if args.stalls > 0:
                frames = page.evaluate("window.oagFrames")
                gaps = [
                    (b - picked, b - a)
                    for a, b in zip(frames, frames[1:])
                    if b - a > args.stalls and b > picked
                ]
                for at, gap in gaps:
                    print(f"stall: {gap:.0f} ms ending {at / 1000:.2f}s after the pick", flush=True)
                longest = max((gap for _, gap in gaps), default=0.0)
                print(f"stalls: {len(gaps)} over {args.stalls:g} ms, longest {longest:.0f} ms", flush=True)
            if args.audio_wav:
                write_tap(page.evaluate("window.oagAudioTapTake()"), args.audio_wav)
            browser.close()
    finally:
        if server:
            server.shutdown()
    if page_errors:
        sys.exit(f"{len(page_errors)} uncaught page error(s), the first: {page_errors[0]}")
    if args.expect_fault:
        print(f"fault {args.expect_fault}: {args.expect_reports} report(s), no cascade", flush=True)


if __name__ == "__main__":
    main()
