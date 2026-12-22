#!/usr/bin/env python3
"""Sizes the `gpu-vram` nextest group to the graphics memory that is free.

`.config/nextest.toml` caps the group at 4 games at once, which is what an 8 GiB
card holds (`docs/architecture/workspace-layout.md`, "Test groups"). nextest has
no conditional group size, so this writes a copy of that config with the cap
changed and hands it to nextest with `--config-file`
(`docs/architecture/gate-wall-time.md`, "The cap follows the free memory").

The cap is what fits in the free memory of the fullest dedicated GPU, one heavy
game and ordinary ones beside it, between 1 and a ceiling set by the card's
size: 6 where every card holds 12 GiB or more, else 4.

It is read once, when a nextest run starts: what other programs take during the
run is not seen, and with less free than one heavy game the cap is still 1.

Anything the probe cannot read keeps 4: no Linux sysfs, an NVIDIA card with no
working `nvidia-smi`, a discrete Intel or unknown-vendor card, a garbled value,
a machine with integrated graphics alone.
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
from dataclasses import dataclass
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
# Peak memory of one game, measured (`gate-wall-time.md`, "The cap follows the
# free memory"): an Omega race takes 3,155 to 3,177 MiB at 1080p and 720p; the
# heaviest other title's, 2048's, takes 1,349, and a slot holds that with a margin.
HEAVY_GAME_MIB = 3_200
GAME_MIB = 1_536
# Below this an AMD reading is an integrated GPU's carve-out, which no test is
# sent to while a dedicated card is present.
DEDICATED_MIB = 2_048

AMD, NVIDIA, INTEL = "0x1002", "0x10de", "0x8086"


@dataclass(frozen=True)
class Card:
    """A dedicated GPU's memory, in MiB."""

    total: int
    free: int


def nvidia_cards(smi: str) -> list[Card] | None:
    """Each NVIDIA card's memory, or `None` if it cannot be read."""
    try:
        out = subprocess.run(
            [smi, "--query-gpu=memory.total,memory.free", "--format=csv,noheader,nounits"],
            capture_output=True,
            text=True,
            timeout=10,
            check=True,
        ).stdout
        cards = [Card(*map(int, line.split(","))) for line in out.splitlines() if line.strip()]
    except (OSError, subprocess.SubprocessError, ValueError, TypeError):
        return None
    return cards or None


def dedicated_cards(drm: Path, smi: str) -> list[Card] | None:
    """Every dedicated GPU, or `None` if any GPU's memory is unknown."""
    found: list[Card] = []
    nvidia = False
    try:
        cards = [c for c in drm.iterdir() if re.fullmatch(r"card\d+", c.name)]
        for card in cards:
            device = card / "device"
            vendor = (device / "vendor").read_text().strip()
            if vendor == AMD:
                total = int((device / "mem_info_vram_total").read_text()) >> 20
                if total >= DEDICATED_MIB:
                    used = int((device / "mem_info_vram_used").read_text()) >> 20
                    found.append(Card(total, total - used))
            elif vendor == NVIDIA:
                nvidia = True
            elif vendor == INTEL and device.resolve().name == "0000:00:02.0":
                continue  # the processor's own graphics, always at this address
            else:
                return None
    except (OSError, ValueError):
        return None
    if nvidia:
        more = nvidia_cards(smi)
        if more is None:
            return None
        found.extend(more)
    return found


def cap_for(cards: list[Card] | None) -> int:
    """How many games to run at once: the worst card's, as a test picks its own."""
    if not cards:
        return DEFAULT_CAP
    ceiling = LARGE_CAP if min(c.total for c in cards) >= LARGE_CARD_MIB else DEFAULT_CAP
    fits = 1 + (min(c.free for c in cards) - HEAVY_GAME_MIB) // GAME_MIB
    return max(1, min(ceiling, fits))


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
        cards = dedicated_cards(drm, smi)
        cap = cap_for(cards)
        if cards:
            why = "; ".join(f"{c.free} of {c.total} MiB free" for c in cards)
        else:
            why = "no readable dedicated GPU memory"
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

        def machine(name: str, *cards: tuple) -> Path:
            """Each card is `(vendor, total MiB, used MiB)`; `None` leaves the file out."""
            drm = root / name
            drm.mkdir()
            (drm / "card0-DP-1").mkdir()
            for i, (vendor, *memory) in enumerate(cards):
                device = drm / f"card{i}" / "device"
                device.mkdir(parents=True)
                (device / "vendor").write_text(vendor + "\n")
                for file, value in zip(("total", "used"), memory):
                    if value is not None:
                        text = str(value * mib) if isinstance(value, int) else value
                        (device / f"mem_info_vram_{file}").write_text(text + "\n")
            return drm

        def smi(name: str, body: str) -> str:
            path = root / name
            path.write_text(f"#!/bin/sh\n{body}\n")
            path.chmod(0o755)
            return str(path)

        missing = str(root / "no-such-smi")

        def cap(drm: Path, tool: str = missing) -> int:
            return cap_for(dedicated_cards(drm, tool))

        igpu = (AMD, 512, 250)
        expect("no sysfs", cap(root / "absent"), 4)
        expect("no cards", cap(machine("none")), 4)
        expect("integrated only, a full carve-out", cap(machine("igpu", (AMD, 512, 500))), 4)
        expect("empty 8 GiB", cap(machine("eight", igpu, (AMD, 8176, 300))), 4)
        expect("empty 11 GiB", cap(machine("eleven", (AMD, 11264, 0))), 4)
        expect("empty 12 GiB", cap(machine("twelve", (AMD, 12272, 300))), 6)
        expect("empty 16 beside an iGPU", cap(machine("big", igpu, (AMD, 16368, 0))), 6)
        expect("16 GiB, 2 used", cap(machine("light", (AMD, 16368, 2300))), 6)
        expect("16 GiB, 7 used", cap(machine("half", (AMD, 16368, 7000))), 5)
        expect("16 GiB, 10 used", cap(machine("most", (AMD, 16368, 10240))), 2)
        expect("16 GiB, 12 used", cap(machine("full", (AMD, 16368, 12288))), 1)
        expect("full card", cap(machine("brim", (AMD, 16368, 16368))), 1)
        expect("8 GiB, 4 used", cap(machine("eightbusy", (AMD, 8176, 4096))), 1)
        for used in range(0, 16368, 64):
            free = 16368 - used
            games = cap_for([Card(16368, free)])
            fits = HEAVY_GAME_MIB + (games - 1) * GAME_MIB <= free
            expect(f"{free} MiB free holds {games}", fits or games == 1, True)
            expect(f"{free} MiB free, within 1 and 6", 1 <= games <= LARGE_CAP, True)
        mixed = machine("mixed", (AMD, 16368, 0), (AMD, 8176, 0))
        expect("16 and 8 GiB", cap(mixed), 4)
        uneven = machine("uneven", (AMD, 16368, 0), (AMD, 16368, 12288))
        expect("two cards, one full", cap(uneven), 1)
        expect("garbled total", cap(machine("garbled", (AMD, "lots", 0))), 4)
        expect("garbled used", cap(machine("garbled-used", (AMD, 16368, "most"))), 4)
        expect("no vram file", cap(machine("nofile", (AMD,))), 4)
        expect("no used file", cap(machine("noused", (AMD, 16368, None))), 4)
        nv = machine("nv", (NVIDIA,))
        expect("nvidia, no tool", cap(nv), 4)
        expect("nvidia, tool fails", cap(nv, smi("fails", "exit 9")), 4)
        expect("nvidia, tool garbles", cap(nv, smi("junk", "echo N/A")), 4)
        expect("nvidia, free unknown", cap(nv, smi("na", "echo '16384, [N/A]'")), 4)
        expect("nvidia, one column", cap(nv, smi("one", "echo 16384")), 4)
        expect("nvidia, tool silent", cap(nv, smi("silent", "true")), 4)
        expect("nvidia 8 GiB", cap(nv, smi("nv8", "echo '8192, 7900'")), 4)
        expect("nvidia 16 GiB", cap(nv, smi("nv16", "echo '16384, 15900'")), 6)
        expect("nvidia 16, full", cap(nv, smi("nvfull", "echo '16384, 4096'")), 1)
        two = smi("nvboth", "echo '16384, 15900'; echo '8192, 3000'")
        expect("nvidia 16 and a busy 8", cap(nv, two), 1)
        both = machine("both", (AMD, 16368, 0), (NVIDIA,))
        expect("AMD 16 beside unreadable NVIDIA", cap(both), 4)
        expect("discrete Intel or unknown", cap(machine("arc", (INTEL,))), 4)
        expect("unknown vendor", cap(machine("virt", ("0x1af4",))), 4)

        committed = CONFIG.read_text()
        expect("the committed cap", GROUP_LINE.findall(committed), [str(DEFAULT_CAP)])
        out = root / "out" / "nextest.toml"
        for name, used, want in (("write", 0, LARGE_CAP), ("write-full", 12288, 1)):
            drm = machine(name, (AMD, 16368, used))
            args = nextest_args({}, drm, missing, CONFIG, out)
            expect(f"{name} args", args, ["--config-file", str(out)])
            written = out.read_text() if out.is_file() else ""
            expect(f"{name} cap", GROUP_LINE.findall(written), [str(want)])
            expect(
                f"{name}: only the cap differs",
                GROUP_LINE.sub("", written),
                GROUP_LINE.sub("", committed),
            )
        big = root / "write"
        expect("forced", nextest_args({"GPU_VRAM_CAP": "4"}, big, missing, CONFIG, out), [])
        small = machine("write-small", (AMD, 8176, 0))
        expect("small card args", nextest_args({}, small, missing, CONFIG, out), [])

    for line in failures[:20]:
        print(f"gpu-vram-cap selftest: {line}", file=sys.stderr)
    if not failures:
        print("gpu-vram-cap selftest: ok")
    return 1 if failures else 0


if __name__ == "__main__":
    if sys.argv[1:] == ["selftest"]:
        sys.exit(selftest())
    for arg in nextest_args():
        print(arg)
