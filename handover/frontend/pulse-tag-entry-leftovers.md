---
status: ready-to-wire
titles: [pulse, pure]
updated: 2026-12-25
summary: "Pulse tag entry: Cross advance and Up/Down autorepeat are not modelled; PS2 and Pure unmeasured"
---

# Pulse's `<TagInput>` entry: what is left

`<TagInput>` is parsed, drawn and wired (`oag_ui_screens::tag_entry`, `oag_pulse::tag_input`;
[fexml.md](../../docs/formats/fexml.md), "`TagInput`"). The original's buttons are measured
([menu-sounds.md](../../docs/ghidra/functions/psp-pulse-usa/menu-sounds.md), "`TagInput`, the
text-entry widget").

## Open

- **Two of the original's button behaviours are not ported** (`TagEntry::update`): Cross on a cell
  advances like Right, and holding Up or Down repeats (after 10 frames, then every 2). Our Circle
  cancels and Square deletes (chosen); the original's Circle steps back and it has no cancel.
- **The cap that stops the cursor one short of the confirm slot is unmeasured** (flag `+0x129`,
  count `FUN_088ca80c`; the `AllowBlank` attribute is the candidate).
- **Unmeasured on Pure and PS2 Pulse.** Pure has both a `TagInput` and the firmware OSK; which one
  its screens use is unread.
- **`Data.wad` entry `0xb94fe6f9` has no recovered name** (`just mine-names`).

## Next Steps

1. Port the Cross advance and the autorepeat.
2. Capture Pure's name entry on PPSSPP.
