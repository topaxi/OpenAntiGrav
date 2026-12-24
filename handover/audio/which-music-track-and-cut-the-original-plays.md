---
status: re-first
titles: [pulse, pure, hd]
updated: 2026-12-24
summary: "Which track a Pulse or Pure menu or circuit plays, and which of HD's four front-end cuts, are unread"
---

# Which track and which cut the original plays

Evidence: [pure-status.md](../../docs/formats/pure-status.md#music-recovered-by-name-and-played),
[hd-status.md](../../docs/formats/hd-status.md#music-plain-mp3-declared-the-way-the-psp-titles-declare-theirs),
[HD `sound.md`](../../docs/ghidra/functions/ps3-hdfury-eu/sound.md#music_buildfeshiptrackpath-the-front-ends-second-track).

## Open

- **Pure and Pulse:** which track a menu or circuit plays is unestablished (the menu plays
  `MUSIC_TRACK`, a fixed index). Pure's `MusicSelection_Screen` and `Music Order` are named in
  `.rodata` and unread. Pulse's soundtrack is still found by its entries (`oag_title::Music::tracks`
  is `None`), because switching would reorder its race playlist and needs its own before and after.
- **HD:** which of the four front-end cuts plays is unread; `oag_hd::names::FRONT_END_MUSIC` (base
  stereo) is chosen. The `_fury` cuts are different encodes (a 4x size gap), and which plays when is
  unwired. `Music_BuildFeshipTrackPath` (`0x0017acc0`, 78) has no static caller: the static route is
  exhausted.

## Next Steps

1. Capture HD's front-end audio on a muted RPCS3 (`scripts/rpcs3-drive.py`), or grep `RPCS3.log` for
   the `cellFsOpen` path; break on `0x0017acc0` in the same boot.
2. Read `MusicSelection_Screen` and `Music Order` on Pure.
