# 2048: the icon drawn while a save is written

`vita-2048-eu-v104`, `eboot.elf`. Read from the decompiler and disassembly; not run.

## Functions

| Address | Name | Args | What | Confidence |
| --- | --- | --- | --- | --- |
| `0x81223e6c` | `SaveIcon_Load` | the save manager | Loads `data/FE/NewImages/ICON_SAVE.gxt` into the manager's `+0x5c`. `Game_Main` calls it | 90 |
| `0x8122344c` | `SaveIcon_DrawWhileSaving` | the manager, a flag | With the flag set, takes the queue's lock and calls the draw only when the first queued job's type is 1. Run every frame from the present | 85 |
| `0x81223314` | `SaveIcon_Draw` | the manager | Steps the pulse and appends one textured quad | 90 |
| `0x81223d30` | `SaveManager_QueueProfileSave` | the manager, a byte | Builds a job of type 1 for `DATA.BIN` and queues it through `0x81223496` | 80 |

## What it draws

- One quad, x 800 to 864 and y 8 to 72 on the 960x544 screen: 64x64, 8 px from the top, 96 px
  from the right (the four vertex constants in `SaveIcon_Draw`). Confidence 90.
- White, with alpha `DAT_81520360` (starts at 255) moved each call by `DAT_81520364` (starts at -1)
  times 5, held within 16 to 255 and reversed at either end. One full pulse is about 96 frames.
  Confidence 90.
- At 30 frames a second that is 3.2 s. The frame rate is inferred from the loop's 1/30 step.
  Confidence 60.
- No minimum time and no words: it shows for as long as the job is queued. Confidence 80.
- A job of type 4, queued by `0x81223cbe`, draws nothing. That it is a load is read from its shape
  only, so it has no name. Confidence 60.

## Omega

Checked, differs. Omega ships `ICON_SAVE.gnf` with the same art, `Game_Main` loads it, and the same
queue exists, but `0x0171d090` locks the queue's mutex and unlocks it at once with nothing between,
where 2048 draws. No code drawing the picture was found, which is not proof that there is none.
Confidence 60.
