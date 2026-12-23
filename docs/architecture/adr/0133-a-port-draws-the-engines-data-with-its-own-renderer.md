# ADR-0133: A port draws the engine's data with its own renderer

## Status

**Proposed** (2026-12-23). If accepted it replaces steps 6 to 8 of
[ADR-0123](0123-the-engine-owns-what-is-drawn-and-wgpu-draws-it.md) and its section 5 ("No console
backend is planned"). Steps 1 to 5 stand and are done. ADR-0123's sketch of a `Backend` trait is
dropped.

## The decision on one screen

**No `Backend` trait.** The line between the engine and a renderer is data, not a set of calls. Every
platform has its own renderer crate that takes the same plain values: draws, materials,
visibility, cameras, HUD and menu lists, effect vertices, sound cues.

**The work on the engine is to get those values out of crates that link wgpu.** Most of that code
names no wgpu type today; it only lives in the wrong crate or behind the wrong feature.

| | `Backend` trait (ADR-0123, steps 6 to 8) | Data only (this ADR) |
| --- | --- | --- |
| wgpu renderer | rewritten behind the trait | stays as it is |
| Frame time on the desktop | at risk | unchanged: the same code from another crate |
| What a port gets | calls it has to imitate | values it draws its own way |
| Size | L+ and L+ (30, 25), then a backend | five S to M lanes (50), then a port |

## Context

ADR-0123 stopped before step 6 until a second backend was named. Two now exist as prototypes, each
written by hand on real hardware: the **New 3DS** (PICA200 through citro3d) and the **PSP** (the
GE). Both draw the first circuit of Pulse with its visibility sets; the 3DS runs a race of eight
with the desktop's `final_state_hash`. The **PS Vita** (GXM, programmable shaders) is checked on paper
only.

What they showed:

1. **Neither needed a call the engine would make.** Both walk a list of draws and set state where the
   material changes. On these chips there is no pipeline to prepare, so `prepare(SceneNeeds)` would be
   empty.
2. **Geometry and textures are the renderer's shape.** The PICA200 takes 16-bit indices into a block
   per draw and tiled textures; the GE takes a compact vertex and swizzled ones. The same circuit
   drew in 6.7 ms instead of 13.6 on the PSP after only its vertex and index form changed. A shared upload
   format would have fixed the slow one.
3. **The projection is the renderer's.** Depth range, screen rotation and the shift per eye differ, so
   the plan hands over the view, the lens and the eye offset. A finished clip matrix is a wgpu
   convention.
4. **What cost time was copying.** The eye law, visibility, camera path, HUD loader and text layout sit
   in crates or features that link wgpu, so the prototypes copied them, baked them ahead, or did
   without.

Point 4 is small in code: `pvs.rs` (663 lines) and `stereo.rs` (208) name no wgpu type at all, nor do
11 of the 21 files of `oag-fx`; six more name it once or twice.

## Decision

### 1. What the engine hands over

| Value | Holds | Where it is now |
| --- | --- | --- |
| Draw | an identity, material, texture, bounds, section mask, list, cull, depth write; **not** a range into a shared buffer | `oag-mesh`, without the identity |
| Material | ADR-0123's `Material` and `Blend` | `oag-mesh`, done |
| Visibility | sets, sections, the view test | `oag-render`, moves beside `oag-mesh` |
| View | view matrix, field of view, near, far, target, reads and writes | `oag-raceplay`, behind `view` |
| Eyes | the offset and shift for each eye from the game camera; one list of draws for both | `oag-raceplay`, behind `view` |
| HUD and menus | `Draw` lists, and their vertices with text laid out | `oag-ui`; the vertices in `oag-game` |
| Effects | vertices, texture, blend, life over time | `oag-fx`, which links wgpu |
| Sound | cues per tick, mixed samples | `oag-audio`, which links a device |

A renderer may do anything with them: several passes for one material, both eyes from one recording,
a frame recorded while the one before is drawn. The engine does not assume that a frame has finished
when the next begins.

### 2. What stays with each renderer

Vertex and texture formats, memory placement, passes, the projection matrix, post effects, how many
buffers. A platform's way to approximate a material (ADR-0123, section 3) is its own code too, with the
gap written down. `oag-post` is not moved.

### 3. Leaving something out

A port may leave out whole blocks: split screen, 3D, network play, mods, the post chain. The cut runs
at a crate or a Cargo feature, never through a shared function. **A menu hides what the build lacks**;
the list of what a build has is one value the menus read. Network play stays possible: the prototypes
compute the desktop's race bit for bit, and nothing here may break that.

### 4. Game data on a port

- The player's own disc is the only source. **No download holds game data.**
- **A pack is optional and belongs to the renderer.** Where a chip can read what the disc holds, the
  port reads the disc image. The PSP may be such a case: a census says that its GE takes the disc's
  own vertices and palette textures, but nothing has been drawn that way yet. Where it cannot, as on the
  3DS, a converter writes a pack ahead of time.
- The converter is a library without window or file dialog, so that the desktop game, a command line
  and a web page can each run it.
- A pack names the format it was written in. **Another version is refused with a message, never
  misread.**
- Music and effects are converted into the platform's own sample format; `libavcodec` does not run on
  a console. The converter reports what lost quality.

### 5. Rules for a port on a console

A port reads and writes only its own folder on the card, and the player's disc image where it reads
one. It touches no system memory and no system setting.

### 6. Where the code lives

One repository: `ports/<platform>/` with its own Cargo workspace on the engine's crates by path. The
main workspace never builds it, and no engine crate depends on it. What a port needs changed in the
engine lands on `main` as its own commit, with the desktop's proof.

## The order, and what proves each step

Every step moves code and changes no behaviour. **Proof for each:** stills at AE 0, equal
`final_state_hash`, `check-wgpu-reach` only falls, and one more crate or feature in `just
check-consoles`, so that it stays free of wgpu.

| Step | What | Size |
| --- | --- | --- |
| A | Visibility and the eye law beside `oag-mesh`; the plan's views with lens and draws, without `view` | M (55) |
| B | `Draw` lists to vertices in `oag-ui`; `readout` and the HUD loader without `view` | S (65) |
| C | `oag-fx` in a data half and a GPU half, as `oag-mesh` and `oag-mesh-render` | M (50) |
| D | `oag-audio`'s mixer without a device and without 64-bit atomics | S (60) |
| E | The converter as a library, with the format check | M (40) |

(Sizes are the handover scale: S, M half a day, L a day. Numbers in brackets are confidence, 0 to 100.)

B comes first, because both prototypes wait for a HUD. Then A, C, D, E. The ports themselves come to
`main` after A to C, cleaned up; until then they stay on their branches.

## Checked on paper: the PS Vita

GXM has programmable shaders, so it belongs to ADR-0123's programmable tier. (From general knowledge,
not measured by this project, so no score.) It would take the same values as the other two. The
extra work is one shader for each material family, written for that chip, because WESL does not reach it.
Nothing in the table of section 1 changes, which is what this check was for.

## Alternatives considered

- **The `Backend` trait of ADR-0123.** One interface to implement looks tidier. Its `upload` and
  `prepare` would have two users that want nothing they offer, and the wgpu side would be rewritten to
  fit it.
- **wgpu on the consoles.** wgpu has no backend for these chips; writing one is larger than a renderer
  for this game.
- **A repository per port.** An engine change then breaks a port unseen. Worth another look when a port
  has releases of its own.
- **One pack format for all consoles.** The parts both share are small (materials, draws, paths); the
  large parts, vertices and textures, are the ones that differ.

## Consequences

- **More than one renderer to keep.** A new material or effect has to be drawn once for each platform, or
  its absence written down. No compiler points out what a port forgot; a trait would have, for the
  calls it names. A table per port lists what it draws.
- Pictures are compared by eye and by region against the desktop, never to AE 0.
- Crates move, so open branches meet conflicts in `oag-fx` and `oag-raceplay`.
- The desktop gains nothing a player sees from A to E.

## Open

- Whether the PSP needs a pack: decided when one circuit is drawn straight from the disc's data.
- How the converted data reaches a 3DS: over the local network from a page the console serves, or by
  card. Neither is tried.
- Weapons, effects and sound are not measured on either console, so whether they fit the frame is
  unknown.
