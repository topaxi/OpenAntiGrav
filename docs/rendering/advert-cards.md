# Advert boards: `graphics.advert_cards`

Each advert board on a circuit is a model drawn through its own camera into its own texture
(HD/Fury 512 x 256, Pulse 128 x 128), one render pass per board per frame, ahead of the scene
pass that samples it (`crates/raceplay/src/adverts.rs`). On a Galaxy S21 the passes show in the
dev fps overlay as `advert card` (`oag_gpu::skip`, `advert-draws`; `docs/tools/android.md`).

| Value | What is drawn |
| --- | --- |
| `on` (default) | Every board, at the title's size, every frame: what the original does. |
| `half-rate` | Every board at the title's size, redrawn every other frame. The boards alternate, so half of them draw on any one frame. |
| `half-res` | Every board every frame, into a target half as wide and as tall (the track samples it with the same UVs). |
| `off` | Each board drawn once, on the first frame a view can see it, at 3.0 s on the scenery clock (HD's FX-350 logo is whole there, 3.0 s of its 4.5 s loop) and left as it was. The loops differ per advert and their lengths are not read generically, so 3.0 s is chosen, not measured. |

Rules:

- **The start gantry (slot 8 where a title draws it as a card) is never reduced**: its 3-2-1 is
  race information. It is drawn at full size every frame under every value.
- A board is always drawn on the first frame a view shows it, so a board never shows an empty
  target, whatever the value.
- Read when a race loads (the targets are sized then); the menu row says so.
- Chosen, not measured: the values are this project's, the original has no such choice.

## The video screens

2048's track screens play a movie ([2048-status.md](../formats/2048-status.md), "Video
screens") and follow the same setting: `on` uploads every movie frame, `half-rate` every other
one, `half-res` decodes into 384x256 (128x64 a screen) instead of 768x512, and `off` decodes the
one frame at 3.0 s on the scenery clock when the race loads and leaves it.

Measured: `video_screens::tests::advert_cards_sets_how_the_screens_play` (`#[ignore]`d, needs
the 2048 package and a GPU).

Test: `adverts::tests::the_advert_setting_reduces_the_adverts_and_never_the_gantry`
(`#[ignore]`d, needs the HD image and a GPU).
