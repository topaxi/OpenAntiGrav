#!/usr/bin/env python3
"""Fails a staged web folder whose page would load a file a host may keep stale.

    python3 scripts/check-web-page.py <dist>

index.html is the one page file with a fixed name. Everything it loads, and
everything those files load by a relative path, must sit in the one
pkg/<hash>/ directory it names, so a new index.html never pairs with a kept
script (docs/tools/web.md, "Hosting"). `build-web.sh` runs this on every build
and on `--check`, which `just check-web` is.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

HTML_REF = re.compile(r"""<(?:script|link)\b[^>]*?\b(?:src|href)="([^"]+)\"""")
SCRIPT_REF = re.compile(r"""["'](\./[A-Za-z0-9._/-]+\.(?:js|wasm|css))["']""")


def problems(dist: Path) -> list[str]:
    found: list[str] = []
    hashes: set[str] = set()
    for ref in HTML_REF.findall((dist / "index.html").read_text()):
        if ref.startswith(("data:", "http:", "https:")):
            continue
        match = re.fullmatch(r"pkg/([0-9a-f]{16})/[^/]+", ref)
        if not match:
            found.append(f"index.html loads {ref}, which is not under pkg/<hash>/")
            continue
        hashes.add(match.group(1))
        if not (dist / ref).is_file():
            found.append(f"index.html loads {ref}, which is not there")
    if len(hashes) != 1:
        found.append(f"index.html should name one pkg/<hash>/, it names {sorted(hashes)}")
        return found
    package = dist / "pkg" / hashes.pop()
    for script in sorted(package.glob("*.js")):
        # The glue is wasm-bindgen's own output.
        if script.name == "oag_web.js":
            continue
        for ref in SCRIPT_REF.findall(script.read_text()):
            if not (script.parent / ref).is_file():
                found.append(f"{script.name} loads {ref}, which is not beside it")
    # Both scripts that fetch a module name the one origin (build-web.sh,
    # OAG_WEB_ASSET_ORIGIN), or one loads from the bucket and the other not.
    origins = {
        name: re.search(r'^const ASSET_ORIGIN = "([^"]*)";', (package / name).read_text(), re.M)
        for name in ("main.js", "avcodec.js")
    }
    for name, hit in origins.items():
        if hit is None:
            found.append(f"{name} has no `const ASSET_ORIGIN = \"...\";` line")
    if all(origins.values()) and len({hit.group(1) for hit in origins.values()}) != 1:
        found.append("main.js and avcodec.js name different ASSET_ORIGINs")
    for stray in sorted([*dist.glob("*.js"), *dist.glob("*.css")]):
        found.append(f"{stray.name} sits at the root, where a host may keep an old copy")
    return found


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit("usage: check-web-page.py <dist>")
    found = problems(Path(sys.argv[1]))
    if found:
        sys.exit("\n".join(f"check-web-page: {line}" for line in found))


if __name__ == "__main__":
    main()
