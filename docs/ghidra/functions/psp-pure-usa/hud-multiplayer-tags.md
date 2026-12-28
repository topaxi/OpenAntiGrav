# Pure's multiplayer name tags

**Binary:** `PSP_GAME/SYSDIR/BOOT.BIN` (Pure, PSP, USA), image base `0x08804000`. Static, read 2026-12-27; a
multiplayer race was not seen running. The PSP relocations are not applied in this database: a constant such as
`0x24231c` is an offset from the image base.

| Address | Name | Conf | Purpose |
| --- | --- | ---: | --- |
| `0x0881fcfc` | `MpTagHud_Construct` | 78 | Builds the tag object `(this, path)`: a child screen `MPTag_HUD` at `+0x40`, no crafts bound (`+0x44`), widgets unbound (`+0x48`) |
| `0x08820290` | `MpTagHud_BindWidgets` | 85 | Looks up `MPTag_HUD->PlrTag%d` for 0 to 7 into `+0x4c` |
| `0x0881fee0` | `Hud_UpdateMultiplayerTags` | 82 | `(dt, this)`: places, fades and fills the eight tags each frame |

The same object as Pulse's ([hud-game-options.md](../psp-pulse-usa/hud-game-options.md), "Multiplayer Tags"),
with another reach and another text.

## The law

Per entry (stride `0x10`: craft `+0x5c`, active byte `+0x60`, fade `+0x64`), read at instruction level:

1. An inactive entry, a craft `0x0892410c` rejects, or one whose state is neither 1 nor 2 gets the empty string.
   Pulse's call in that place is the visible-section test; Pure's callee was not read (60).
2. The fade rises by `dt * 1.2` up to 1. The anchor is the craft's position raised by `fade * 2.0` on world Y.
   Both as in Pulse.
3. With `d` the distance the projection returns:
   - `d < 20`: `(d - 10) * 0.1`, never below 0, so a craft nearer than 10 has no tag;
   - 20 to 200: 1;
   - `d > 200`: `1 - (d - 200) * 0.01`, so gone at 300.
   Alpha is the smaller of that and the fade; the colour is white.
4. The scale is 0.5 up to 200, then `0.5 * (0.5 + 0.5 * f)` with `f` the distance term: half size at 300.
5. The text is the **first three characters** of the player's name (`0x08820208` to `0x08820228` copy three bytes
   and end the string).

Pulse has no near fade, is full to 20 and gone at 60, keeps one size and prints the whole name. No option switches
Pure's tags off in this function; Pulse tests `g_multiplayer_tags_on` here.

`Data\XML\MPTag_HUD.xml` (EU disc, `Data.wad`): eight texts, `HUD` face, scale 0.5, centred, bottom aligned, border
`0x40000000`.

## While looking back

Confidence **80**. The multiplayer race constructor `0x088154a0` attaches the race HUD (`Hud_Construct`,
`0x0881e2a4`) and the tag object side by side under the race. The look-back branch (`0x0892195c`) clears the visible
bit of the race HUD alone, and the tag update tests no look-back state. So the tags stay on, as in Pulse
([look-back.md](../psp-pulse-usa/look-back.md), "The multiplayer tags stay on").

**Ours:** wired (`oag_title::HudLayouts::player_tags`, layout and `TagLaw`; `oag_hud::player_tags`), in a
split-screen or network race. The projection reaches the law's own end (300), not the reticle's 250. A `MULTIPLAYER TAGS` row is offered on Pure too, on by default: the original has no
switch. A player with no name stored is `P1` to `P4` here, since three letters of `Player N` read the same for
all (ours). Tested by `player_tags_ground_truth::pures_two_people_are_tagged_with_three_letters_of_their_name`.
