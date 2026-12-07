#!/usr/bin/env python3
"""A ratchet on `clippy::too_many_arguments` exemptions.

A function with more than seven parameters is exempted by an `#[allow]` or
`#[expect]` naming `clippy::too_many_arguments`. Each exemption is a call site
that cannot say which argument is which, and several same-typed ones can swap
without the compiler noticing. The cure is a parameter struct with named fields
(`BuildOptions` in `crates/mesh/src/mesh_render/build_options.rs` is the worked
example), not another exemption.

So the count per file may only shrink:

- a file not in `BASELINE` may carry none;
- a file in `BASELINE` may not carry more than its row;
- a row above the file's real count must be lowered, and a row for a file with
  none (or that no longer exists) deleted, so the baseline is always exact and
  a removed exemption cannot be quietly spent on a new one.

`--print` writes the current counts as a `BASELINE` body, for a new row set.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MARK = re.compile(r"too_many_arguments")

BASELINE: dict[str, int] = {
    "crates/ai/src/original/field.rs": 1,
    "crates/ai/src/original/rail.rs": 1,
    "crates/ai/src/plan.rs": 3,
    "crates/avcodec/src/native.rs": 1,
    "crates/fx/src/beam/pipeline.rs": 2,
    "crates/fx/src/exhaust.rs": 1,
    "crates/fx/src/psys/layers.rs": 1,
    "crates/fx/src/psys/quad.rs": 1,
    "crates/fx/src/psys/roll.rs": 1,
    "crates/fx/src/weapon_quads.rs": 1,
    "crates/game/src/app/campaign_stage.rs": 1,
    "crates/game/src/app/menu_stage/screens.rs": 4,
    "crates/game/src/app/menu_stage.rs": 1,
    "crates/game/src/app/picker_stage.rs": 2,
    "crates/game/src/app/race_stage/endrace.rs": 2,
    "crates/game/src/app/race_stage/endrace_touch.rs": 1,
    "crates/game/src/app/race_stage/ghost.rs": 1,
    "crates/game/src/app/race_stage.rs": 3,
    "crates/game/src/app/session/timing.rs": 1,
    "crates/game/src/app/stage.rs": 3,
    "crates/game/src/boot/screens.rs": 2,
    "crates/game/src/campaign.rs": 4,
    "crates/game/src/capture/campaign_page.rs": 3,
    "crates/game/src/capture/endrace_page.rs": 3,
    "crates/game/src/capture/endrace_touch_page.rs": 1,
    "crates/game/src/capture/join_page.rs": 2,
    "crates/game/src/capture/menu_page.rs": 3,
    "crates/game/src/capture/presented.rs": 1,
    "crates/game/src/capture/preview_pass.rs": 1,
    "crates/game/src/capture/pure_chain_page.rs": 1,
    "crates/game/src/flyer.rs": 2,
    "crates/game/src/hud_countdown.rs": 1,
    "crates/game/src/hud_medal.rs": 1,
    "crates/game/src/hud_overlay.rs": 3,
    "crates/game/src/hud_views.rs": 3,
    "crates/game/src/loading/layout.rs": 1,
    "crates/game/src/preview/track_model.rs": 1,
    "crates/game/src/preview.rs": 5,
    "crates/game/src/race_capture/overlays.rs": 1,
    "crates/game/src/render/resources.rs": 1,
    "crates/game/src/render/text.rs": 2,
    "crates/game/src/render.rs": 2,
    "crates/game/src/scoreboard.rs": 1,
    "crates/game/src/team_hull.rs": 1,
    "crates/game/src/track_panel.rs": 1,
    "crates/game/tests/drive_ground_truth.rs": 2,
    "crates/mesh/src/capture.rs": 2,
    "crates/mesh/src/mesh/rcs/cap_scroll.rs": 1,
    "crates/mesh/src/mesh/rcs/chevron_pulse.rs": 1,
    "crates/mesh/src/mesh/rcs/lightmapped_emissive.rs": 1,
    "crates/mesh/src/mesh/rcs/pad_ne.rs": 1,
    "crates/mesh/src/mesh/rcs/water.rs": 1,
    "crates/mesh/src/mesh_render/astc.rs": 1,
    "crates/mesh/src/mesh_render/zone.rs": 1,
    "crates/mesh/tests/zone_spu_light.rs": 1,
    "crates/post/src/bloom/stamps.rs": 1,
    "crates/post/src/hd_bloom.rs": 1,
    "crates/post/src/hd_zoom/host.rs": 1,
    "crates/post/src/hd_zoom.rs": 2,
    "crates/post/src/motion_blur/lattice_tests.rs": 1,
    "crates/post/src/omega_tonemap.rs": 2,
    "crates/post/src/pass.rs": 2,
    "crates/present/src/perf.rs": 1,
    "crates/present/src/upscale.rs": 1,
    "crates/raceplay/src/drawable/draw.rs": 2,
    "crates/raceplay/src/drawable.rs": 2,
    "crates/raceplay/src/gantry.rs": 1,
    "crates/raceplay/src/hud/model_raster.rs": 1,
    "crates/raceplay/src/hud.rs": 2,
    "crates/raceplay/src/load/cameras.rs": 1,
    "crates/raceplay/src/load/gantry_visibility.rs": 1,
    "crates/raceplay/src/load/geometry.rs": 1,
    "crates/raceplay/src/load/roster.rs": 1,
    "crates/raceplay/src/load/track_art.rs": 1,
    "crates/raceplay/src/scene/absorb_overlay.rs": 1,
    "crates/raceplay/src/scene/behind_glass.rs": 3,
    "crates/raceplay/src/scene/boost_flare.rs": 1,
    "crates/raceplay/src/scene/caustic.rs": 1,
    "crates/raceplay/src/scene/frame/particles.rs": 2,
    "crates/raceplay/src/scene/frame.rs": 3,
    "crates/raceplay/src/scene/motion.rs": 1,
    "crates/raceplay/src/scene/shine.rs": 2,
    "crates/raceplay/src/scene/split_blur.rs": 1,
    "crates/raceplay/src/scene/split_exposure.rs": 1,
    "crates/raceplay/src/scene/split_record.rs": 3,
    "crates/raceplay/src/scene/viewports.rs": 5,
    "crates/raceplay/src/scene/weapon_models.rs": 4,
    "crates/raceplay/src/scene.rs": 1,
    "crates/raceplay/src/tests/scene_build.rs": 3,
    "crates/raceplay/src/tests/windowed.rs": 1,
    "crates/rcs/src/edgeanim.rs": 1,
    "crates/render/src/ghost/pipeline.rs": 1,
    "crates/sound/src/sfx/engine.rs": 1,
    "crates/sound/src/sfx/gearbox.rs": 1,
    "crates/sound/src/sfx/leach.rs": 1,
    "crates/sound/src/sfx/slot_held.rs": 2,
    "crates/sound/src/sfx/travel.rs": 2,
    "crates/sound/src/sfx/xfade.rs": 1,
    "crates/trace/src/plan.rs": 1,
    "crates/trace/tests/autopilot_ramp_pose_walk.rs": 1,
    "crates/ui/src/menu/definition/build.rs": 1,
    "crates/ui-screens/src/campaign/draw.rs": 2,
    "crates/ui-screens/src/campaign/editor.rs": 1,
    "crates/ui-screens/src/campaign/hd.rs": 2,
    "crates/ui-screens/src/campaign/selection.rs": 1,
    "crates/ui-screens/src/endrace/draw.rs": 6,
    "crates/ui-screens/src/endrace/hd/podium.rs": 1,
    "crates/ui-screens/src/endrace/hd.rs": 3,
    "crates/ui-screens/src/endrace/modes.rs": 2,
    "crates/ui-screens/src/endrace/people.rs": 1,
    "crates/ui-screens/src/endrace/split.rs": 1,
    "crates/ui-screens/src/endrace/table.rs": 1,
    "crates/ui-screens/src/endrace/touch.rs": 1,
    "crates/ui-screens/src/pause.rs": 1,
    "crates/ui-screens/src/picker.rs": 1,
    "crates/weapons/src/detonator.rs": 1,
    "crates/weapons/src/projectile/blast.rs": 1,
    "crates/weapons/src/projectile/flight.rs": 1,
    "crates/weapons/src/projectile/launch_normal.rs": 1,
    "crates/weapons/src/projectile/rocket.rs": 1,
    "crates/weapons/src/projectile.rs": 3,
}


def counts() -> dict[str, int]:
    found: dict[str, int] = {}
    for path in sorted((ROOT / "crates").rglob("*.rs")):
        if "target" in path.relative_to(ROOT).parts:
            continue
        n = sum(
            1
            for line in path.read_text(encoding="utf-8", errors="replace").splitlines()
            if MARK.search(line) and not line.lstrip().startswith("//")
        )
        if n:
            found[str(path.relative_to(ROOT))] = n
    return found


def main() -> int:
    found = counts()
    if "--print" in sys.argv:
        for name, n in found.items():
            print(f'    "{name}": {n},')
        print(f"# total {sum(found.values())}")
        return 0
    errors = []
    for name, n in found.items():
        allowed = BASELINE.get(name, 0)
        if n > allowed:
            errors.append(
                f"{name}: {n} `too_many_arguments` exemptions, the baseline allows {allowed}. "
                "Take a parameter struct instead of adding one."
            )
        elif n < allowed:
            errors.append(f"{name}: down to {n}; lower its BASELINE row from {allowed}.")
    for name in BASELINE:
        if name not in found:
            errors.append(f"{name}: no exemption left; delete its BASELINE row.")
    for e in errors:
        print(e, file=sys.stderr)
    if not errors:
        print(f"too_many_arguments: {sum(found.values())} exemptions in {len(found)} files, none added")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
