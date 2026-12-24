#!/usr/bin/env python3
"""The version strings of a release build, for release.yml's `version` job.

    scripts/release-version.py resolve    prints `key=value` lines for $GITHUB_OUTPUT
    scripts/release-version.py selftest   runs the cases, offline

`resolve` reads GITHUB_SHA, GITHUB_REF_TYPE, GITHUB_REF_NAME and NIGHTLY. It fails on a tag
that does not name the workspace version (docs/tools/releases.md, "Tags and versions").
"""

import os
import re
import sys
import tomllib
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# `v<workspace version>`, or a candidate of it, `v<workspace version>-rc.<n>`.
TAG = re.compile(r"v(?P<version>[0-9]+\.[0-9]+\.[0-9]+)(?P<suffix>-rc\.[1-9][0-9]*)?")


class BadTag(Exception):
    pass


def workspace_version() -> str:
    with open(ROOT / "Cargo.toml", "rb") as manifest:
        return tomllib.load(manifest)["workspace"]["package"]["version"]


def resolve(workspace: str, sha: str, ref_type: str, ref_name: str, nightly: bool, date: str):
    """`version` names the artifacts; `suffix` and `hash` are what the binaries report."""
    short = sha[:7]
    suffix, prerelease, release = "", False, False
    if nightly:
        version, suffix = f"nightly-{date}-{short}", "-nightly"
    elif ref_type == "tag":
        match = TAG.fullmatch(ref_name)
        if not match:
            raise BadTag(
                f"The tag {ref_name} is not a release tag: use v{workspace}, "
                f"or v{workspace}-rc.1 for a release candidate."
            )
        if match["version"] != workspace:
            raise BadTag(
                f"The tag {ref_name} names version {match['version']}, but Cargo.toml's "
                f"workspace version is {workspace}: change one of them and tag again."
            )
        suffix = match["suffix"] or ""
        prerelease, release = bool(suffix), True
        version = ref_name[1:]
    else:
        version = f"dev-{short}"
    return {
        "version": version,
        "suffix": suffix,
        "hash": short,
        "prerelease": "true" if prerelease else "false",
        # Empty when it is none: `crates/net/build.rs` reads any other value as a release.
        "release": "true" if release else "",
    }


def selftest() -> None:
    sha = "0123456789abcdef"

    def tag(name, workspace="0.5.0"):
        return resolve(workspace, sha, "tag", name, False, "20260101")

    def refused(name):
        try:
            tag(name)
        except BadTag as error:
            return str(error)
        raise AssertionError(f"{name} was accepted against 0.5.0")

    assert tag("v0.5.0") == {
        "version": "0.5.0", "suffix": "", "hash": "0123456", "prerelease": "false",
        "release": "true",
    }
    assert tag("v0.5.0-rc.1") == {
        "version": "0.5.0-rc.1", "suffix": "-rc.1", "hash": "0123456", "prerelease": "true",
        "release": "true",
    }
    assert "workspace version is 0.5.0" in refused("v0.5.1")
    assert "workspace version is 0.5.0" in refused("v0.5.1-rc.1")
    for name in ("v1", "v0.5", "v0.5.0-beta.1", "v0.5.0-rc", "v0.5.0-rc.0", "v0.5.0.1", "vnext"):
        assert "not a release tag" in refused(name), name
    nightly = resolve("0.5.0", sha, "branch", "main", True, "20260101")
    assert (nightly["version"], nightly["suffix"]) == ("nightly-20260101-0123456", "-nightly")
    assert nightly["release"] == ""
    manual = resolve("0.5.0", sha, "branch", "main", False, "20260101")
    assert (manual["version"], manual["suffix"]) == ("dev-0123456", "")
    assert manual["release"] == ""
    workspace_version()
    print("release-version selftest ok")


def main() -> int:
    if sys.argv[1:] == ["selftest"]:
        selftest()
        return 0
    if sys.argv[1:] != ["resolve"]:
        print(__doc__, file=sys.stderr)
        return 2
    env = os.environ
    try:
        outputs = resolve(
            workspace_version(),
            env["GITHUB_SHA"],
            env.get("GITHUB_REF_TYPE", ""),
            env.get("GITHUB_REF_NAME", ""),
            env.get("NIGHTLY") == "true",
            datetime.now(timezone.utc).strftime("%Y%m%d"),
        )
    except BadTag as error:
        print(f"::error::{error}", file=sys.stderr)
        return 1
    for key, value in outputs.items():
        print(f"{key}={value}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
