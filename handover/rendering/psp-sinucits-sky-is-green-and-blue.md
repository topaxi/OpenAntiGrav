---
status: measure
titles: [pure]
updated: 2026-12-30
summary: "On the PSP port Pure's Sinucit has a green and blue sky; the desktop and the 3DS draw it violet. Cause unread"
size: S (35)
difficulty: easy (40)
kind: bug
---

# The PSP port draws Sinucit's sky green and blue

Seen on 2026-12-30 in stills of `08_Sinucit` at race time 0:44.0, a Pure single race: the sky
between the walls is bright green at its lower edge and blue above on the PSP port, violet with
the circuit's white signs in it on the desktop and on the 3DS port. The rest of the picture has the same
colours on all three. Older than the weapon effects' glow: the stills before that change show it too.

## Open

- Whether the PSP still and the other two were made from the same disc. The pressings' skies may
  differ, so this comes first.
- Where the colours part: the ISO race's own reading of the sky (`ports/psp/race/src/disc.rs`, the
  `sky` pieces), its texture's palette and channel order, its vertex colours, or a layer blended wrongly.
- Whether the real console shows it, and whether any other circuit of Pure does.

## Next Steps

1. Take the three stills again from one disc, with no weapons and no boost, on Sinucit and on a second Pure circuit.
2. If only the PSP differs, draw the sky alone (every other part off), first untextured, then
   without its vertex colours: that names the wrong half.
3. Mend it where the sky's pieces are read, with a test over the disc's colours, and look on the real console.
