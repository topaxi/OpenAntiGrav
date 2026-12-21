---
status: ready-to-wire
titles: [all]
updated: 2026-12-21
summary: "A windowed --race never prints final_state_hash or stops at a tick; a dev hook would let window-path refactors be proved by hash"
size: S (60)
difficulty: easy (60)
---

# A windowed race cannot report its state hash

## Open

A windowed `oag-game --race` runs until closed and prints no `final_state_hash`, and `--race`
refuses `--drive`. So a refactor of the window's own path (`Stage::race`, `Stage::race_loading`,
the frame loop behind a surface) cannot be proved old against new by hash. Lanes so far fell back to
two halves: a `--drive` walk into a race, which builds the same `Session` a window does and gives
the hash at tick N, and a windowed run under Xvfb with lavapipe that proves only "no panic" and a
screen grab. That pair leaves the surface present itself unproved by hash.

Software Vulkan for a windowed run under Xvfb works on the workstation since 2026-12-21:
`env -u WAYLAND_DISPLAY WINIT_UNIX_BACKEND=x11 DISPLAY=:9N VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`
(member rules, "Display").

## Next Steps

1. Add a dev-cli option to the windowed race (for example `--ticks N` honoured by the window path)
   that logs `final_state_hash` at tick N and exits, the same line the headless path prints.
   It belongs in `crates/game/src/app/`, behind the `dev-cli` feature.
2. Prove it: the windowed and headless runs of one seed print the same hash at the same tick on
   Pulse and HD.
3. Name it in `member-rules.md` as the windowed proof for a window-path change.
