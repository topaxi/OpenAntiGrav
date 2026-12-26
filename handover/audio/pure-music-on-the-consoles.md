---
status: ready-to-wire
titles: [pure, pulse]
updated: 2026-12-26
summary: "Pure's music already plays on both console ports; open are a listen on real consoles and the song-title line the desktop shows"
---

# Pure's music on the consoles

Evidence: [psp-audio.md, "Music on the PSP"](../../docs/formats/psp-audio.md#music-on-the-psp),
[pure-status.md](../../docs/formats/pure-status.md#music-recovered-by-name-and-played).

Neither port needs a change for Pure's music. The disc's files are `Data\Music\frontend.at3`
for the menu and 19 `music.at3` tracks named by the `PI_Music` nodes; the PSP reads them off
the ISO and the 3DS converter writes them as `music/`, both through the title's declaration.

## Open

- **Not heard on a real console.** PPSSPP (19 songs) and Azahar (2 songs) only; Pure's song
  lengths differ from Pulse's, so the card figures of a real run are not known.
- **The song title line.** The desktop shows the artist and the song over a race, for Pulse
  and for Pure (`Title::now_playing`). Neither port draws it. Size: a small HUD addition in both
  ports over `oag_hud::now_playing`, confidence 40 (nobody has read what the ports' HUD can take).

## Next Steps

1. Play a Pure race on each real console and read the `music` line of the log (starved frames,
   underruns, errors).
2. Decide whether the ports draw the song title line.
