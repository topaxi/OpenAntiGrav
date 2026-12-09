---
status: measure
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-09
summary: "Our driver's aim lean (Rocket, Plasma, Cannon) is built but on for ~2% of armed ticks: hits per shot do not rise"
size: M (40)
difficulty: medium (45)
---

# Our AI's aim lean rarely engages

Lane `ai-aim-steer` built `oag_ai`'s `driver/aim.rs`: our driver holding a Rocket, Plasma
(or charging a bolt) or Cannon leans toward the rival `Driver::aimable` accepts, on a
straight with 250 units of straight road past it. Measured in `docs/gameplay/ai.md`,
"Lining up a shot": Pulse Cannon rounds and hits rise, hits per shot do not move for any
of the three, lap and rescues sit inside the noise band.

## Open

- The lean is on for about 1.5-2 % of armed ticks: an armed craft mostly has nobody
  noticed ahead (`Reflex`, awareness 120), or a rival inside 40 units, or no straight
  road to it. Widening the range floor to 25 and the cone to 0.85 did not change that.
- At a Plasma release the nearest craft ahead is within 2 units of the nose 38 % of the
  time, lean or not. A lean that does not reach that number cannot raise hits.

## Next Steps

1. Read where an armed craft's target actually is when it fires (range, bearing, lateral
   speed) with `OAG_SWEEP_HAND=plasma` on `aim_steer_sweep`; decide whether the lever is
   a lead (aim where the rival will be at release plus flight time, which `Rival` cannot
   carry today: it has no lateral velocity) or a longer-lived aim (lean while closing
   from beyond `weapon_range`).
2. Whatever is tried: the lean-off nudged arm (`OAG_SWEEP_NOISE`) is the bar, and
   `05_Track`'s dive (line index ~1100-1225) is where a careless lean shows up first
   (armed rescues).
3. Once the lever lands: make the lean tunable per unguided weapon (Rocket, Plasma,
   Cannon each with its own strength in `oag_ai::Tuning`, on by default, no global off
   switch; maintainer 2026-12-09), so a weapon whose sweep shows no gain can be set
   to zero without touching the others. Per weapon: `PULL` (strength, 0 is off),
   `MIN_RANGE`, a range ceiling (today the shared `weapon_range`, 200), a lead time
   (if the lever is a lead: where the rival will be at impact), and the timing: when
   to start leaning before release and how long to hold it. The timing matters most
   for the Plasma, whose bolt charges before it leaves: the lean has to start early
   enough and hold through the charge, and a lead has to cover charge time plus
   flight time. The charge time and projectile speed come from the disc's weapon
   tables, never retyped as tuning; only the lean's own start/hold is a tuning value.
   Stay shared: `RECOVERY`, `MARGIN` (track safety) and `awareness_range` (what the
   pilot sees, the main limiter today).
4. Expose the per-weapon lean values to mods (maintainer 2026-12-09, "might also be
   interesting for the modding api"). Nearest existing surface: `oag-mod.toml`'s
   `[weapon-stats.<mode>.<weapon>]` tables (`crates/mod/src`); a sibling table for our
   driver's lean per weapon fits it. They change the simulation, so they belong in
   what a race hashes and what a joiner mounts (ADR-0103), and the change updates
   `assets/mods/examples/.claude/skills/oag-mod-author/SKILL.md` in the same commit
   (CLAUDE.md, "A mod API change updates the mod author skill").
5. Scale the lean and the lead by `oag_ai::Difficulty` (maintainer 2026-12-09), the way
   `difficulty.rs` degrades a competent driver: Ace keeps today's law unchanged; lower
   levels take a share of the rival's drift for the lead ("lead skill", little or none at
   Novice) and a weaker `PULL`, optionally a small aim error. With step 3 the values
   become per weapon x per level.
