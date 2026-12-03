---
status: measure
titles: [pulse]
updated: 2026-12-03
summary: "Pulse's RULES row plays HD's Eliminator, online and LAN too; pace and a Pulse measurement are open; HD's TARGET is not networked"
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
- **HD's and Omega's own score `TARGET` pick is not carried over the network** (their room races the slider's
  minimum). The trap for whoever wires it: `score_law::picked_target` drops a network target that is not one of
  `ScoreTarget::steps()`, and a `Slider` target has no steps, so it must first be taught the slider's.
- **An online room defaults WEAPONS on for every mode**, Time Trial, Speed Lap and Zone included (its row can turn
  them off). A LAN host follows the mode's own rule and does not read the RACE page's WEAPONS row, so a LAN Single
  Race set to OFF still has weapons (ADR-0071: "LAN hosts keep the originals' race"). Whether either should change
  is unasked.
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
