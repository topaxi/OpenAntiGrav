---
status: re-first
titles: [pure]
updated: 2026-09-25
summary: "What selects Pure's Phantom.vex hull (find the send-side flag write); the VR set's second flag; one POB name"
categories: [gameplay, tooling]
---

# Wipeout Pure: the Phantom hull selector and a few unread names

A Pure race loads and drives; its entry names and collision classes are recovered
([pure-status.md](../../docs/formats/pure-status.md),
[ship-models.md](../../docs/ghidra/functions/psp-pure-usa/ship-models.md)). Left:

## Open

- The overlap between the fifteen triple-chained anchors and `exhaust.md`'s ten pre-existing IDs is unestablished.
- **What selects `Phantom.vex` is now mostly read, 2026-09-08.** The call site (`FUN_08927dac` on `psp-pure-usa`, `FUN_08927694` on `psp-pure-eu`, structurally identical) reads one flag byte out of a synced ad-hoc-multiplayer network object (`"NetObjectGlobalsStructure"`, confirmed by `FUN_0889dcec`'s own `sceNetAdhoc*` calls and log strings) - not a speed-class comparison. **What is still open is narrower now**: every function on the trail is a receive/apply path; nothing found yet writes the byte on the local player's own slot before it is broadcast. Full chain, confidence and the field-registration cross-check: `docs/ghidra/functions/psp-pure-usa/ship-models.md`. Nothing should be wired to a speed-class comparison on the strength of the name alone - that was already true and is now measured, not assumed.
- **What `VR` is, partly answered 2026-11-16.** `VR\Ship.vex` is the Classic league's hull (`PI_Track` `type="Classic"`, wired: `ship-models.md`, "What selects the VR hull"). The rest of the set (`vr_bomb`/`vr_mine`/`vr_shield`, `vr_env.tga`, `ship_classic.bnk`) follows a second flag, `TrackStartup.xml`'s `<VrFx Type="1"/>`: see `handover/rendering/pure-classic-league-vr-set.md`.
- **`Data\Psys\WO_SHIP_ENGINEFLARE.POB` resolves to nothing**, on either pressing, while all 26 `Data\Psys\WO_*.POB` literals the binary itself lists do. `Data\Ships\Feisar\Ship.vex` (and its two Phantom siblings) name it in a `Name` attribute and no other team's hull does. Authoring leftover or a name the code rewrites - unread.

## Next Steps

- **If picked up again: find the *send*-side write to `DAT_08b174fc + 0x90 + slot` on `psp-pure-usa`.** All four writers named by `get_xrefs_to 0x08b174fc` are now read (`ship-models.md`), and all four are receive/apply paths for the synced `NetObjectGlobalsStructure` - none of them decides whether *this* player has Phantom unlocked. Look for whatever populates the local player's own copy of that structure before `FUN_08901f8c`'s sync fires - `Unlock Phantom Class` (`0x08a7c848`) or an unlock-flags struct is the more promising lead than another network-object function at this point. **A dead end already checked**: `FUN_08804bf8`/`FUN_08804c38` (the array get/set helpers the Phantom check and the sync callbacks both use) are generic - 50+ unrelated callers across the whole engine - so tracing *their* other callers does not narrow this; the local-write site needs either a direct byte-write search around `+0x90` or a PPSSPP capture of an actual ad-hoc session, not more static xref-walking of these two helpers.
