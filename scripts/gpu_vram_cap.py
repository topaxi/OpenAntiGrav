#!/usr/bin/env python3
"""Sizes the `gpu-vram` nextest group to the graphics card's memory.

`.config/nextest.toml` caps the group at 4 games at once, which is what an 8 GiB
card holds (`docs/architecture/workspace-layout.md`, "Test groups"). nextest has
no conditional group size, so where every dedicated GPU is known to have at least
12 GiB this writes a copy of that config with the cap raised and hands it to
nextest with `--config-file` (`docs/architecture/gate-wall-time.md`, "The cap
follows the card").

Anything the probe cannot read keeps 4: no Linux sysfs, an NVIDIA card with no
working `nvidia-smi`, a discrete Intel or unknown-vendor card, a garbled value.
`GPU_VRAM_CAP=N` overrides the probe (not an `OAG_` name, which `test-data.py`
would hash into its pass record).

    python3 scripts/gpu_vram_cap.py            # prints the nextest arguments, one per line
    python3 scripts/gpu_vram_cap.py selftest   # offline
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import oag_tmp

ROOT = Path(__file__).resolve().parent.parent
CONFIG = ROOT / ".config" / "nextest.toml"
OUT = ROOT / "target" / "nextest-gpu-vram.toml"
GROUP_LINE = re.compile(r"^gpu-vram = \{ max-threads = (\d+) \}$", re.MULTILINE)

DEFAULT_CAP = 4
LARGE_CAP = 6
# A "12 GiB" card reports a little under 12,288 MiB; an 11 GiB one reports 11,264.
LARGE_CARD_MIB = 11_776
# Below this an AMD reading is an integrated GPU's carve-out, which no test is
# sent to while a dedicated card is present.
DEDICATED_MIB = 2_048

AMD, NVIDIA, INTEL = "0x1002", "0x10de", "0x8086"


def nvidia_mib(smi: str) -> list[int] | None:
    """Total memory of each NVIDIA card in MiB, or `None` if it cannot be read."""
    try:
        out = subprocess.run(
            [smi, "--query-gpu=memory.total", "--format=csv,noheader,nounits"],
            capture_output=True,
            text=True,
            timeout=10,
            check=True,
        ).stdout
        sizes = [int(line) for line in out.split()]
    except (OSError, subprocess.SubprocessError, ValueError):
        return None
    return sizes or None


def dedicated_mib(drm: Path, smi: str) -> list[int] | None:
    """The memory of every dedicated GPU, or `None` if any GPU's size is unknown."""
    sizes: list[int] = []
    nvidia = False
    try:
        cards = [c for c in drm.iterdir() if re.fullmatch(r"card\d+", c.name)]
        for card in cards:
            device = card / "device"
            vendor = (device / "vendor").read_text().strip()
            if vendor == AMD:
                mib = int((device / "mem_info_vram_total").read_text()) >> 20
                if mib >= DEDICATED_MIB:
                    sizes.append(mib)
            elif vendor == NVIDIA:
                nvidia = True
            elif vendor == INTEL and device.resolve().name == "0000:00:02.0":
                continue  # the processor's own graphics, always at this address
            else:
                return None
    except (OSError, ValueError):
        return None
    if nvidia:
        found = nvidia_mib(smi)
        if found is None:
            return None
        sizes.extend(found)
    return sizes


def cap_for(sizes: list[int] | None) -> int:
    if sizes and min(sizes) >= LARGE_CARD_MIB:
        return LARGE_CAP
    return DEFAULT_CAP


def config_with_cap(text: str, cap: int) -> str | None:
    """`text` with the group's cap replaced, or `None` if its line is not there once."""
    new, found = GROUP_LINE.subn(f"gpu-vram = {{ max-threads = {cap} }}", text)
    return new if found == 1 else None


def nextest_args(
    env: dict[str, str] | None = None,
    drm: Path = Path("/sys/class/drm"),
    smi: str = "nvidia-smi",
    config: Path = CONFIG,
    out: Path = OUT,
) -> list[str]:
    """The arguments to add to a `cargo nextest run`; none keeps the committed cap."""
    env = dict(os.environ) if env is None else env
    forced = env.get("GPU_VRAM_CAP", "")
    if forced.isdigit() and int(forced) > 0:
        cap = int(forced)
        why = "GPU_VRAM_CAP"
    else:
        sizes = dedicated_mib(drm, smi)
        cap = cap_for(sizes)
        why = f"dedicated GPU memory in MiB: {sizes if sizes is not None else 'unreadable'}"
    print(f"gpu-vram-cap: {cap} at once ({why})", file=sys.stderr)
    if cap == DEFAULT_CAP:
        return []
    text = config_with_cap(config.read_text(), cap)
    if text is None:
        print(f"gpu-vram-cap: no single group line in {config}, keeping its cap", file=sys.stderr)
        return []
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(text)
    return ["--config-file", str(out)]


def selftest() -> int:
    failures: list[str] = []

    def expect(name: str, got: object, want: object) -> None:
        if got != want:
            failures.append(f"{name}: got {got!r}, want {want!r}")

    mib = 1 << 20
    with tempfile.TemporaryDirectory(dir=oag_tmp.temp_root()) as tmp:
        root = Path(tmp)

        def machine(name: str, *cards: tuple[str, str | None]) -> Path:
            drm = root / name
            drm.mkdir()
            (drm / "card0-DP-1").mkdir()
            for i, (vendor, vram) in enumerate(cards):
                device = drm / f"card{i}" / "device"
                device.mkdir(parents=True)
                (device / "vendor").write_text(vendor + "\n")
                if vram is not None:
                    (device / "mem_info_vram_total").write_text(vram + "\n")
            return drm

        def smi(name: str, body: str) -> str:
            path = root / name
            path.write_text(f"#!/bin/sh\n{body}\n")
            path.chmod(0o755)
            return str(path)

        missing = str(root / "no-such-smi")

        def cap(drm: Path, tool: str = missing) -> int:
            return cap_for(dedicated_mib(drm, tool))

        igpu = (AMD, str(512 * mib))
        expect("no sysfs", cap(root / "absent"), 4)
        expect("no cards", cap(machine("none")), 4)
        expect("integrated only", cap(machine("igpu", igpu)), 4)
        expect("8 GiB", cap(machine("eight", igpu, (AMD, str(8176 * mib)))), 4)
        expect("11 GiB", cap(machine("eleven", (AMD, str(11264 * mib)))), 4)
        expect("12 GiB", cap(machine("twelve", (AMD, str(12272 * mib)))), 6)
        expect("16 GiB beside an iGPU", cap(machine("big", igpu, (AMD, str(16368 * mib)))), 6)
        mixed = machine("mixed", (AMD, str(16368 * mib)), (AMD, str(8176 * mib)))
        expect("16 and 8 GiB", cap(mixed), 4)
        expect("garbled", cap(machine("garbled", (AMD, "lots"))), 4)
        expect("no vram file", cap(machine("nofile", (AMD, None))), 4)
        nv = machine("nv", (NVIDIA, None))
        expect("nvidia, no tool", cap(nv), 4)
        expect("nvidia, tool fails", cap(nv, smi("fails", "exit 9")), 4)
        expect("nvidia, tool garbles", cap(nv, smi("junk", "echo N/A")), 4)
        expect("nvidia, tool silent", cap(nv, smi("silent", "true")), 4)
        expect("nvidia 8 GiB", cap(nv, smi("nv8", "echo 8192")), 4)
        expect("nvidia 16 GiB", cap(nv, smi("nv16", "echo 16384")), 6)
        expect("nvidia 16 and 8", cap(nv, smi("nvboth", "echo 16384; echo 8192")), 4)
        both = machine("both", (AMD, str(16368 * mib)), (NVIDIA, None))
        expect("AMD 16 beside unreadable NVIDIA", cap(both), 4)
        expect("discrete Intel or unknown", cap(machine("arc", (INTEL, None))), 4)
        expect("unknown vendor", cap(machine("virt", ("0x1af4", None))), 4)

        committed = CONFIG.read_text()
        expect("the committed cap", GROUP_LINE.findall(committed), [str(DEFAULT_CAP)])
        big = machine("write", (AMD, str(16368 * mib)))
        out = root / "out" / "nextest.toml"
        args = nextest_args({}, big, missing, CONFIG, out)
        expect("large card args", args, ["--config-file", str(out)])
        written = out.read_text() if out.is_file() else ""
        expect("written cap", GROUP_LINE.findall(written), [str(LARGE_CAP)])
        expect("only the cap differs", GROUP_LINE.sub("", written), GROUP_LINE.sub("", committed))
        expect("forced down", nextest_args({"GPU_VRAM_CAP": "4"}, big, missing, CONFIG, out), [])
        small = machine("write-small", (AMD, str(8176 * mib)))
        expect("small card args", nextest_args({}, small, missing, CONFIG, out), [])

    for line in failures:
        print(f"gpu-vram-cap selftest: {line}", file=sys.stderr)
    if not failures:
        print("gpu-vram-cap selftest: ok")
    return 1 if failures else 0


if __name__ == "__main__":
    if sys.argv[1:] == ["selftest"]:
        sys.exit(selftest())
    for arg in nextest_args():
        print(arg)
