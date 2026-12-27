#!/usr/bin/env python3
"""`just compare-page`: original and ours side by side, on one static page.

    scripts/compare-page.py MANIFEST_OR_DIR... [--out DIR] [--serve [--port N]]
    scripts/compare-page.py --check-publish-lock      (used by `just publish-compare`)
    scripts/compare-page.py --check-statement         (legal.md's rights-holder text equals ADR-0074's)
    scripts/compare-page.py --selftest

MANIFEST is TOML (docs/tools/compare-page.md): a `[page]` table and one `[[entry]]`
per review pair. Every image path is relative to the manifest. The page lands in
DIR (default `data/compare/`, gitignored: nothing captured or rendered is ever
committed) as `index.html` plus `img/`, with no external dependency, so the same
directory opens from disk, serves over the LAN, or uploads as a Pages project.

Each pair is normalised at build time with ImageMagick: letterbox bars trimmed
from the original, both sides brought to one size without stretching the
original's aspect, and a difference image precomputed (a canvas read would taint
under file://).

Circuit tours beside a manifest (`tours/<title>/<circuit>/<place>/pair.json`) need
no entry: each circuit gets its own page with its places in lap order.

A manifest this tool reads is a developer file under data/, never loaded by the
game, so it carries no `[toml-schema]` header (ADR-0064 is for files the game or a
modder reads); a wrong shape is refused by name here instead.
"""
import argparse
import hashlib
import http.server
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compare_env  # noqa: E402  (the metric explanations live beside the metrics)
import compare_circuits  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / "data" / "compare"
# The maintainer's curated publishing set: `just publish-compare` with no argument publishes it. Its
# manifests live in the private repository beside the pairs they pick, and name their images through
# `[page] images` (ADR-0085).
CURATED = ROOT / "data" / "reference" / "curated"

# The screenshot-policy ADR that allows publishing curated screenshots, and the
# Pages project it may go to. The number is filled in once the ADR exists; until
# the lock refuses by name if the file is missing or not Accepted.
POLICY_ADR = "0074"
PUBLISH_PROJECT = "openantigrav-compare"
# The website and the play build: the compare page must never deploy over either.
SITE_PROJECTS = ("openantigrav", "oag-play")

SLOTS = ("original", "before", "ours")
LABELS = {"original": "Original", "before": "Ours (before)", "ours": "Ours"}
CAPTION_KEYS = ("title", "track", "craft", "state", "setting", "environment")
# `platform` names the console the original ran on; the credit under every image is
# built from `game` and `platform`. Publishing refuses an entry without one.
LEGAL = ROOT / "docs" / "overview" / "legal.md"
LEGAL_HEADING = "## Screenshots and rights holders"


class ManifestError(Exception):
    pass


def refuse(msg):
    raise ManifestError(msg)


def manifest_files(args: list[str]) -> list[Path]:
    """Each argument is a manifest or a directory of them (every *.toml in it, sorted)."""
    files = []
    for a in args:
        p = Path(a).resolve()
        files += sorted(p.glob("*.toml")) if p.is_dir() else [p]
    if not files:
        refuse(f"no manifest found in {args}")
    return files


def plain(md: str) -> str:
    """Markdown emphasis stripped and whitespace collapsed, so two renderings compare equal."""
    return re.sub(r"\s+", " ", md.replace("*", "")).strip()


def legal_statement() -> str:
    """The rights-holder paragraph of docs/overview/legal.md, as it is written there."""
    try:
        lines = LEGAL.read_text().splitlines()
    except OSError as e:
        refuse(f"{LEGAL}: {e}")
    if LEGAL_HEADING not in lines:
        refuse(f"{LEGAL}: no `{LEGAL_HEADING}` section; the page's rights-holder statement comes from it")
    body = []
    for line in lines[lines.index(LEGAL_HEADING) + 1:]:
        if line.startswith("#"):
            break
        body.append(line)
    text = " ".join(" ".join(body).split())
    if not text:
        refuse(f"{LEGAL}: the `{LEGAL_HEADING}` section is empty")
    return text


def adr_statement() -> str | None:
    """The statement quoted in ADR-0074's `## Rights-holder statement`, or None without the ADR."""
    matches = sorted((ROOT / "docs/architecture/adr").glob(f"{POLICY_ADR}-*.md"))
    if not matches:
        return None
    lines = matches[0].read_text().splitlines()
    if "## Rights-holder statement" not in lines:
        refuse(f"{matches[0].name}: no `## Rights-holder statement` section")
    quoted = []
    for line in lines[lines.index("## Rights-holder statement") + 1:]:
        if line.startswith("## "):
            break
        if line.startswith(">"):
            quoted.append(line[1:].strip())
    return " ".join(quoted)


def statement_html() -> str:
    """The footer paragraph: legal.md's text, which must equal the ADR's word for word."""
    text = legal_statement()
    adr = adr_statement()
    lead = "Screenshots and rights holders."
    if adr is not None and plain(adr) != plain(lead + " " + text):
        refuse(f"{LEGAL} no longer matches the rights-holder statement in ADR-{POLICY_ADR}; "
               "the page carries the ADR's wording, so bring legal.md back to it (the ADR is immutable)")
    esc = text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    esc = re.sub(r"\*\*(.+?)\*\*", r"\1", esc)
    esc = re.sub(r"\*(.+?)\*", r"<em>\1</em>", esc)
    return f"<strong>{lead}</strong> {esc}"


def image_root(path: Path, page: dict) -> Path:
    """The directory a manifest's image paths are relative to: its own, or `[page] images` from it."""
    return path.parent / page.get("images", ".")


def load_all(paths: list[Path], strict: bool = False) -> dict:
    """The first manifest's [page]; every file's entries, each remembering its own directory."""
    merged = None
    ids = set()
    for path in paths:
        doc = load_manifest(path, strict)
        for e in doc["entry"]:
            if e["id"] in ids:
                refuse(f"{path}: entry id {e['id']!r} already used by an earlier manifest")
            ids.add(e["id"])
            e["_base"] = image_root(path, doc["page"])
        if merged is None:
            merged = doc
        else:
            merged["entry"] += doc["entry"]
    return merged


def load_manifest(path: Path, strict: bool = False) -> dict:
    try:
        doc = tomllib.loads(path.read_text())
    except (OSError, tomllib.TOMLDecodeError) as e:
        refuse(f"{path}: {e}")
    page = doc.get("page")
    if not isinstance(page, dict) or "title" not in page:
        refuse(f'{path}: no [page] table with a title; add `[page]` and `title = "..."`')
    entries = doc.get("entry")
    if not isinstance(entries, list) or not entries:
        refuse(f"{path}: no [[entry]] tables")
    seen = set()
    for i, e in enumerate(entries):
        where = f"{path}: entry {i + 1} ({e.get('id', '?')})"
        for k in ("id", "title", "game"):
            if k not in e:
                refuse(f"{where}: missing `{k}`")
        if e["id"] in seen:
            refuse(f"{where}: duplicate id")
        seen.add(e["id"])
        if not str(e.get("platform", "")).strip():
            msg = f"{where}: no `platform` (the credit under each image names title, platform and source)"
            if strict:
                refuse(msg + "; publishing refuses to guess one")
            print(f"compare-page: warning: {msg}", file=sys.stderr)
        have = [s for s in SLOTS if e.get(s)]
        if len(have) < 2:
            refuse(f"{where}: needs at least two of original/before/ours; has {have or 'none'}")
        for s in have:
            p = image_root(path, page) / e[s]
            if not p.is_file():
                refuse(f"{where}: `{s}` image {p} does not exist")
        if "environment" in e and not isinstance(e["environment"], dict):
            refuse(f"{where}: `environment` is a table of fields ([entry.environment]), not a string")
        unknown = set(e) - {"_base", "id", "game", "platform", "note", "place", "not_captured", *SLOTS, *CAPTION_KEYS}
        if unknown:
            refuse(f"{where}: unknown key(s) {sorted(unknown)}")
    return doc


def magick(*args):
    r = subprocess.run(["magick", *args], capture_output=True, text=True)
    if r.returncode != 0:
        refuse(f"magick {' '.join(args[:3])}...: {r.stderr.strip()}")
    return r.stdout


def magick_to(out: Path, *args):
    """Run magick writing `out` through a temporary file renamed into place, so a concurrent
    run (the --serve watcher beside compare-rerender-ours) never reads a half-written PNG."""
    tmp = out.with_name(f".{out.stem}.{os.getpid()}.tmp.png")
    try:
        # No dates in the file: an unchanged picture stays byte-identical and is not uploaded again.
        magick(*args, "-define", "png:exclude-chunks=date,time", f"png:{tmp}")
        os.replace(tmp, out)
    finally:
        tmp.unlink(missing_ok=True)


def dims(p: Path) -> tuple[int, int]:
    w, h = magick("identify", "-format", "%w %h", str(p) + "[0]").split()
    return int(w), int(h)


def trimmed_geometry(p: Path) -> str | None:
    """The crop that removes a uniformly black letterbox, or None when there is none."""
    out = magick(str(p), "-fuzz", "3%", "-format", "%@", "info:").strip()
    m = re.fullmatch(r"(\d+)x(\d+)\+(\d+)\+(\d+)", out)
    if not m:
        return None
    w, h = dims(p)
    tw, th, x, y = map(int, m.groups())
    # Only a real bar counts: a dark scene edge trims a few pixels at most.
    if (w - tw) * h + (h - th) * w < 0.02 * w * h:
        return None
    return out


#: What the page says of a tour place on a circuit with weather.
WEATHER_OFF_NOTE = "Weather is off in both."
WEATHER_ON_NOTE = "Weather is on. Drops and snow fall at random."


def weather_note(record):
    """The page's weather line for one `pair.json`, from what the pair script recorded (`original.weather.mode`): `off`
    where the original's weather was written off, `read` where it was left on and read. Empty for anything else: a
    circuit without weather, and a covered place whose original was not switched off (`covered`)."""
    mode = ((record.get("original") or {}).get("weather") or {}).get("mode")
    return {"off": WEATHER_OFF_NOTE, "read": WEATHER_ON_NOTE}.get(mode, "")


def tour_entries(manifests: list[Path], out: Path) -> list[dict]:
    """The circuit tours beside the manifests, `<manifest dir>/tours/<title>/<circuit>/<place>/pair.json`,
    as manifest entries: each pair's own record names it, so no manifest lists them. A manifest whose
    images lie elsewhere (the curated set) picks its circuits by name: `[page] tours = ["2048/sol"]`."""
    docs = compare_circuits.tour_docs()
    entries = []
    roots = {m.parent / "tours": None for m in manifests}
    for m in manifests:
        page = tomllib.loads(m.read_text()).get("page", {})
        if "tours" in page:
            root = (image_root(m, page) / "tours").resolve()
            roots[root] = {*(roots.get(root) or ()), *page["tours"]}
    for i, (root, picked) in enumerate(sorted(roots.items())):
        pairs = compare_circuits.tour_pairs(root, docs)
        if picked is not None:
            found = {f"{w['title']}/{w['circuit_id']}" for _, w in pairs}
            if picked - found:
                refuse(f"[page] tours names circuits with no finished pair under {root}: {sorted(picked - found)}")
            pairs = [(pj, w) for pj, w in pairs if f"{w['title']}/{w['circuit_id']}" in picked]
        if not pairs:
            continue
        listing = out / f"tours-{i}.toml"
        compare_env.manifest(listing, [pj.parent for pj, _ in pairs])
        where = {w["circuit_id"] + "/" + w["place"]: (w, pj) for pj, w in pairs}
        for e in load_manifest(listing)["entry"]:
            place_dir = (out / e["original"]).resolve().parent
            w, _ = where[f"{place_dir.parent.name}/{place_dir.name}"]
            line = compare_circuits.read_line(root, w["title"], w["circuit_id"])
            e["_base"] = out
            e["_tour"] = dict(w, line=line)
            weather = weather_note(json.loads((place_dir / "pair.json").read_text()))
            e["note"] = " ".join(filter(None, [weather, w["note"], e.get("note", "")]))
            scene = compare_circuits.scene_rmse(place_dir / "theirs.png", place_dir / "ours.png", w["title"])
            e.setdefault("environment", {})["scene_rmse"] = f"{scene:.3f}"
            entries.append(e)
    return entries


def group_of(entry: dict) -> dict:
    """Where the page lists an entry: a circuit (its tour places and grid pairs) or a section."""
    tour = entry.get("_tour")
    if tour:
        name = tour["circuit"]
        short = "Start grid" if tour["share"] is None else f"{round(tour['share'] * 100)} % of the lap"
        return {"circuit": compare_circuits.circuit_key(name), **compare_circuits.layout_of(name), "name": name, "place": short, "ship": tour["ship"],
                "at": tour["place"], "line": tour["line"]}
    section = compare_circuits.section_of(entry)
    if section:
        return {"section": section}
    name = compare_circuits.grid_circuit(entry)
    return {"circuit": compare_circuits.circuit_key(name), **compare_circuits.layout_of(name), "name": name,
            "place": entry.get("place", "Grid pair")}


def thumbnail(entry_id: str, src: Path, img: Path) -> str:
    key = hashlib.sha1(f"{src}{src.stat().st_mtime_ns}".encode()).hexdigest()[:8]
    out = img / f"{entry_id}-thumb-{key}.jpg"
    if not out.exists():
        tmp = img / f".{out.stem}.{os.getpid()}.tmp.jpg"
        magick(f"{src}[0]", "-resize", "320x", "-quality", "82", str(tmp))
        os.replace(tmp, out)
    return f"img/{out.name}"


def normalise(entry: dict, base: Path, img: Path) -> dict:
    """Write the entry's slots to img/ at one common size and return the page record."""
    srcs = {s: base / entry[s] for s in SLOTS if entry.get(s)}
    key = hashlib.sha1("".join(str(p.resolve()) + str(p.stat().st_mtime_ns) for p in srcs.values()).encode()).hexdigest()[:8]
    # The reference size is the first present slot in this order; trimmed if it has bars.
    ref_slot = next(s for s in ("ours", "original", "before") if s in srcs)
    rw, rh = dims(srcs[ref_slot])
    if ref_slot == "ours" and "original" in srcs:
        # Our frame is the reference size; the original is brought to it.
        pass
    sizes = {}
    files = {}
    for slot, src in srcs.items():
        out = img / f"{entry['id']}-{slot}-{key}.png"
        files[slot] = out
        # A letterbox is a capture's frame around a picture of another aspect. An original the same size as ours is
        # a full frame however dark its edges are (HD's menus are black outside their safe area), and trimming it
        # rescaled it against ours.
        same_size = slot == "original" and "ours" in srcs and dims(src) == dims(srcs["ours"])
        crop = trimmed_geometry(src) if slot == "original" and not same_size else None
        if out.exists():
            continue
        args = [str(src) + "[0]"]
        if crop:
            args += ["-crop", crop, "+repage"]
        magick_to(out, *args, "-alpha", "off")
    # One size for every slot: the aspect of the first slot, never stretched; a slot
    # of another aspect is fitted inside it and padded, so a mismatch stays visible.
    w, h = dims(files[ref_slot])
    for slot, out in files.items():
        cw, ch = dims(out)
        if (cw, ch) != (w, h):
            if abs(cw / ch - w / h) < 0.01:
                magick_to(out, str(out), "-filter", "Lanczos", "-resize", f"{w}x{h}!")
            else:
                magick_to(out, str(out), "-filter", "Lanczos", "-resize", f"{w}x{h}", "-background", "black",
                          "-gravity", "center", "-extent", f"{w}x{h}")
        sizes[slot] = [w, h]
    rec = {s: f"img/{files[s].name}" for s in files}
    diffs = {}
    pairs = [("original", "ours"), ("before", "ours"), ("original", "before")]
    for a, b in pairs:
        if a in files and b in files:
            d = img / f"{entry['id']}-{a}-{b}-diff-{key}.png"
            if not d.exists():
                magick_to(d, str(files[a]), str(files[b]), "-compose", "difference", "-composite",
                          "-evaluate", "multiply", "2")
            diffs[f"{a}|{b}"] = f"img/{d.name}"
    caption = {k: entry[k] for k in CAPTION_KEYS if k in entry}
    shown = files.get("original") or files.get("ours") or files["before"]
    return {
        "thumb": thumbnail(entry["id"], shown, img),
        "group": group_of(entry),
        "id": entry["id"],
        "game": entry["game"],
        "platform": str(entry.get("platform", "")).strip(),
        "title": entry["title"],
        "caption": caption,
        "note": entry.get("note", ""),
        "not_captured": entry.get("not_captured", ""),
        "size": [w, h],
        "images": rec,
        "diffs": diffs,
    }


#: The engine's generations in release order (Pure 2005, Pulse 2007, HD 2008 with Fury 2009, 2048 2012, Omega 2017),
#: matched as a word in an entry's `game`; a title not listed sorts last.
GENERATIONS = ("Pure", "Pulse", "HD", "2048", "Omega")
#: Within one title, the platform it shipped on first.
PLATFORM_ORDER = {"PSP": 0, "PS2": 1, "PS3": 2, "Vita": 3, "PS Vita": 3, "PS4": 4}


def generation(game: str) -> int:
    words = game.replace("/", " ").split()
    return next((i for i, g in enumerate(GENERATIONS) if g in words), len(GENERATIONS))


def order_records(records: list[dict]) -> None:
    """Titles in release order, the original handheld before its port; in a title its circuits (the toured ones
    first, in list order, lap order inside), then the sections. Ties keep the order given."""
    circuits = {}
    for r in records:
        if "circuit" in r["group"]:
            circuits.setdefault((r["game"], r["platform"], r["group"]["circuit"]), len(circuits))

    def key(r):
        group = r["group"]
        title = (generation(r["game"]), PLATFORM_ORDER.get(r["platform"], len(PLATFORM_ORDER)), r["game"])
        if "circuit" in group:
            return (*title, 0, circuits[(r["game"], r["platform"], group["circuit"])])
        return (*title, 1, compare_circuits.SECTIONS.index(group["section"]))

    records.sort(key=key)


def build(manifests: list[Path], out: Path, strict: bool = False) -> Path:
    footer = statement_html()
    doc = load_all(manifests, strict)
    img = out / "img"
    img.mkdir(parents=True, exist_ok=True)
    entries = tour_entries(manifests, out) + doc["entry"]
    records = [normalise(e, e["_base"], img) for e in entries]
    order_records(records)
    # Drop images no entry references any more, so a rebuilt page carries nothing stale.
    used = {Path(p).name for r in records for p in [*r["images"].values(), *r["diffs"].values(), r["thumb"]]}
    for f in [*img.glob("*.png"), *img.glob("*.jpg")]:
        if f.name not in used and not f.name.startswith("."):
            f.unlink(missing_ok=True)
    page = {"title": doc["page"]["title"], "intro": doc["page"].get("intro", ""), "entries": records,
            "metric_hints": {key: hint for key, _, _, hint in compare_env.METRICS},
            "metric_bands": compare_env.METRIC_BANDS}
    (out / "index.html").write_text(TEMPLATE.replace("<!--STATEMENT-->", footer).replace("/*DATA*/", json.dumps(page).replace("</", "<\\/")))
    return out / "index.html"


def lan_addresses() -> list[str]:
    found = []
    try:
        for info in socket.getaddrinfo(socket.gethostname(), None, socket.AF_INET):
            ip = info[4][0]
            if not ip.startswith("127.") and ip not in found:
                found.append(ip)
    except OSError:
        pass
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.connect(("192.0.2.1", 9))
        ip = s.getsockname()[0]
        s.close()
        if ip not in found:
            found.append(ip)
    except OSError:
        pass
    return found


def serve(out: Path, port: int):
    class Handler(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a, **k):
            super().__init__(*a, directory=str(out), **k)

        def log_message(self, *a):
            pass

    srv = http.server.ThreadingHTTPServer(("0.0.0.0", port), Handler)
    print(f"serving {out} on all interfaces, port {port} (Ctrl-C to stop):")
    print(f"  http://localhost:{port}/")
    for ip in lan_addresses():
        print(f"  http://{ip}:{port}/")
    sys.stdout.flush()
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass


def publish_lock() -> str | None:
    """None when publishing is allowed, else the refusal, in the words the user sees."""
    if PUBLISH_PROJECT in SITE_PROJECTS:
        return f"the compare Pages project is named {PUBLISH_PROJECT!r}, a site project: refusing"
    if POLICY_ADR is None:
        return "screenshot-policy ADR not found: POLICY_ADR in scripts/compare-page.py is unset (the ADR is not written yet)"
    matches = sorted((ROOT / "docs/architecture/adr").glob(f"{POLICY_ADR}-*.md"))
    if not matches:
        return f"screenshot-policy ADR not found: no docs/architecture/adr/{POLICY_ADR}-*.md"
    text = matches[0].read_text().splitlines()
    status = ""
    for i, line in enumerate(text):
        if line.strip() == "## Status":
            status = next((l.strip() for l in text[i + 1:] if l.strip()), "")
            break
    status = status.lstrip("*_ ")  # ADR-0074 writes **Accepted (date)**
    if not status.startswith("Accepted"):
        return f"{matches[0].name} status reads {status!r}, not Accepted: publishing stays locked"
    return None


# Where `just compare-rerender-all` writes, and the fields a re-render rewrites in an entry.
REFERENCE = ROOT / "data" / "reference" / "compare-page"
RERENDER_FIELDS = ("rmse", "edge_ncc", "mean_grey", "build", "binary", "rendered_at")
RERENDER_FILES = ("ours.png", "side.png", "pair.json")


def entry_blocks(text: str) -> list[str]:
    """The manifest split at each `[[entry]]`; block 0 is the `[page]` header."""
    return re.split(r"(?m)^(?=\[\[entry\]\]\s*$)", text)


def block_field(block: str, key: str) -> str | None:
    m = re.search(rf'(?m)^{key} = "(.*)"$', block)
    return m.group(1) if m else None


def refresh_curated(curated: Path, reference: Path = REFERENCE) -> None:
    """Carry newer re-renders from `reference` into the curated set, entry by entry.

    The curated set chooses which pairs are published and may reword them; a re-render writes
    only into `reference`. For each curated entry whose id has a newer `rendered_at` there and
    whose original image is byte-identical, the re-render's metric fields and files are copied.
    Titles, notes and every other curated line stay as curated."""
    fresh: dict[str, tuple[str, Path]] = {}
    for m in sorted(reference.glob("*.toml")):
        for block in entry_blocks(m.read_text())[1:]:
            if (eid := block_field(block, "id")):
                fresh[eid] = (block, reference)
    for m in sorted(curated.glob("*.toml")):
        images = image_root(m, tomllib.loads(m.read_text()).get("page", {}))
        blocks = entry_blocks(m.read_text())
        changed = False
        for i, block in enumerate(blocks[1:], 1):
            eid = block_field(block, "id")
            if eid not in fresh:
                continue
            ref_block, ref_root = fresh[eid]
            if (block_field(ref_block, "rendered_at") or "") <= (block_field(block, "rendered_at") or ""):
                continue
            ours, ref_ours = block_field(block, "ours"), block_field(ref_block, "ours")
            original, ref_original = block_field(block, "original"), block_field(ref_block, "original")
            if not ours or ours != ref_ours or original != ref_original:
                continue
            if (images / original).read_bytes() != (ref_root / ref_original).read_bytes():
                print(f"publish-compare: {eid}: original differs from the re-render's, kept as curated")
                continue
            for key in RERENDER_FIELDS:
                value = block_field(ref_block, key)
                if value is not None and block_field(block, key) is not None:
                    block = re.sub(rf'(?m)^{key} = ".*"$', f'{key} = "{value}"', block)
            pair_dir = Path(ours).parent
            for name in RERENDER_FILES:
                src, dst = ref_root / pair_dir / name, images / pair_dir / name
                if src.is_file() and src.resolve() != dst.resolve():
                    shutil.copy2(src, dst)
            blocks[i] = block
            changed = True
            print(f"publish-compare: {eid}: re-render of {block_field(ref_block, 'rendered_at')} taken")
        if changed:
            m.write_text("".join(blocks))


def publish(manifests: list[Path], out: Path):
    why = publish_lock()
    if why:
        print(f"publish-compare: REFUSED. {why}", file=sys.stderr)
        sys.exit(2)
    if shutil.which("wrangler") is None:
        print("publish-compare: wrangler is not installed (npm i -g wrangler)", file=sys.stderr)
        sys.exit(3)
    try:
        build(manifests, out, strict=True)
    except ManifestError as e:
        print(f"publish-compare: REFUSED. {e}", file=sys.stderr)
        sys.exit(4)
    subprocess.run(["wrangler", "pages", "deploy", str(out), "--project-name", PUBLISH_PROJECT,
                    "--branch", "main"], check=True)


TEMPLATE = (Path(__file__).with_name("compare-page.html")).read_text()


def selftest():
    grid = {"id": "2048-mall-grid", "title": "Queens Mall, grid before GO", "track": "Queens Mall"}
    toured = dict(grid, id="t", _tour={"title": "2048", "circuit": "Queens Mall", "share": 0.5, "ship": "s", "place": "lap-50", "line": None})
    menu = {"id": "2048-menu-map", "title": "Campaign map"}
    records = [{"game": "Wipeout 2048 (EU)", "platform": "Vita", "group": group_of(e)} for e in (menu, toured, grid)]
    order_records(records)
    assert [r["group"].get("place") or r["group"]["section"] for r in records] == ["50 % of the lap", "Grid pair", "Menus and loading"]
    assert group_of(dict(grid, place="Race start, last place"))["place"] == "Race start, last place"
    assert records[0]["group"]["circuit"] == records[1]["group"]["circuit"] == "queens-mall"
    pair = lambda mode: {"original": {"weather": {"mode": mode}}}
    assert weather_note(pair("off")) == WEATHER_OFF_NOTE and weather_note(pair("read")) == WEATHER_ON_NOTE
    assert weather_note(pair("covered")) == "" and weather_note({"original": {}}) == ""
    print("compare-page selftest: ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("manifest", nargs="*", help="manifest files or directories of them")
    ap.add_argument("--out", type=Path, default=DEFAULT_OUT)
    ap.add_argument("--serve", action="store_true", help="serve the built page on every interface")
    ap.add_argument("--port", type=int, default=8097)
    ap.add_argument("--check-publish-lock", action="store_true")
    ap.add_argument("--selftest", action="store_true", help="check the grouping and order of the page")
    ap.add_argument("--publish", action="store_true", help="used by `just publish-compare` only: rebuilds strictly, then uploads")
    ap.add_argument("--strict", action="store_true", help="refuse an entry with no platform instead of warning (publishing implies it)")
    ap.add_argument("--check-statement", action="store_true", help="fail unless legal.md's rights-holder text equals ADR-0074's")
    a = ap.parse_args()
    if a.selftest:
        selftest()
        return
    if a.check_publish_lock:
        why = publish_lock()
        print(why or "unlocked")
        sys.exit(2 if why else 0)
    if a.check_statement:
        try:
            statement_html()
        except ManifestError as e:
            print(f"compare-page: {e}", file=sys.stderr)
            sys.exit(1)
        print("statement: legal.md matches the ADR")
        return
    if not a.manifest:
        if a.publish:
            if not CURATED.is_dir():
                ap.error(f"--publish with no manifest publishes {CURATED}, which does not exist; "
                         "pull data/reference (the seed set is not a publishing set)")
            refresh_curated(CURATED)
            a.manifest = [str(CURATED)]
        else:
            a.manifest = [str(ROOT / "data" / "reference" / "compare-page")]
    try:
        if a.publish:
            publish(manifest_files(a.manifest), a.out.resolve())
            return
        index = build(manifest_files(a.manifest), a.out.resolve(), a.strict)
    except ManifestError as e:
        print(f"compare-page: {e}", file=sys.stderr)
        sys.exit(1)
    print(f"page: {index}")
    if a.serve:
        serve(a.out.resolve(), a.port)


if __name__ == "__main__":
    main()
