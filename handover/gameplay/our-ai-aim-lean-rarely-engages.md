---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-10
summary: "Our driver's aim is per weapon (Tuning::aim, swept: Cannon and Rocket lean and lead, Plasma neither); open: mod exposure and difficulty scaling"
size: M (35)
difficulty: medium (40)
---

# Our AI's aim lean rarely engages

Lane `ai-aim-steer` built `oag_ai`'s `driver/aim.rs` (the lean toward the rival a driver
would shoot) and its follow-up the lead (`Rival::drift`, `Shot`, `led_miss`,
`Driver::leads`). Lane `ai-aim-tuning` made every value per weapon
(`oag_ai::Tuning::aim`, `WeaponAim` for the Rocket, Plasma and Cannon; `Shot` names its
weapon) and set them from a per-weapon sweep on Pulse and HD, confirmed on fresh seeds:
the Cannon and the Rocket lean (pull 0.8) and lead (3 s, 4 units), the Plasma does
neither (the Rocket's pull 0 tied on hits but moved two Omega ground-truth races). Measured in `docs/gameplay/ai.md`, "Per weapon". Total hits
against the earlier shared values are a tie on every weapon; the Rocket's lead against no
lead at all is the one gain in totals (+90 on Pulse, two seed sets).

## Open

- The values are not reachable by a mod and do not scale with difficulty.

## Next Steps

1. Expose the per-weapon values (`WeaponAim`'s fields) to mods (maintainer 2026-12-09,
   "might also be interesting for the modding api"). Nearest existing surface:
   `oag-mod.toml`'s `[weapon-stats.<mode>.<weapon>]` tables (`crates/mod/src`); a sibling
   table for our driver's aim per weapon fits it. They change the simulation, so they
   belong in what a race hashes and what a joiner mounts (ADR-0103), and the change
   updates `assets/mods/examples/.claude/skills/oag-mod-author/SKILL.md` in the same commit
   (CLAUDE.md, "A mod API change updates the mod author skill").
2. Scale the lean and the lead by `oag_ai::Difficulty` (maintainer 2026-12-09), the way
   `difficulty.rs` degrades a competent driver (`Difficulty::tune` carries `Tuning::aim`
   through unchanged today): Ace keeps today's values; lower levels take a smaller
   `WeaponAim::lead` share ("lead skill", little or none at Novice) and a weaker `pull`,
   optionally a small aim error. Per weapon x per level.
3. The sweep harness for either: `crates/raceplay/tests/aim_steer_sweep.rs`,
   `OAG_SWEEP_ARMS` (per-weapon values per arm) and `OAG_SWEEP_FIRST_SEED` (a
   confirmation on seeds a grid never saw).
