---
status: measure
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-09
summary: "Our driver now leads Rocket and Cannon shots (accuracy up well past noise, hit totals flat); the Plasma lever is still open"
size: M (40)
difficulty: medium (45)
---

# Our AI's aim lean rarely engages

Lane `ai-aim-steer` built `oag_ai`'s `driver/aim.rs`: our driver holding a Rocket, Plasma
(or charging a bolt) or Cannon leans toward the rival `Driver::aimable` accepts, on a
straight with 250 units of straight road past it. Measured in `docs/gameplay/ai.md`,
"Lining up a shot": Pulse Cannon rounds and hits rise, hits per shot do not move for any
of the three, lap and rescues sit inside the noise band.

Lane `ai-aim-steer`'s follow-up added the lead (`oag_ai::Rival::drift`, `oag_ai::Shot`,
`led_miss`, `Driver::leads`): the lean aims where the rival will be and a Rocket's and a
Cannon's trigger wait for a predicted miss under 4 units. Measured in the same section,
"Leading the target": Rocket hits per shot 0.53 to 0.75 (Pulse), 0.66 to 0.79 (HD);
Cannon hits per round 0.80 to 0.93 and 0.85 to 0.98; lap, walls, rescues, shield inside
the noise band.

## Open

- **Fewer, better shots, not more hits.** Total Rocket hits do not rise: a Rocket held
  for a lead that never comes is carried unused to the end (Pulse 167 to 236).
- **The Plasma does not gain.** Its press is not gated (gating it left most bolts unused);
  leaning through the 1 s charge does not line the release up: 0.42 hits per bolt off and
  on with Plasmas handed out.
- HD armed walls rose 543 to 727 (about 1.8 of the per-seed standard deviation); total
  walls and rescues did not.

## Next Steps

1. Rocket: let a held Rocket fire on the plain gates once it has waited for a lead past a
   chosen time, so accuracy holds without carrying the pickup to the end; measure unused
   and total hits against the nudged arm.
2. Plasma: read the rival's drift over the charge (`OAG_SWEEP_DIAG=1`, `SHOT` lines) to
   see whether any prediction over ~2 s beats none; if not, leave the Plasma's lean at
   zero once step 3 makes it per weapon.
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
