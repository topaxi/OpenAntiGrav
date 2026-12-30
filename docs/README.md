# OpenAntiGrav documentation

Documentation is a first-class deliverable. The aim is that a contributor
arriving in two years can understand the engine, and the original game, without
reopening Ghidra.

Two rules hold everywhere in this tree:

1. **Record the evidence, not just the conclusion.** A claim without evidence is
   a guess, and guesses that look like facts are worse than open questions.
2. **State the confidence.** Every reverse-engineering claim carries a score
   from the [confidence rubric](reverse-engineering/confidence-rubric.md).

## Three kinds of pages

- **Specs** ([`specs/`](specs/README.md)): short, standalone descriptions of the
  file formats and the game's behaviour. Start here to learn how the engine
  works.
- **Evidence** (most of [`formats/`](formats/README.md), [`ghidra/`](ghidra/),
  [`physics/`](physics/), [`rendering/`](rendering/), [`gameplay/`](gameplay/)):
  the long record behind each claim, with addresses, captures, test corpora and
  superseded readings. Read it to check a claim or to continue the
  reverse-engineering, not to learn the engine. `ghidra/` alone is about half
  of this tree.
- **Working notes** (`HANDOVER.md` at the repository root and the thread
  directory beside it): open work in flight, one file per thread, deleted when
  the work lands. They are not documentation, and nothing here links into them.

## Reading order

New to the project? Read these in order:

1. [Project goals](overview/goals.md) - what this is and is not
2. [Roadmap](overview/roadmap.md) - milestones and their exit criteria
3. [Status map](overview/status.md) - the cross-title matrix: what is built, read, or verified, per weapon/mode/subsystem/title
4. [Glossary](overview/glossary.md) - terminology, including Wipeout-specific terms
5. [Legal](overview/legal.md) - the no-copyrighted-content policy
6. [Installing and running](overview/installing.md) - for a player: download, where the game files go on each OS, what the file names can be, what goes wrong. [Get a working image from your own copy](tools/your-own-images.md) says which file each title needs
7. [Developing](overview/developing.md) - for a contributor: tools, a first session, the gate, where things live
8. [Workspace layout](architecture/workspace-layout.md) - the crates and their boundaries
9. [Determinism](architecture/determinism.md) - the rule the whole engine is built around

Then, depending on what you are here to do:

| I want to... | Start at |
| --- | --- |
| Start contributing: tools, gate, first session | [Developing](overview/developing.md) |
| Understand a design decision | [ADR index](architecture/adr/README.md) |
| Reverse engineer something | [Methodology](reverse-engineering/methodology.md) |
| Set up Ghidra and the emulators | [Toolchain](reverse-engineering/toolchain.md) |
| Decode an asset format | [Format index](formats/README.md) |
| Read a short standalone spec, without the evidence trail | [Specs](specs/README.md) |
| Know what is on the discs | [PSP](psp/pulse-disc-layout.md) / [PS2](ps2/pulse-disc-layout.md) |
| Use the tools | [Tool docs](tools/README.md) |
| Make a working image from a game you own | [Your own images](tools/your-own-images.md) |
| Mod the game: tracks, AI pilots, menu rows | [Modding guide](tools/modding.md) |
| Package it for a Steam Deck | [Packaging](tools/packaging.md) |
| Add a title to your Steam library | [Steam](tools/steam.md) |
| Update the licence list the game shows | [Licences](tools/licences.md) |
| Build or sideload the Android APK | [Android](tools/android.md) |
| Build the macOS app | [macOS](tools/macos.md) |
| Build the browser version, or deploy it to Cloudflare Pages | [Web build](tools/web.md) |
| Convert a disc for the 3DS in a browser | [Web converter](tools/web-converter.md) |
| Run the game | [Front-end boot](architecture/frontend-boot.md) |
| Keep the loading screen from freezing | [Load-to-race transition](architecture/race-load-transition.md) |
| Know where a load spends its time | [Load time](architecture/load-time.md) |
| Know why resident memory grows across races | [Memory](architecture/memory.md) |
| See what each dependency upgrade changed, and what is held back and why | [Dependency upgrades](architecture/dependency-upgrades.md) |
| Know which thread reads and decodes music | [Music threads](architecture/music-threads.md) |
| Know how the program itself is kept from being read off the drive in a race | [Program pages](architecture/program-pages.md) |
| Keep disc and file reads off the frame thread | [Frame-thread reads](architecture/frame-thread-reads.md) |
| Know what compiles for a console target | [Console targets](architecture/console-targets.md) |
| Know what drawing code may decide | [The renderer decides nothing](architecture/renderer-decides-nothing.md) |
| Add or change a menu | [Menus](architecture/menus.md) |
| Know what survives a switch between menus, races and replays | [Navigation map](architecture/navigation-map.md) |
| Persist something to a player's own machine | [Persistence](architecture/persistence.md) |
| What happens when the GPU device is lost | [Device loss](architecture/device-loss.md) |
| Let a mod carry behaviour (a craft specialty, a track trigger, a HUD widget) | [WebAssembly extensions](architecture/wasm-extensions/README.md) (design, ADR-0079 Proposed) |
| Let a custom campaign change the craft and the pickups from race to race | [Campaign progression for mods](architecture/wasm-extensions/progression.md) (draft, ADR-0093 Proposed) |
| Choose a log level, or see more of what a launch did | [Logging](architecture/logging.md) |
| Verify against the original | [Verification protocol](reverse-engineering/verification-protocol.md) |

## Tree

```
overview/               goals, roadmap, glossary, legal, installing (player setup), developing (contributor setup)
architecture/           how the engine is put together
  adr/                  architecture decision records
reverse-engineering/    methodology, verification, confidence, source images
ghidra/                 conventions and per-function documentation
  functions/            one page per analysed function, per binary
  memory-maps/          address space layouts
formats/                one page per asset format, plus a status index
specs/                  concise standalone specifications distilled from formats/ and the behaviour pages
psp/  ps2/              platform-specific findings
comparisons/            PSP vs PS2, and cross-title comparisons
gameplay/ physics/ rendering/ ui/ networking/
                        subsystem documentation, filled in as each is built
future-2048/            what carries forward to later titles
reviews/                dated whole-workspace code reviews, findings graded
tools/                  command line tool reference, and packaging
```

## Status

**[`overview/roadmap.md`](overview/roadmap.md) is the authority**; this page
carries a one-paragraph summary and nothing per item, so the two cannot drift.

Where it actually stands: **M0-M4 (foundation, asset archaeology, binary
understanding, the verification harness, playable core) are complete**. **M5
(full race), M6 (rendering fidelity), M7 (shell and polish) and M8 (beyond
Pulse) are in progress.** Pulse is the reference. Pure, HD/Fury, 2048 and Omega
run on the same engine at different depths. For what each title does and does
not do yet, see [`overview/status.md`](overview/status.md), the cross-title
matrix; for the milestones and their exit criteria, see
[`overview/roadmap.md`](overview/roadmap.md). Directories for subsystems that do
not exist yet contain a scope statement rather than speculation.
