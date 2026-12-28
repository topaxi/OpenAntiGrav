---
status: blocked-hardware
titles: [all]
updated: 2026-12-27
summary: "On a Mali-G78 a split screen at MSAA 4x is a black scene; single view is fixed"
size: M (35)
difficulty: medium (30)
---

# MSAA 4x split screen is black on a Mali-G78

[`msaa-store.md`](../../docs/rendering/msaa-store.md) has the table: storing the
4x colour samples draws black on a Galaxy S21, and a split screen must store them
because its later views load them. 2x and off are correct.

## Open

- A split at 4x on that device draws HUD only.
- Why the driver does it is unknown. No validation error is logged.
- One Mali device was measured.
- Frame time and memory of the discard were not measured to a conclusion: S21
  timing was thermally throttled, `dumpsys meminfo` does not count the image,
  and the S24, the integrated GPUs and Nobby's GPUs have no before/after.

## Next Steps

- Either draw each view of a split into a target of its own, or offer at most 2x
  for a split on this GPU. Neither was tried.
- Check with a `OAG_APK_PACKAGE` build and `--players 4 --msaa 4x --screenshot`
  in the launch file (`docs/tools/android.md`).
