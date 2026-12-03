---
status: measure
titles: [pulse]
updated: 2026-12-03
summary: "Pulse's RULES row plays HD's Eliminator (score, L1 flip, field strip), online and LAN included; pace, KILLS over the network and a Pulse measurement are open"
---

# Pulse's FURY Eliminator: what is left

2026-12-02, lane `pulse-elim-rules`. Landed: the Racebox's `RULES` row (Eliminator only, Pulse only), HD's
score law, the L1 half turn and no wrong-way kill under FURY, the field strip down the left of the HUD (fallback
layer), a custom campaign event's `rules` key. Law and wiring: `docs/gameplay/race-modes.md`, "Pulse's FURY rule
set"; strip: `docs/ui/hud.md`, "The Eliminator field strip".

## Open

- **Pace is HD's, not Pulse's.** `ScorePaceTerms::WITH_REPULSER_AND_SHURIKEN` was tuned for a draw holding the
  Repulser and Shuriken, which Pulse's roster has; the length of a Pulse FURY race to 200 points has not been
  compared with HD's (median ten laps at Novice on Vineta K). With the player parked, seeds 1, 5 and 9 ran eight game-minutes
  and twelve laps without a craft reaching 200 (best 136, 125, 147), so a FURY race on Pulse is long unless the player scores.
- **No strip in a split-screen race.** The split views draw their own layouts (`SplitHud_Pulse.toml`) and
  `splice_field_strip` is not applied to them; a two-player FURY race shows scores and `TARGET ( 200 )` only.
- **The network carries FURY (landed 2026-12-03), but not `KILLS`.** An online or LAN PULSE Eliminator ends at the
  mode's default of 5 whatever the RACE page's `KILLS` row says (`RaceParams` has no kill target); HD's and Omega's own
  score `TARGET` pick is dropped the same way. Both are one more field beside `eliminator_score_target`.
- **The strip has no original.** Ours, chosen: placement (left, clear of the lap panel and the kill column), art
  and colours. The count labels HD writes at its ends (`ShipsBehind`, `ShipsInFront`) are not drawn.
- **FURY's TARGET steps are HD's** (200 to 600 by 20, `ScoreTarget::Range`); Pulse authors no slider of its own,
  so a Pulse-measured range is not known.
- **Pure** has a kill Eliminator, no flip and no strip fragment; it was left out (`FuryRules::field_strip`
  is the hook).

## Next Steps

1. Run a parked-player FURY race on the four Pulse seeds `eliminator_finish_ground_truth` uses and compare the
   finish time with the kill race's.
2. Splice the strip into the split-screen layouts (`oag_hud::split_hud`) once the maintainer says it is wanted there.
