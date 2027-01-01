# The console converter in a browser

A player opens one page, picks their own Pulse or Pure PSP disc image, and gets the data
folder the 3DS program reads. Nothing is uploaded: the disc is read from the picked file
with `FileReaderSync` in a Web Worker, and the files go to a folder the player picks or
into a ZIP the page builds.

The page itself is in the website's repository (`/convert/3ds/`). This repository builds what
it loads: `ports/n3ds/web` (the converter library compiled to WebAssembly, `site/worker.js`)
and FFmpeg's module. The page converts nothing: the library is the one the `convert` command
line runs (`ports/n3ds/packer`), so the two write the same files.

## Building

```sh
scripts/build-web-converter.sh release target/convert-3ds
scripts/build-web-converter.sh nightly target/convert-3ds
```

Each channel is a folder: `info.json` and a folder named after its content holding
`worker.js`, `avcodec.js`, the module and `oag_av.wasm`. The website serves them as
`/convert-3ds/<channel>/`, from the asset bucket through its middleware, so that they come
from the page's own origin (a browser starts no worker from another one). `info.json` is
`{protocol, channel, build, dataVersion, program, worker}`; `program` is where the matching
3DS program is offered and may be empty; the page shows no link to it, since the website's Get
Started page has the download. It needs what `scripts/build-web.sh` needs, and the
`assets/mods/official` submodule (the converter applies the official mods' weapon numbers,
built into the module).

`ports/n3ds/web/site/index.html` is a bare page for trying the worker by hand.

## Publishing

The `converter` job of `.github/workflows/pages.yml` builds a channel and uploads it
(`scripts/upload-web-converter.sh`): a tag's run as `release`, any other as `nightly`,
`info.json` last. The job runs while the repository variable `CONVERT_3DS` is `true` (since
2027-01-01); `CONVERT_3DS_PROGRAM_URL` fills `program`. While only one channel is published the
page uses it and hides its Nightly build switch. The website needs its page and middleware
deployed as well.

## The page and the worker

Protocol 1. A page and a converter built at different times meet here, so a change that
breaks either side takes the next number, and the page refuses a number it does not know.
The page starts `worker.js` as a module worker, sends one message and ends the worker when it
is answered.

| Page sends | Worker answers |
| --- | --- |
| `{type: "probe", disc: File}` | `{type: "disc", game, folder, bytes, steps: [{id, label}]}` or `failed` |
| `{type: "convert", disc: File}` | `progress`, `folder`, `write`, `remove`, `line`, then `done` or `failed` |

- `disc`: `folder` is `pulse` or `pure` (the files go to `oag-n3ds/<folder>/`), `bytes` what
  the whole game takes there, `steps` the run's steps in order.
- `progress`: `{step, fraction, text}`; `fraction` is of the whole run and only rises.
- `folder {path}`, `write {path, bytes}`, `remove {path}`: files relative to the game's
  folder, to be done in the order sent.
- `failed`: `{message}`, a sentence the player can read.
- `convert` takes an optional `only: {circuits, teams, classes}`, comma-separated ids as the
  command line takes them, for the test. Without it everything on the disc is converted.

## What matches the command line

The same choice on the same disc gives the same files by name, and the same bytes for
everything but the converted sound (`music/*.adp`, `voice/*.adp`). The browser decodes with
FFmpeg's C paths compiled to WebAssembly and the command line with the machine's assembly,
so a few decoded samples differ. A command line forced onto the C paths matches the browser
in 37 of 49 Pulse files; what differs in the other 12 is not established. On a Pulse selection all 49 sound
files differ: 630,629 of 235,468,016 decoded samples (0.27 %), the largest by 4,187 of
32,768, the mean over all samples of those files 0.13.

The converter removes `version` before it writes anything and writes it last, so a folder
that was cancelled, or filled the card, is refused by the 3DS program.

## The races it loads

The converter learns which parts of the disc a race reads by loading races and recording the
reads (`oag_assets::record`); the recording becomes the folder's `disc/`. A load's reads follow
its choice along these axes, and no other pair of them (`race_plan`, `ports/n3ds/packer`):

- the circuit and mode: the track, its files and the mode's tables;
- the class: the handling and speed tables, the same for every circuit and team;
- the team: its handling, textures and sounds;
- the team with the hull it flies: the mode's own craft (Zone, Detonator), or the hull the
  circuit's kind gives every craft (`oag_raceplay`'s `load::looks::entry`). On Pure the
  Classic league gives every craft a VR hull, so a team that no grid flies there is read only
  by its own load.

So it loads every mode and circuit once, every class on the first, and every team on the first
circuit of each kind of hull. A rule of "every team on one circuit" was not enough: a Pure
run stopped on the Zone and Medievil hulls of a Classic circuit.

Loading every mode by circuit by team by class was 4,352 loads on a Pulse disc, of which 45
read anything no earlier load had (22 of 3,200 on Pure). The rule takes 195 loads on Pulse and
147 on Pure, and gives the same files, byte for byte, as the full product did on Pulse EU and
USA, both Pure pressings and Pure USA 1.04 (command line, 2026-12-30).

## Time and memory

Measured on the workstation, headless Chromium, one circuit, one team and one class of Pulse
(206 MB of files):

| | time | peak memory |
| --- | --- | --- |
| Command line | 68 s | 196 MB |
| Browser, idle machine, folder or ZIP | 61 s | 852 MiB folder, 1,032 MiB ZIP |

A whole Pulse disc is 575 MB in 1,075 files. The command line takes 3 min 32 s (43 min 34 s
with the full product of loads, on a busier machine) with a 268 MB peak; a whole Pure disc,
329 MB, 1 min 57 s (10 min 50 s). Neither has been run in a browser.

The worker never returns to the browser while it converts, so file slices are not released
until it ends. It reads the disc in 1 MiB pieces and keeps the last 192 of them; without
that a whole-disc run passed 11 GiB in 20 minutes.

The progress bar weighs each stage's units by what one took when measured
(`ports/n3ds/packer/src/progress.rs`). One song is the longest step with nothing but the
clock and the bar's stripes moving: 2.5 s on an idle machine, 18 s on a loaded one.

## Test

```sh
# in the website checkout: npm ci && npm run build
node scripts/test-web-converter.mjs --website ../website --payload target/convert-3ds \
  --image data/images/pulse-psp-eu.chd --work target/web-converter-test --expect CLI_OUTDIR \
  --circuits 16_Track --teams Assegai --classes VENOM
```

It serves the built website with `wrangler pages dev`, whose middleware fetches the converter
from a second local port, and drives headless Chromium: converts to a folder (the browser's
own file system stands in for the card) and to a ZIP, compares both with the command line's
folder, cancels a run, tries to leave mid run, fills the card, feeds it a file that is no
disc, takes the converter away or changes its protocol number, and checks that the bar only
rises and reaches 100 % with the result. `--shots DIR` writes screenshots at desktop and
phone width.
It needs a disc image and is not part of `just`.
