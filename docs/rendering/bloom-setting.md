# The BLOOM setting

GRAPHICS > ADVANCED > BLOOM (`graphics.bloom`, per title, `--bloom` on the command line) is
`original` (the default on every device), `reduced` or `off`. It is ours: no original offers a
bloom option, so `original` is the only faithful value, and the others are a player's choice
about their hardware. It is read live: the race on screen draws the new value from its next
frame. A saved value with no form on a title draws the original's and says so in the load
report. A photo draws the original's whatever the row says. Front-end screens (HD's Fury backdrop) always draw the original's.

**No value touches an exposure.** A chain that also meters the scene does so in all three; only
the passes that make the glow change (`oag_post::Glow`).

## Which titles have a reduced form

| Title | Chain | `reduced` | `off` |
| --- | --- | --- | --- |
| Wipeout HD / Fury | `post::hd_bloom` | gate and blurs at an eighth of the frame, straight from the scene | no copies, gate or blurs |
| Omega Collection | `post::omega_tonemap::bloom` | not offered | no bright pass or levels; the composite reads zero |
| Wipeout 2048 | `post::wo_composite` | not offered | no blurs; the gate still runs, the exposure reads it |
| Pulse PSP, Pure | `post::bloom` | not offered | nothing prepared, composited or stamped (the HUD's boost glow too) |
| Pulse PS2 | `post::ps2_bloom` | not offered | nothing prepared or composited |

Why not on the others. Pulse, Pure and the PS2 run **fixed** buffers (240x136 and 320x224)
whose taps are literal texels of that size, already small; halving them changes what the blur
is, and what is left to pay is the composite at full size. 2048's gate is also what the exposure
reads, so only its two blurs could shrink, which saves pixels and no pass.

Omega: a form was built and dropped. All four levels at half size, with the taps half a texel
apart so the blur reaches as far, drew a stronger spill near a hard edge (red 139 against 98 ten
pixels past a white half of a 640x360 frame, both reaching zero by the thirtieth), removed no
pass, and had no cost figure. The cause of the excess was not established.

`reduced` and the `off`-only choices are **chosen, not measured**: the originals have one size.

## HD: what each value runs

The chain is two jobs in one: metering (the luminance ladder, the adaptation, the resolve) and
glow (half copy, quarter copy, gate, two blurs).

- `original`: all of it, as before. A frame is byte-identical to the one before the row existed.
- `reduced`: `fs_gate_reduced` draws an eighth-size buffer from the scene itself. Each texel
  takes sixteen bilinear taps, four to a quarter-size texel, gates each of the four quarter
  values as `fs_gate` does and averages them, so the result is the original's gate boxed down.
  The blurs run at that size with the original's tap spacing on screen. Three passes
  (the two copies and the zoom history) are not encoded.
- `off`: the same three passes are skipped, with the gate and both blurs. The resolve reads a
  buffer nothing has written, which is zero.

Outside `original` the two copies and the zoom-streak ring's history still run on a Zone race
(the resolve's feedback term reads the quarter-size scene) and while a boost or damage pulse is
on (the ring samples it). The ring's history then starts at the pulse's first frame instead of
carrying the frames before it, so its first frame differs slightly from `original`'s.

## Cost on the Galaxy S21

Measured 2026-12-04 on the Galaxy S21 (SM-G991B, Mali-G78), a `dist` APK with `dev-cli`
(commit `324747c`), HD/Fury Vineta K forward, Single Race, `--seed 1`, the autopilot in the
player's seat, `--render-scale 25` (476x270, pinned: the profile's dynamic-resolution floor is
25), REFLECTION RESOLUTION `quarter`, `--no-audio`. Each run started at a battery temperature
of 29.2 C or less (the first at 26.3 C), in the order original, reduced, off, off, reduced,
original. Figures are medians of the per-second `--frame-log` lines over racing seconds 20 to
80, then the mean of the two runs of each value.

| BLOOM | Post chain, `post_chain_ms` (the two runs) | Frame, `frame_ms` (the two runs) | Mean frame ms | `present_ms` | scene `gpu_ms` |
| --- | ---: | ---: | ---: | ---: | ---: |
| `original` | **3.15** (3.21, 3.08) | **19.9** (20.74, 19.07) | 21.4 | 7.0 | 5.7 |
| `reduced` | **2.58** (2.59, 2.57) | **17.8** (17.84, 17.83) | 18.6 | 6.5 | 5.2 |
| `off` | **1.90** (1.92, 1.89) | **16.65** (16.63, 16.67) | 17.3 | 5.9 | 5.2 |

Over racing seconds 20 to 110 the frame reads 22.2 / 17.8 / 16.65 ms and the chain 3.26 / 2.60 /
1.95 ms.

How to read it:

- `post_chain_ms` is one timestamp pair around the whole chain, so what is left under `off` is the
  metering and the resolve: the luminance ladder, the adaptation and the encode, which every
  value runs.
- The frame falls by more than the chain's own figure does (3.3 ms against 1.25 ms for `off`).
  One of the passes `reduced` and `off` leave out is the zoom ring's history, whose own timestamp
  (`pass_ms=hd_zoom`) reads 2.0 to 2.2 ms under `original` and is absent under the other two. It
  runs inside the chain's timestamp pair, so it **cannot be added to** `post_chain_ms`, and
  `docs/tools/android.md` ("Performance on the Galaxy S21") already records that figure as
  reading wrong on this driver. A pass's pair also reads under what leaving the pass out costs
  here (same page, "What a render pass costs"). Which pass accounts for how much of the 3.3 ms was
  not measured.
- An earlier run on the build before the row (`ffd061e`), leaving the **whole** chain out every
  other 10 s (`OAG_SKIP_PASSES=bloom`, a wrong picture), read 20.8 ms drawn against 16.7 ms
  left out. That is the ceiling for any bloom setting here.
- The `original` runs differ by 1.7 ms between themselves at the same settings. `reduced` and
  `off` repeat within 0.04 ms, and both are below the lower `original` run.

### With dynamic resolution running

One run of each value at `--render-scale 50` on the same build, which does **not** pin the
picture: the phone's profile targets 60 fps with a floor of 25, so the render size moved from
477x270 up to 810x459 within each run, and the frame time stayed at the target's level (20.2,
20.6 and 20.3 ms median for `original`, `reduced`, `off`). The chain read 3.29, 2.88 and
2.17 ms, and the median render size was 619x351, 619x351 and 667x378. So with dynamic
resolution on, what `off` saves comes back as pixels rather than frame time; one run each is
not enough to size that.

## Reproducing

An APK built with `OAG_APK_DEV_CLI=1 just deploy android` (`--seed` needs it), then one race per
value through the launch file (`docs/tools/android.md`, "A run without touch"), cooling between
runs:

```sh
F=/sdcard/Android/data/org.openantigrav.game.dev/files
printf '%s\n' $F/data/oag/images/hdfury-ps3-eu-dec.iso --race --autopilot --frame-log --seed 1 \
    --track 'Data\Environments\01_Vineta_K\track.vex' --mode single_race --script 120:quit \
    --no-audio --no-intro --render-scale 25 --reflection-resolution quarter --bloom off > args
adb push args $F/oag-args.txt && adb logcat -c
adb shell am start -n org.openantigrav.game/android.app.NativeActivity
sleep 150; adb logcat -d -v threadtime -s oag > off.log
```

## Pulse PS2's glow offset is a row of its own

`graphics.glow_offset` (`original` or `centred`), offered on Pulse PS2 alone, moves
the PS2 composite and nothing else: [ps2-bloom.md](ps2-bloom.md), "The offset".
