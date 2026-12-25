# The player's own skins: where Pulse finds them and what it makes of them

`psp-pulse-usa`, `BOOT.BIN`. **Static reading only; nothing here was run.** The
file layout inside a skin is [`ship-skin.md`](ship-skin.md). What this engine
does instead is [player skins](../../../gameplay/player-skins.md).

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0888ccbc` | `Skin_AttachSavedSkins` | 82 |
| `0x0888c408` | `Dlc_RefreshInstalled_q` | 62 |
| `0x088bd9dc` | `FriendPopUp_UpdateSkinStatus_q` | 62 |

## A saved skin becomes one more `PI_ModelSkin`

`Skin_AttachSavedSkins` (`0x0888ccbc`):

1. Removes the registry's `FE_ModelSkin` pick.
2. Walks the memory stick's directory entries for names that start `UCES00465D`
   followed by `TEAMSKIN`. Each such directory is mounted under `PID<name>`
   (skipped when a device of that name is already there) and its `IMAGE.DAT`
   read through it.
3. Takes the file only when it reads `0x6920` or `0x60e0` bytes (a larger one
   than `0x60f0` is not read). `0x60e0` is the same file without the fourth
   block of [`ship-skin.md`](ship-skin.md#the-skin-files-layout).
4. Looks the team up by the header's first string (`Team_FindByName`,
   `0x08889488`). An unknown name drops the file.
5. Under that team finds the model called `Normal`, and under it compares each
   `PI_ModelSkin`'s name with the file's path. A path already there is left.
6. Otherwise makes a `0x1d0`-byte `PI_ModelSkin` node under the `Normal` model:
   `+0x98` = 1, the path at `+0x94` (copied, `0x100` bytes) and at `+0x74` (its
   own allocation), the file's `0x20`-byte header at `+0x1a0` with its spaces
   replaced by `_`, and `FUN_0893ce10(file, size)` writing 16 bytes at
   `+0x1c0`.

So the original **adds** a skin to the team's normal ship and replaces nothing.
It asks for no unlock here: no `Unlock` child is made.

`FUN_0893ce10` is not read. A 16-byte output over the whole file fits a digest
that tells two players' files apart; confidence 40, not named.

## Who calls it

`Dlc_RefreshInstalled_q` (`0x0888c408`) drops the loaded pack nodes, mounts
every `msroot:\PSP\GAME\UCES00465...` directory's `.EDAT` as a pack, and ends by
calling `Skin_AttachSavedSkins`. Named below 70 because the verb rests on that
body alone: its callers are not traced.

## Allowing or blocking another player's skin

`FriendPopUp_UpdateSkinStatus_q` (`0x088bd9dc`) draws the `FriendPopUp` screen's
`SkinInfo` line as `ONL_PI_SKINSTATUS` with `ONL_LOB_BLOCKED` or
`ONL_LOB_NOT_BLOCKED` for the selected player, and on a press toggles that
player's entry, answering with `ONL_PI_ALLOW_SKIN` or `ONL_PI_BLOCK_SKIN`. The
online game therefore **shows** other players' skins and lets one player be
blocked. How a skin travels to the others is not traced.

## The quarter atlas is linear

[`ship-skin.md`](ship-skin.md#the-fourth-slot-is-composed-not-copied-when-the-flag-is-zero)
leaves the composite's screen layout conditional on a swizzle. The disc's own
`texture4.tga` settles it for the authored data: each of its quadrants against
the team's `texture1` to `texture3` (grey, 32x32, Pearson) gives top left =
`texture3`, bottom left = `texture1`, bottom right = `texture2`, top right
matching none. Nine teams of twelve read 0.80 to 0.98, EGX and Mantis 0.37 to
0.57 with the same order; Goteki and Triakis are inconclusive. Confidence 85.

## Other titles

Not read on Pure, HD, 2048 or Omega.
