# `track_col.col`: Wipeout 2048's collision

Every title before this one keeps its collision geometry inside the track's
[`.vex`](vex.md) file, as nodes of five named classes -
[collision.md](collision.md) is that format. **Wipeout 2048 authors no collision
node instances** on its own circuits but one (`sol` authors a lone `Reset`
node, see [below](#which-circuits-read-the-container-2026-11-03)) and ships a
separate `track_col.col` beside each `track.vex`: a k-d tree over one triangle
soup, with a surface byte per triangle.

Read by `oag_vex::kdcol`, validated by
`crates/vex/tests/kdcol_ground_truth.rs` over **all 38 files** the three EU
packages ship (26 `track_col.col` and 12 `track_col_reversed.col`; the counts
below this line are of the 26). Three scratch probes reproduce the measurements below:
`crates/game/examples/vita_surface.rs` (the Wipeout HD pairing and the winding
check), `vita_colcorpus.rs` (the surface-byte census and the facing statistic)
and `vita_colspline.rs` (the racing-line tests) (14 in the base package, 4 in `dlc1`, 8 in `dlc2`) - 363,646
triangles. The two loaders it is read from are `KdTree_Load` (`0x8118d134`) and
`SimpleMesh_Load` (`0x8118fac8`); see
[track-and-collision-loaders.md](../ghidra/functions/vita-2048-eu-v104/track-and-collision-loaders.md).

## The layout

```c
struct KdTreeCollision {
    char  magic[4];        // "kdtr"
    char  version[4];      // four ASCII hex digits, sscanf-ed and required to be 1
    char  tag[4];          // "----", and again before every section below
    u32   node_stride;     // 24, and the loader cannot handle another value
    u32   node_count;      // N
    KdNode nodes[N];
    char  tag[4];
    u32   leaf_count;      // M
    u16   leaves[M];       // triangle indices; a leaf names a run of these
    char  tag[4];
    f32   tree_bounds[6];  // centre, then half-extent
    char  tag[4];
    SimpleMesh mesh;
    char  tag[4];          // and the file ends, to the byte
};

struct KdNode {            // 24 bytes
    i32   low;             // child index, -1 on a leaf
    i32   high;            // child index, -1 on a leaf
    u32   axis;            // 0/1/2, all-ones on a leaf
    f32   split;           // where on that axis; 0 on a leaf
    u16   triangle_count;  // leaf only, 0 on an internal node
    u16   unknown;         // one value per file, the same on all its nodes: 0x000b on altima
    u32   first_leaf;      // where this leaf's run starts in `leaves`
};

struct SimpleMesh {
    u16   vertex_count;    // V
    f32   positions[3*V];  // world space
    u32   triangle_stride; // 6, and the loader cannot handle another value
    u16   triangle_count;  // T
    u16   indices[3*T];
    u16   surface_count;   // T on every file
    u8    surfaces[T];     // one per triangle - see below
    f32   bounds[6];       // centre, then half-extent
};
```

**Confidence 94** for the layout. Three arithmetic closures carry it, and each
one is a test:

- **The file accounts for every byte.** The reader refuses trailing bytes, and
  all 38 files end exactly on their final `"----"`. A wrong length anywhere
  fails on the first file.
- **The leaf runs tile the leaf index array**, no gap and no overlap, on all 26
  - which is what says a node's `+0x10` low half is a triangle count and its
  `+0x14` is where that run starts, rather than two unrelated words. On
  `altima` the last leaf reads `first = 93,272`, `count = 7`, and the array is
  93,279 long.
- **The stated bounds reproduce the geometry's own** under `centre ± extent`.

## The bounds are a centre and a half-extent

Worth its own heading because the other reading is plausible, and was in this
project's notes for a day. On `altima` the soup states `(-113.495, 333.607,
350.514)` and `(1007.426, 383.553, 1246.650)`; its own vertices span
`(-1120.921, -49.946, -896.136)` to `(893.931, 717.160, 1597.165)`. That is
`centre ± extent` **exactly, on all six numbers**, and nothing like the stated
pair read as a min and a max - the "max" corner would sit inside the geometry
on every axis. The ground-truth test asserts both halves: that centre-plus-
extent reproduces the span, *and* that min-plus-max does not.

## The surface byte

**Six of the nine values are read straight out of the executable.**
`TrackCollision_MeshFromNode` (`0x8126f800`) builds a collision mesh from a
`.vex` collision node and picks one byte from that node's class ID:

| `.vex` class | ID | byte | triangles |
| --- | --- | ---: | ---: |
| `Floor Collision` | `0x3b9` | 2 | 154,045 |
| `Mag Floor Collision` | `0x3e6` | 3 | 6,132 |
| `Wall Collision` | `0x3ba` | 4 | 84,711 |
| `Force Field Collision` | `0x3f2` | 5 | 29,441 |
| `Track Wall Collision` | `0x3ed` | 6 | 55,215 |
| `Reset Collision` | `0x3cd` | 7 | 17,049 |
| *(the default arm)* | | 15 | none shipped |

`Cage Collision` (`0x3e7`) is branched past before a byte is chosen, which
reproduces the behaviour [collision.md](collision.md) already records from
Pulse's loader. `Force Field Collision` is a class only 2048 declares - 2048's
own class-name table pairs `0x3f2` with that string, and the binary holds
exactly seven `"… Collision"` names, one per row above plus the cage.

### The same six fall out of an independent measurement

2048's DLC re-ships twelve Wipeout HD circuits, and HD keeps its collision in
`.vex` nodes whose classes are named. Matching the two titles' collision
triangles by centroid, within one unit, gives **170,744 pairs**:

| byte | HD class it matched | pairs | disagreements |
| ---: | --- | ---: | ---: |
| 2 | `Floor Collision` | 87,115 | 0 |
| 3 | `Mag Floor Collision` | 648 | 0 |
| 4 | `Wall Collision` | 34,731 | 0 |
| 4 | `collision_trackwall` | 7,666 | - |
| 6 | `collision_trackwall` | 35,963 | 0 |
| 7 | `Reset Collision` | 4,621 | 0 |

The one impure row is not an ambiguity: **all 7,666 of it are on `Sebenco_Climb`
and `modesto_heights`**, the two ported circuits that carry no byte 6 at all, so
2048 re-tagged their barrier as an ordinary wall. Both drive `Surface::Wall`
either way, so nothing downstream can tell.

**Winding is HD's**, checked on the same pairs: the signed face normals agree on
**170,572 of 170,744**, and all 172 exceptions are on `modesto_heights`, whose
pairing is the noisiest of the twelve (15,714 triangles against HD's 16,211).
That check exists because a flipped winding is the failure that looks like a
fully-populated collision world a craft still falls through.

## Three bytes no `.vex` class produces

`10`, `11` and `12` appear only on circuits 2048 authored itself, never on a
ported one, and `TrackCollision_MeshFromNode` cannot emit them - so they come
from the offline exporter rather than from a collision node. They are placed as
**drivable floor**, and the evidence is three measurements rather than one:

| | horizontal | under the racing line | triangles |
| --- | ---: | ---: | ---: |
| byte 2, the confirmed floor | 87.6 % | 59.1 % | 154,045 |
| byte 10 | 99.4 % | 91.1 % | 3,089 |
| byte 11 | 99.9 % | 74.8 % | 13,862 |
| byte 12 | 100 % | 47.1 % | 102 |
| byte 4, a confirmed wall | 14.2 % | 5.0 % | 84,711 |

"Under the racing line" is measured against the spline's own authored
half-width, and within two units of the surface the spline was authored on -
which is where a drivable floor is, because
[the spline sits on the track surface](track.md).

**The check that settles it** is what happens to the racing line's ground
coverage. Counting only byte 2, then counting bytes 10, 11 and 12 as well:

| circuit | byte 2 alone | with 10, 11, 12 |
| --- | ---: | ---: |
| `cathedral` | 1.1 % | 47.7 % |
| `park` | 10.5 % | 32.7 % |
| `bridge` | 12.7 % | 27.7 % |
| `tower` | 9.6 % | 27.5 % |
| `square` | 19.0 % | 32.4 % |
| `mall` | 5.4 % | 19.6 % |
| every circuit that uses none of them | unchanged | unchanged |

That last row is the control, and it is what makes this a measurement rather
than a correlation: adding three values to the floor set changes nothing at all
on the twenty circuits that do not carry them. **Confidence 85** for `10` and
`11`.

**What the three are: the ground a craft raises a trail from** (read 2026-12-25). The original's
`Ship_UpdateSurfaceTrails` (`0x812ca96e`) tows `WO_DUST_TRAIL` over 10, `WO_DUST_TRAIL_TARMAC` over
11 and `WO_WATER_TAIL` over 12
([surface-trails.md](../ghidra/functions/vita-2048-eu-v104/surface-trails.md)). So 10 is loose
ground, 11 tarmac and 12 water. **Confidence 92.**

**`12` is floor too.** 102 triangles on `altima` alone, in two level patches where its road runs
through the lake; the racing-line test could not separate them from flat scenery. Omega's code for
the ground a craft's shadow falls on takes bytes 2, 3, 10, 11 and 12 and no other (mask `0x703` over
`byte - 2`, `0x017b41a1`), and a craft at a ford hovers on them. **Confidence 90.**

## What is read for the record and not used

The **k-d tree itself**. This engine casts rays against an
`oag_physics::TriangleSoup` of its own and has no use for the original's
acceleration structure, so `oag_vex::kdcol` parses the node array, checks
it, and hands the caller the soup. It is read anyway because a format page that
cannot be checked against the file is a format page that rots - the leaf-tiling
invariant above is what that buys.

The **`unknown` half-word** at each node's `+0x12` is **one value per file**,
the same on every node of it, internal and leaf alike, so nothing here
distinguishes a field from a constant and it is carried rather than named. An
earlier revision of this page said `0x000b` on every node of every file; that
is altima's value and only altima's. Across the ten base-package circuits it is
`0x000b` (altima), `0x0033` (arena, park, square), `0x0045` (bridge), `0x006c`
(cathedral), `0x0084` (mall), `0x005f` (sol), `0x001c` (subway) and `0x003b`
(tower), measured 2026-09-29 - a per-file quantity, plausibly a property of the
tree the exporter built.

## Omega Collection: a 19-byte node, and nothing else moved

The PS4 Omega Collection's 38 `track_col.col` files (its 22 circuits and the
ten `environments2048` ones, forwards and reversed) state a node stride of
**19**, and in every one the next `"----"` sits at exactly `0x14 + 19 * N`.
Everything after the node array is this container unchanged: on
`environments2048\altima` it is **byte-identical** to 2048's own Vita file
(415,286 bytes: leaf indices, bounds, triangle soup, final tag) and the file is
smaller by exactly `5 * 27,199`. The nine other shared circuits were
re-exported (different node counts, or the same count with a different soup),
so they are not comparable byte for byte. **Confidence 85** for the layout:

```c
struct KdNodePacked {      // 19 bytes, no alignment
    i32   low;             // child index, -1 on a leaf
    i32   high;
    u8    axis;            // 0/1/2, 0xff on a leaf
    u16   triangle_count;
    f32   split;
    u32   first_leaf;
};                         // the `unknown` half-word is not stored
```

against 2048's nodes on altima the children, axis, triangle count and leaf
start agree on all 27,199 nodes, and the split on 22,582 exactly and on the
other 4,617 to one ulp (the tree was rebuilt); every one of the 38 files' leaf
runs tiles its leaf array exactly. `oag_vex::kdcol` reads both as
`NodeLayout::Wide` and `NodeLayout::Packed`.
Reproducers: `crates/raceplay/tests/omega_race_ground_truth.rs`. See
[omega-status.md](omega-status.md#racing-a-race-starts-on-this-titles-own-data).

## What a race does with it

`oag_vex::kdcol::collision_nodes` groups the soup into the same
`CollisionNode` values the `.vex` path produces, one per surface kind, in
`SurfaceKind::ALL` order - never in the order a map happens to iterate, because
a collider's index *is* its identity to
`oag_physics::forces::Environment::self_collider` and that ordering feeds
simulation state. When `oag_raceplay::load` reads the sibling file is the
next section.

### Which circuits read the container (2026-11-03)

**The original reads `track_col.col` after every `track.vex`.** In the race
load `FUN_8121bce2` (2048 EU v1.04), `Environment_Load` takes
`%s\%strack%s.vex`, and then, at `0x8121bffe`, `bl 0x811902d4` returns the
collision manager singleton (`DAT_8151faf4`); only when it is non-null does
`0x8121c02a` format `%s\track_col%s.col` and `0x8121c034` hand it to
`FUN_81190410`, which allocates in `TrackCollisionLoader.cpp` and builds a
`KdTreeMeshShape` through `KdTree_Load` (`0x8118d134`). Nothing reads the
`.vex`'s collision nodes before that call. The `.vex` nodes are built separately,
through `FUN_8126f910`, a virtual node loader with no direct caller that calls
`TrackCollision_MeshFromNode` behind a per-node flag (`*(node+200)+8 != 0`).
**Confidence 75** that both are loaded for a race: the `.col` call is read at
instruction level; whether the flag passes for a race's collision nodes was not
followed.

**The census** (2048 base, `dlc1`, `dlc2`, and Omega, every layout both ways,
2026-11-03, a debug print at load): every circuit 2048 authored ships no
`.vex` collision node, **except `sol`**, whose `.vex` carries one `Reset`
node, `collision_reset` (991 triangles), and no ground. Its `track_col.col`
holds 4,412 byte-2 floor, 512 mag floor, 5,727 wall, 126 byte-5 and 1,022
byte-7 reset triangles. The re-shipped HD circuits (`Ubermall`,
`Talons_Junction`, `Zone_1`-`4`, `Vineta_K`, `Anulpha_Pass`, `Moa_Therma`,
`Metropia`, on 2048's DLC and in Omega's `Data\Environments`) author a full set
of `.vex` collision nodes (Floor, Wall, Reset, TrackWall, some MagFloor) **and**
ship a `.col`. Not every `.vex` copy does, and the `.col` is not always the
same set: see [below](#against-hds-own-copy).

**What this engine does**: `oag_raceplay::load::surfaces` reads the sibling
**when the `.vex` authors no ground** (no `Floor` or `MagFloor` node), and
appends its nodes after the `.vex`'s own, so `sol` races on the `.col`'s ground
with both reset volumes. Before 2026-11-03 it read the sibling only for a `.vex`
with no collision at all, so `sol`'s lone `Reset` node kept the `.col` out:
every craft fell from the grid into that volume and was put back, 153 times
each in 12,000 ticks. The re-shipped HD circuits keep their `.vex` collision
alone. **Checked, differs** from the original there: it reads both, and reading
both here would double their floor and wall under the force law, so they are
left as they raced before. On every re-shipped layout with both, the `.col`
is a subset of the `.vex` as a set of triangles, so the `.vex` alone already is
that union. A sweep of every 2048 and Omega layout both ways
(lone Ace, VENOM, 3,000 ticks) changed on `sol` only.

**Omega: ported.** Its `data\environments2048\sol\track.vex` carries the same
lone `Reset` node and the same loader serves it. Reproducer:
`crates/raceplay/tests/sol_ground_truth.rs` (both titles: a floor collider, and
floor under every grid slot).

**A reversed circuit's file is `track_col_reversed.col`** - the `_col` goes
before the `_reversed`, beside `track_reversed.vex` - and `kdcol::sibling_name`
pairs it since 2026-09-30 (before, only `track.vex` was paired, so a reversed
circuit that authors no collision in its `.vex` loaded none). 2048's packages
ship 12 of them (3 in the base package, 5 in `dlc1`, 4 in `dlc2`). Five reversed
circuits changed from no collision to this file (Amphiseum, Modesto Heights,
Sebenco Climb, Sol 2, Tech De Ra); the other reversed circuits either author
their collision in the `.vex` or do not load.

**The vertices are world space already**, so nothing composes a transform onto
them. That is measured here rather than inherited from the `.vex` path: the
Rosetta above matches 2048's triangles to HD's world-space ones within one unit.

## Against HD's own copy

2048's DLC re-ships the twelve HD and Fury circuits (28 layouts: both
directions of eight and four, plus Zone 1 to 4). Measured 2026-12-22 from the
shipped files of both titles, each through its own reader. **Where the two
differ by more than a unit, the difference is in the files** (confidence 90):

- **HD's side.** All 28 `.vex` decode to the chunk walk's closure, every
  collision node sits at depth 1 under `world` with an identity transform, and no
  node of another class carries a payload that parses as collision.
- **2048's side.** All `.col` files consume every byte, their leaf runs tile,
  and every surface byte is placed. The patch packages ship no collision.
- **Not established:** which copy the original's physics prefers where 2048's
  `.vex` and `.col` differ (the load path is confidence 75, above).

A distance here is from a triangle's centre to the nearest triangle of any
surface in the other copy, and "more than a unit" counts
(`crates/vex/tests/kdcol_hd_ground_truth.rs` pins the rows marked *; for Zone 1 and 2 it pins the wall counts). "Road" is
inside or within ten units of the HD racing line's half width in the same
direction, "off" is further out. That placement is a rough one. The unstarred
rows were measured with seven points a triangle (corners, edge midpoints,
centre) rather than the centre alone, and are not pinned.

| layout | HD off 2048 `.col` | 2048 off HD | what and where |
| --- | ---: | ---: | --- |
| Metropia * | 250 | 102 | `Wall`, `Reset`, `Floor`; road and off; up to 93 |
| Metropia reversed * | 430 | 135 | `Wall`, `Reset`, `TrackWall`; road and off; up to 93 |
| Sebenco Climb * | 46 | 12 | `Wall`, `Reset`; mostly off; up to 174 |
| Sebenco Climb reversed * | 418 | 378 | `Floor`, `TrackWall`, `Wall`, `Reset`; road; up to 127 |
| Moa Therma * | 147 | 0 | HD `Wall`; road edge; up to 4.6 |
| Modesto Heights, both | 500 to 601 | 2 | HD `Wall` far off, up to 340; reversed also about 100 `TrackWall` on the road (601 and 2 *) |
| Talon's Junction, both | 360 | 0 | HD `Wall`, far off, up to 1,406 |
| Tech De Ra, both | 240 | 0 | HD `Wall`, far off, up to 898 |
| Chenghou Project | 4 | 0 | HD `Reset`, off, up to 105 |
| Zone 1 * (walls) | 3,874 | 0 | every `Wall` and `Reset`: the `.col` has none, the `.vex` has all |
| Zone 2 * (walls) | 1,050 | 0 | most `Wall` and all `Reset`, likewise in the `.vex` |

The other layouts agree to under a unit.

- **What a race loads.** Where 2048's `.vex` authors ground (Talon's Junction
  and Ubermall both ways, Anulpha Pass and Metropia reversed, Zone 1, 2 and 4),
  this engine loads the `.vex`, so it has the Zone walls the `.col` lacks.
  Talon's forward `.vex` also keeps the walls HD has and its `.col` lacks, and
  219 `Wall` triangles 12 units from HD's, all far off the road, which neither
  has. Talon's reversed `.vex` lacks the 360 walls, as its `.col` does.
  Elsewhere the `.col` loads. For Moa Therma and Vineta K reversed the `base`
  package's `.vex` has collision nodes, but the engine reads the `dlc1` copy,
  which has none.
- **Sebenco Climb and Metropia ship one soup for both directions** (same
  vertices, triangles, surface bytes and leaf array; only the k-d node array
  differs), while HD's two directions differ. That is most of Sebenco reversed's
  difference. The HD reverse racing line has 11 points with no HD floor below,
  which this soup covers; no line point lacks floor in it.
- **HD authors `Floor` under its own `MagFloor`** on Chenghou Project reversed
  (785 of 788 `MagFloor` triangles, identical corners) and Modesto Heights
  reversed (48 of 120). 2048 keeps only `MagFloor` on Chenghou and both on
  Modesto. The "another surface type" at Chenghou is this. What it does in this
  engine: [collision.md](collision.md#a-floor-under-a-magstrip).

**Omega: checked, differs on two files.** Omega re-ships the 28 layouts under
`Data\Environments`. Its `.col` soups equal 2048's triangle for triangle except
two: Anulpha Pass forward (15,050 triangles against 15,006, the extra 46 up to
278 units from anything in HD or 2048) and Sebenco Climb reversed (17,816, its
own reverse soup, unlike 2048's). Its Metropia reversed is the forward soup, as
2048's. Not pinned by a test.
