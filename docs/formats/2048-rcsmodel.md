# Wipeout 2048's `.rcsmodel`

Wipeout HD's `.rcsmodel` is an offset-table archive read big-endian -
[rcsmodel.md](rcsmodel.md) is that format. **Wipeout 2048's is not that file.**
It shares the extension and nothing else: a linker-style image, read
little-endian, with a header section carrying relocation tables and two
back-to-back payload blocks that are rebased at load.

Read by `oag_rcs::rcsmodel::psp2`, drawn by `oag_mesh::mesh::rcs::psp2`,
validated by `crates/rcs/tests/psp2_rcsmodel_ground_truth.rs` over **all 993
files** the three EU packages ship. The loader is `RcsModel_Load`
(`0x812f15b2`), tagged `PSP2/Psp2.RcsModelLoader.cpp` - see
[track-and-collision-loaders.md](../ghidra/functions/vita-2048-eu-v104/track-and-collision-loaders.md).

## The container

```c
struct Image {                 // section A, the header
    u32 magic;                 // 0xca5caded
    u32 unread;
    u32 section_count;         // 2 with geometry, 1 without
    u32 header_size;           // section A's own length
    ...
    Descriptor sections[section_count];   // from +0x20
    Relocation tables[section_count];     // in descriptor order
};                             // then section B, then section C

struct Descriptor {            // 0x20 bytes
    u32 tag;                   // unread
    u32 size;
    u32 table;                 // its relocation table, from the end of the descriptors
    u32 entries;
    u32 link_base;             // 0 on every shipped file
    ...
};

struct Relocation {            // 8 bytes
    u32 offset;                // of a pointer, within the section named below
    u32 section;               // which section that pointer lives in
};
```

**Confidence 94.** All 993 files have `A + B + C` equal to their own length, and
the header, the descriptors and both tables tile section A with 40 bytes of tail
padding on `altima`. `RcsModel_Load` walks table 0 rebasing every pointer *to* B
and table 1 rebasing every pointer *to* C.

**The link base is zero on every shipped file**, which is the fact that makes
this readable: a pointer on disc is already the offset of its target within its
section, so nothing has to simulate the rebase.

Section **B** is a serialized C++ object graph and section **C** is raw GPU
buffer data. On `altima` all 23,711 pointer locations live in B; C holds no
pointers at all.

## The geometry

```c
struct SubMesh {               // located, not walked to - see below
    u32 index_count;           // +0x00, divisible by three
    u32 vertex_count;          // +0x04
    ...
    u32 index_buffer;          // +0x10, an offset into section C
    ...
    u32 vertex_buffer;         // +0x2c
};
```

Indices are little-endian `u16` triangle lists - section C opens
`0,1,2, 2,1,3, 4,5,6, 6,5,7`, quads split into triangle pairs. A vertex begins
with its position as three little-endian `f32`.

### The record is *located* rather than walked to, deliberately

Section B's object layout is unread. Rather than guess it, this reading takes
the one thing the header states exactly - **where every pointer into the GPU
section lives** - and pairs them: a submesh holds its index-buffer pointer and,
28 bytes later, its vertex-buffer pointer.

What makes that a reading rather than a pattern match is that it is **checked**,
and the check is arithmetic that cannot come out even by accident:

| | corpus |
| --- | --- |
| files whose sections add up to the file's own length | **993 of 993** |
| submeshes whose index buffer is `count * 2` rounded up to 4 | **244,889 of 244,889** |
| …whose index count divides by three | **244,889 of 244,889** |
| …whose vertex buffer length divides by its vertex count | **244,889 of 244,889** |
| indices naming a vertex outside their own submesh | **0 of 33,335,682** |

### The vertex stride is in no field, and comes from the buffer packing

Section C is exactly the buffers, back to back in pointer order. Sorting the
distinct pointer targets and differencing them gives every buffer's length, and
a vertex buffer's length divided by its own vertex count is the stride. That is
the same oracle [rcsmodel.md](rcsmodel.md) records as one of four for Wipeout
HD; here it is the only one needed, and it is exact rather than a search.

The strides that come out are **16 to 64 in steps of four**, 24 and 20 the
commonest.

### A second record shape closes every previously-unpaired pointer

**2026-09-02, confidence 92.** The 28-byte gap above is not the *only* shape a
submesh record takes - `oag_rcs::rcsmodel::psp2::SKY_BUFFER_POINTER_GAP`
is a second, **184 bytes**, found on `SkyCube/skycube.rcsmodel` (see
[2048-sky.md](2048-sky.md)) and tried alongside the first rather than instead
of it. Both have to pass the same arithmetic `one` already checks - a
divisible-by-three index count, a buffer whose byte length matches, a stride
the vertex count divides evenly - so a coincidental 184-byte gap elsewhere in
the corpus is rejected on the same terms a coincidental 28-byte one always
was; nothing about the check itself changed, only how many gaps this reading
tries per candidate pair did.

**The effect on the corpus is total, not incremental.** Before this reading,
`altima` alone left 5,294 GPU-pointer entries unpaired - "about one in a
hundred corpus-wide", the ["What is not decoded"](#what-is-not-decoded)
section below used to say. Adding the second gap and re-running the same
993-file sweep: submesh count rises from 244,889 to **247,536**, and
`psp2::Model::unpaired_pointers` sums to **zero across every shipped file**.
Every one of the corpus's previously-unaccounted GPU pointers turns out to be
this same second record shape - not a sky-only phenomenon (skies account for
only a few dozen of the 2,647 newly-found submeshes; the rest are ordinary
props and craft parts that happened to use the larger record), which is why
the constant is not named after skies despite where it was first found. The
existing per-submesh checks (arithmetic closure, unit-length normals, in-range
positions) all still pass at their usual bar over the enlarged corpus - see
`crates/rcs/tests/psp2_rcsmodel_ground_truth.rs`.

**What the extra bytes hold is still unread.** This finding says where the
vertex-buffer pointer sits in the second shape, not what fills the 156 bytes
between it and the first shape's own tail - a bounding box, like HD's `Mesh`
node carries, is the obvious guess and is exactly that, a guess; nothing here
confirms it.

### Positions are the model's own space - or a node's, for a mesh bound to one

A circuit's positions come out in world coordinates and a craft's about its own
origin. Measured rather than assumed: `altima`'s track model spans
x -1886..2575, y -459..839, z -1486..2435, bracketing the box its own
`track_col.col` states, while `Assegai`'s hull sits inside 2.8 x 1.7 x 7.0 units.

**Corrected 2026-09-16: that is true of a mesh with no node, and wrong for one
with.** The file's own header names a node for 130 of `altima`'s 1,153 mesh
objects (and for all 18 of a craft's), and those meshes' positions are in
*that node's* space: a median 1,086 units, and up to 5,765, from where the
original draws them when taken as world coordinates. The node table, the
`.rcsskeleton` that hierarchises it and the `.rcsanimclip` that moves it are
[2048-animation.md](2048-animation.md); `mesh::rcs::psp2::build` now places
a node-bound mesh through its node and composes nothing onto the rest. The
craft's airbrakes were the visible case - node-bound, with the node at the
tail and the flap about its own hinge, so both drew under the cockpit.

**456 of 33,335,682 positions** across the corpus fall outside a generous world
box. That is 0.0014 %, it is recorded rather than explained, and a reading wrong
about the offset would not miss by that little.

## Section B carries a vertex declaration, structurally identical to HD's

**2026-08-27.** Section B - the object graph this reading otherwise never
walks - carries a per-chunk vertex declaration in the same shape
[rcsmodel.md](rcsmodel.md#the-chunk-declares-its-vertex-layout-at-the-word-0x58-points-at)
documents for Wipeout HD: a 4-byte
header (`count`, `stride`, two reserved bytes) then `count` 8-byte attribute
records (`name_hash`, a repeated `stride`, a type byte, an offset byte). Found
by scanning section B for HD's own `~crc32` attribute-name hashes
(`position` `0xb9d31b0a`, `normal` `0xde7a971b`, `tangent` `0xdbe5f417`,
`lightmapUV` `0x26a7b665`) and decoding outward from each hit - the reproducer
is `crates/game/examples/vita_rcsmodel_rosetta.rs`.

**The container mixes byte order within one 8-byte record.** `name_hash` is
little-endian, matching the rest of this format - but the record's own
repeated `stride` field only cross-checks against the header's stride read
**big-endian**; read little-endian it disagrees on every record. Consistent
with a serializer that writes scalar fields through explicit byte shifts
(host-endian-independent) while `name_hash` is a straight native-endian word
copy that the PS3-to-Vita port never adjusted.

**Confidence 85 on the structure and the offsets below**, from the same kind
of closure this whole format's reading rests on: every decoded declaration's
attribute records cross-check their restated stride against the header's, and
the last attribute's offset plus its byte span reaches the header's own
stride exactly. Measured on the twelve HD-ported circuits' declarations (7 to
30 per environment). The common layout, stride 28:

| Attribute | Offset | Type nibble (components, code) |
| --- | --- | --- |
| `position` | `0x00` | `c3 t9` |
| `normal` | `0x0c` | `c3 t5` |
| `tangent` | `0x10` | `c4 t5` |
| `Uv1` | `0x14` | `c2 t8` |
| `lightmapUV` | `0x18` | `c2 t8` |

Smaller strides drop attributes from the tail (stride 20 keeps
`position`/`normal`/`VertexColour1`; stride 16 keeps only
`position`/`normal`) rather than reordering the ones they keep.
`find_declarations` anchors on the `position` hash and assumes it is always
record 0 (`header_at = position_at - 4`) - true on every declaration checked
by hand, not independently verified against every chunk in the corpus, so a
declaration where `position` is not first would be silently missed rather
than misdecoded.

**What the offsets do not give: the type nibble's meaning.** 2048 runs on the
Vita's SceGxm, not the PS3's RSX, so the low nibble is a different hardware
enum and HD's `RSX_*` codes are not a safe translation - confirmed rather than
assumed: `normal`'s declared type (`t5`) tested as HD's packed 11:11:10 word
at this now-*correct* offset still scores at chance (1.1% within 18°,
mean|dot| 0.311 against a 0.5 random baseline, n=532,140 - the same
position-matched HD-pairing oracle `rcsmodel.md`'s own normal recovery used).
The byte budget is a second, independent constraint: `normal@0x0c` to
`tangent@0x10` is exactly 4 bytes for 3 declared components, which alone rules
out at least one otherwise-plausible per-component width. `position`'s type
(`t9`) is the one nibble this reading can name with confidence, because
`position` is independently confirmed as 3 little-endian `f32` (measured, not
recalled) - so `t9` is *some* 4-byte-per-component float code, whatever SceGxm
calls it. (`t5`'s meaning did not stay open long - the byte-budget argument
above turns out to be the whole answer; see "The normal is cracked" below.)

`lightmapUV`'s plausibility (decodes to a finite `f16` pair within a
texcoord-shaped range) is 80.7% at the declared offset against 76.2% for the
old last-four-bytes guess - **not meaningfully different, and not evidence
either way**: on the dominant 28-byte layout `lightmapUV`'s declared offset
(24) *is* `stride - 4`, so the two tests read the same bytes on most of the
corpus. A lightmap atlas is also baked per platform, so even a correct decode
has no reason to match HD's own coordinates numerically at the same vertex -
unlike position and normal, which are geometry and port unchanged.

### A cleaner oracle exists, and it still doesn't decode the type nibble

**2026-08-27, same session.** The spatial nearest-neighbour match above drops
1,894,162 of ~2.4M candidate vertices as ambiguous - several vertices sit at
the same position with different normals at a hard edge, and a search cannot
tell which is which. An **index-exact** correspondence sidesteps that
entirely, the same way HD's `WO Track` tail was settled: if an HD submesh and
a 2048 submesh share the same vertex count *and* comparing position `v` to
position `v` directly by index agrees closely with no search at all, vertex
`v` is the same authored vertex on both platforms, unambiguously.

That correspondence is real, and rare: only 9 of 7,749 same-vertex-count
candidates (25,712 2048 submeshes total, across the twelve ported circuits)
pass a 5 cm index-agreement bar - most of a track was genuinely re-tessellated
for the Vita, and only a few submeshes were re-exported byte-for-byte in the
same order. Those nine give 1,504 vertices with zero correspondence ambiguity
- the reproducer is `crates/game/examples/vita_rcsmodel_exact.rs`.

Against that clean sample, every encoding hypothesis tried still fails to
generalise:

| Hypothesis | n | within 18° | mean dot |
| --- | --- | --- | --- |
| HD's packed word, read little-endian | 1,504 | 0.8% | -0.042 |
| HD's packed word, read big-endian | 1,504 | 5.6% | -0.019 |
| fields reordered, z derived from unit length (oracle sign) | 1,504 | 20.5% | 0.382 |

The big-endian candidate was worth trying precisely because the declaration's
own repeated-stride field (above) is big-endian in an otherwise little-endian
container - not a stretch, and still wrong. **The third row is the trap worth
naming**: two near-planar submeshes appeared, by eye, to confirm it almost
exactly - the low 11-bit field matched no HD component, but the other two
fields (reordered) landed within a few hundredths of HD's x/y, and the missing
magnitude matched a unit-sphere completion for z to three decimal places on
one of the two. Tested at scale it reaches 20.5%, nowhere near a real decode.
**Both hand-picked examples happen to be simple, close-to-axis-aligned
directions**, which a wrong candidate scheme can fit by chance far more easily
than a general one - the same shape of trap `HANDOVER.md`'s "Traps that are
live" section already records for this format, and the reason nothing here is
implemented on fewer than a full-corpus check.

What survives this pass: the index-exact correspondence itself, as a reusable,
ambiguity-free oracle for the next hypothesis - cheaper to test against than
rebuilding spatial matching, and immune to the hard-edge noise that likely
explains why the spatial-matched sweep never got a clean read either.

### The normal is cracked: three signed bytes, not a packed word

**2026-08-27, same session, next hypothesis.** Every candidate tried above
shares one assumption - that `normal`'s 4-byte slot is one packed word, HD's
shape. The declaration itself argues against that: `tangent` declares the
*same* type code (`5`) with 4 components rather than 3, and `tangent`'s own
byte budget (`+0x10` to `Uv1@0x14`) is exactly 4 bytes for those 4 components
- one byte each, no padding needed. If type `5` is a fixed **one byte per
component**, `normal`'s 3 components take 3 bytes and the 4th byte to
`tangent@0x10` is alignment padding, not a fourth used field - a completely
different shape of encoding than the packed word tried three times over
above.

An exhaustive search over that shape - every assignment of 3 of the 4 raw
bytes to x/y/z, both a signed and an HD-style unsigned-biased reading, plus
every field-to-axis permutation of the packed-word family for good measure
(60 candidates total) - against the same 1,504-vertex index-exact oracle,
settles it outright:

| Hypothesis | n | within 18° | mean dot |
| --- | --- | --- | --- |
| **`byte[0]=x byte[1]=y byte[2]=z, each `i8/127`, byte[3] padding** | 1,504 | **100.0%** | **0.994** |
| next best (bytes reordered) | 1,504 | 54.0% | 0.802 |
| every packed-word permutation tried | 1,504 | ≤27.6% | ≤0.489 |

**Confidence 96.** The winner is not merely best of a field - it is a clean
break, 0.994 against a 0.802 runner-up, and it generalises: the same decode
scores **33,335,682 of 33,335,682 normals unit-length within 2%** across
*all 993 shipped files*, not just the twelve HD-ported ones the oracle could
check content against. The unused 4th byte is `0x00` on every one of the
1,504 oracle vertices - genuine alignment padding, not a fourth field this
reading is leaving on the table. The reproducer is
`crates/game/examples/vita_rcsmodel_bytesearch.rs`; the decode lives in
`oag_rcs::rcsmodel::psp2::unpack_normal`.

**What this does not confirm**: the SceGxm symbolic name for type code `5`.
The decode behaviour (signed, one byte per component, normalised by 127)
matches what a format called `S8N` would do on Vita's GPU, but that is
recognition of a shape, not a Ghidra-confirmed symbol - `RcsModel_Load`
itself never touches section B past relocating it, and the actual consumer
(wherever the eboot binds a `SceGxmVertexAttribute` from this declaration)
was not located this session. The empirical decode is what the renderer
uses; the SDK-level name is left for whoever finds that code.

## `Uv1`'s type is cracked too: two little-endian `f16`s

**2026-08-27, later the same day the normal was cracked.** The byte budget
already argued for this - `Uv1@stride-8` to `lightmapUV@stride-4` is 4 bytes
on the common 28-byte layout, and this reading already assumed `lightmapUV`
was `f16` pairs. What settles it as fact rather than a plausible guess is
content, the same index-exact oracle that scored the normal: 1,432 vertices
across 9 same-export submeshes (twelve HD-ported circuits), decoded as `f16`
against Wipeout HD's own diffuse UV at the same authored vertices. Mean
squared distance is indistinguishable from zero; decoded as `unorm16` (the
only other 2-byte-per-component encoding the byte budget allows) it is 0.41,
chance level. The two decodings even agree on which 16 of 1,432 vertices
leave `[0, 1]` - `unorm16` cannot represent that at all, since a road texture
tiles.

**Found through a stride map first; the per-submesh pointer was measured wrong and is
exact, and is what the reader uses since 2026-10-27.** This reading was built on a stride
map (92.5% of submeshes resolved a `Uv1`; removed) because the record's word at `+0x28` was believed
to resolve for only 14.2% of the corpus. **That figure is retracted (2026-10-27; not reproduced, the old method is unknown):** the
`u32` at `+0x28` is a declaration header's offset within the CPU section on **276,239 of
276,239** Vita submeshes (base, both DLC and both patch archives), with the declared
stride equal to the buffer-derived one on every one. See
[the flat-submesh census](#the-flat-submesh-census-and-the-record-pointer). The reproducer
for the decode is `crates/game/examples/vita_rcsmodel_uv_oracle.rs`; the decode is
`oag_rcs::rcsmodel::psp2::unpack_texcoord`.

**Confidence 96** on the decode, on the same basis as the normal. What is
not decoded: `lightmapUV`'s content (offset placed via the same declaration,
but its value is a per-platform baked atlas coordinate with no HD
counterpart to check against). `tangent`'s type (`t5`, 4 components - the
byte budget argument for `normal` does not apply since 4 components exactly
fill 4 bytes) is cracked too, at a lower confidence than this - see the next
section.

## `tangent` is cracked too, at a lower confidence

**2026-09-16, confidence 76.** `tangent` (`t5`, 4 components, `+0x10` on the
common 28-byte stride) decodes the same way `normal` does - one signed byte
per component, `byte/127.0` - extended to all four bytes rather than
three-plus-padding, since 4 components exactly fill 4 declared bytes and
leave nothing spare the way `normal`'s 4th byte was. This is weaker evidence
than `normal`'s 96, for a reason specific to this field: **there is no
Wipeout HD twin to check content against.** HD's own renderer has no decoded
tangent frame either - `oag_rcs::rcsmodel`/`oag_mesh::mesh::rcs` (the HD
module) name a tangent frame among the inputs HD's renderer still lacks, not
among what it has decoded - so the index-exact oracle that settled `normal`
and `Uv1` has nothing to compare against here. What follows instead is
internal consistency, scored against deliberately-wrong controls the same
way every other reading on this page is.

**The method**: every byte assignment of the four raw bytes to `(x, y, z, w)`
- which byte is `w` (4 choices) x every ordering of the other three as
`(x, y, z)` (6) x two signedness conventions (`i8/127`, HD's unsigned-biased
`u8/127.5-1`) = 48 candidates - scored over 6,653,653 vertices across the
base package and both DLC packs whose declared stride names a `tangent`
attribute, by unit length of the `(x, y, z)` part and by `|dot|` against the
already-cracked `normal` at the same vertex (a tangent is authored
orthogonal to its normal, so `|dot|` near 0 is the signal and near 0.5 is
chance). Reproducer:
`crates/game/examples/vita_rcsmodel_tangent_bytesearch.rs`.

| Candidate | unit-length pass (`|len-1|<10%`) | mean `|dot(normal)|` | orthogonal-ish (`|dot|<0.342`) |
| --- | ---: | ---: | ---: |
| **`x=byte[0] y=byte[1] z=byte[2]` (`i8/127`), `w=byte[3]`** | **58.1%** | **0.219** | **71.1%** |
| next best of the same byte set, reordered | 58.1% | 0.391-0.492 | 36.9-49.2% |
| best of a different byte set (`u8/127.5-1`, `w=byte[0]`) | 29.2% | 0.480 | 32.8% |
| CONTROL (`byte[0..3]/255`, no sign, not a plausible encoding) | 23.2% | 0.407 | 47.4% |

**The winning row is not merely best of 48 - it is the unique best of the six
permutations that share its own byte set**, which is what makes this a
reading rather than a coincidence: those six all have identical unit-length
statistics (permuting which byte is `x`/`y`/`z` cannot change the vector's
length), so the only thing separating 0.219 from 0.391-0.492 is that this
one ordering is the *authored* one. A coincidental byte-set match would not
show that spread.

**Restricted to the 58.1% that pass the unit-length band, the signal
sharpens substantially**: mean `|dot|` falls to **0.102** and 86.5% of
tangents land within 20 degrees of perpendicular to the normal - against
23.2%/0.407/47.4% for the control on the same terms. A length histogram
shows this is a real population, not an average of unrelated values: a
sharp spike at `len` in `[0.9, 1.0)` (3,524,011 of 6,653,653 vertices)
alongside a long tail including a genuine cluster near `len` = 0
(669,437 vertices, `[0, 0.1)`).

**The remaining ~42% is read as degenerate tangent data, not a second
encoding** - checked rather than assumed: restricting to vertices whose
`Uv1` at the same declaration also decodes finite (ruling out the
declaration/stride-mismatch trap `SubMesh::non_finite_texcoords` documents,
which affects ~21% of texcoords corpus-wide) barely moves either number
(58.9%/0.206/72.9% clean against 43.8%/0.472/37.0% dirty - the *dirty*
subset is worse, as expected, but 95% of all vertices are clean and the
clean subset alone still shows the same weaker-than-`normal` shape). A
tangent basis is commonly undefined or authored as a near-zero vector at UV
poles and seams on real assets, which is consistent with the near-zero
cluster in the length histogram.

**`w`, the fourth byte, reads as a handedness sign on the well-formed
subset**: across the full corpus it is exactly `+-127`/`-128` on only 48.0%
of vertices (top values `-127`, `127`, then a long tail), but restricted to
the same unit-length-passing 58.1% it is exactly `+-127`/`-128` on **82.6%**
- consistent with a genuine `+-1` handedness sign that only means something
once the `(x, y, z)` part is itself well-formed.

**Not runtime-verified.** `RcsModel_Load` (`0x812f15b2`) never touches
section B past relocating it, same as for `normal` and `Uv1`, and the
function that actually binds a declaration's fields into a
`SceGxmVertexAttribute` at runtime was searched for and not located this
session: `search_strings` for a vertex-declaration/attribute source tag
found `System/Render/Model.cpp`, the plausible runtime mesh class, but its
one located caller (`FUN_81287fd4`, not named - confidence too low) is a
texture mip-generation routine, not vertex setup; walking back from
`sceGxmDraw` (NID `0xBC059AFC`) is the same documented dead end the material
binding's own confidence-90 section above already hit. No function was
named, so `names.tsv` gains no row.

Implemented as `oag_rcs::rcsmodel::psp2::unpack_tangent`, wired into
`psp2::SubMesh::tangents` and counted (not yet drawn with) in
`oag_mesh::mesh::rcs::psp2::Report::decoded_tangents` -
`just play 2048 --race` now reports e.g. "260533 tangent(s) decoded, unused
(no normal-map consumer yet)" for Altima's own circuit mesh. **Confirmed to
change nothing visually**: the pre-change render (not kept) and the post-change render are byte-identical (`cmp` exit 0) - nothing in
this title's mesh path samples a tangent-space normal map yet, so adding the
data changes only the load report, not a pixel. Neither the shared
`GpuVertex` vertex layout nor `mesh.wgsl` (used by every title's mesh path)
was touched, deliberately: there is no consumer to justify the risk of
changing a struct every title's rendering depends on for data nothing reads.

## The material table is read, and finding a submesh's own binding was tried and ruled out

**2026-08-27, same day.** `.gxt`/`.rcsmaterial` ASCII text sits in the clear
inside section B - 52,637 and 34,388 occurrences across the 993-file corpus -
found the same way the buffer pointers were: pair a pointer to the thing it
points at. A file-level header (`+0x44` count, `+0x48` an offset table)
names every material's 64-byte header, which carries the `.rcsmaterial` path
at `+0x04` and a technique/shading-group name at `+0x18`. Every texture a
material references is found by scanning that material's own byte extent for
any pointer resolving to `.gxt` text, rather than by decoding the shader
input table's own struct - that struct's shape changes with entry count in a
way this reading did not solve (clean at two entries, garbage read past it
at four, six or eight). See `oag_rcs::rcsmodel::psp2::material`'s module
doc for the full account, including a trap worth naming: the first version of
this reading capped the file-level count at 64, calibrated from small props
and a 16-submesh craft, which silently rejected altima's own 527 real
materials as implausible. Fixed once the miscount was traced back to the
cap rather than the read.

## Which submesh uses which material: a plain index, `0x18` bytes before the record

**2026-08-27, later the same day. Confidence 90.** An earlier pass this same
day recorded this as genuinely unresolved, and that pass's reasoning was sound
while its conclusion was wrong - which is the part worth carrying forward.

It had checked every submesh record field against every *material's own
identity*: the two unidentified header words at `+0x00` and `+0x08`, the name
pointer, and the still-uninterpreted 64-bit word 8 bytes past a submesh's
vertex pointer. Nothing matched anywhere in the corpus, and nothing ever could
have: **an index does not resemble the thing it indexes.** A submesh carrying
`3` matches nothing about material 3, so a search for a material's identity was
structurally blind to the answer.

Searching for an *index* instead - a small integer in `[0, count)` - finds
exactly one field, `0x18` bytes **before** the record's own start
(`psp2::MATERIAL_INDEX_BEFORE_RECORD`), as a little-endian `u32` whose high
half is `0` on every submesh measured. The offset is negative because the
record is *located* rather than walked to (see the section above): what this
reading calls the record's start is where its two buffer pointers put it, not
the start of whatever enclosing struct section B serializes.

### The control group is the evidence, because small integers are everywhere

Swept over every byte-, half- and word-aligned offset from `-0x60` to `+0x80`
across all three EU packages:

| Condition | Result |
| --- | --- |
| Value inside `[0, material count)` | **244,889 of 244,889 submeshes**, no violation |
| Value `0` on every submesh of a one-material model | **147 of 147 models**, no violation |
| Distinct values used per multi-material model | **80.3 on average** |

The first two conditions are passed by **nineteen** offsets in that window -
lots of fields are accidentally small. The third is what separates them:
eighteen of the nineteen average **3.2 or fewer** distinct values per
multi-material model, where this one averages 80.3. **86 of the 414
multi-material models name every single material they declare** through it,
and 138 name at least 90%. Altima's own circuit uses **525 of its 527**
materials across 2,800 submeshes; a field that merely happened to be small
cannot do that.

### And it reads correctly where a human can check it

`feisar2048\3`'s sixteen submeshes resolve to five of its six materials:
`2048_ship_tech` on seven, `2048_ship_paint_shiny_final` (the team livery) on
four, `2048_ship_plastic` on three, `2048_ship_lights` on one, and
`2048_ship_glass_dg` on **exactly one**. **Re-measured 2026-09-02**, after
`SKY_BUFFER_POINTER_GAP` found six more submeshes on this same craft (22 in
total): `2048_ship_tech` on eight, `2048_ship_paint_shiny_final` on four still,
`2048_ship_plastic` on five, `2048_ship_lights` on three,
`2048_ship_glass_dg` still on **exactly one**, and `2048_engine_additive` -
absent from the count before, not merely under-counted - on one. All six of
the craft's materials are used now, not five.

That last one is the canary. The submesh a name match would have guessed at -
the one authored `GlassShape` - is the one this index independently lands on,
**without any name being compared**. Name-matching a submesh to a material is
the invented-not-measured failure `CLAUDE.md` forbids, and is exactly what the
earlier pass rightly refused to do; that it agrees here is corroboration, not
the method.

### What holds this at 90 rather than higher

**It is measured, not read out of the executable.** `RcsModel_Load`
(`0x812f15b2`) never touches section B past relocating it, and the function
that binds a submesh to a GPU texture unit was **not located**: all eleven
callers of `sceGxmDraw` (NID `0xBC059AFC`) in `vita-2048-eu-v104` turn out to
be debug primitives, sprite quads and the engine-flare effect, so this engine's
mesh path reaches the GPU some other way - a deferred command buffer, by
hypothesis, not read. No function was named, so
[names.tsv](../ghidra/functions/vita-2048-eu-v104/names.tsv) gains no row.
Confirming the field at the instruction level is the one thing that would take
it past 90, and it stays open.

The three words beside it are still unread: `-0x20` and `-0x1c` are `0`,
`-0x10` is `0xffffffff` and `-0x08` is `0x00010001` on every file sampled.

Reproducers: `vita_rcsmodel_material_index_check.rs` (the
craft and the circuit read out in full). Pinned by
`crates/rcs/tests/psp2_rcsmodel_ground_truth.rs`.

## A texture bound also would not have painted, until the same day

**2026-08-27.** Even granting a resolved binding, a sweep of every distinct
diffuse `.gxt` the corpus's materials name (6,135 of them) found **15 decode**.
The other 6,120 failed with `gxt::Error::Unsupported` - 6,037 of them format
`0x83` (`PVRTII4BPP`). So "load textures" had two independent gaps stacked, and
neither was a follow-on to the other: the binding above, and the pixel format
almost everything is compressed in.

**Both are closed.** `oag_texture::pvrtc` decodes `PVRTII4BPP` at confidence
92, validated against Wipeout HD's own `.gtf` copies of 2,284 shared textures -
see [gxt.md](gxt.md), and [pvrtc.md](pvrtc.md) for the decoder.

## The PS4 Omega Collection reads through this module

Added 2026-09-29 (`omega-race`). Omega's `.rcsmodel` is this container with
**64-bit pointers** and `0x100` in header word `+0x04` (0 on all 953 of 2048's
base package, `0x100` on all 1,272 PS4 entries). Everything above holds with
three changes, each measured on Omega's corrected extraction: the submesh
record's vertex pointer sits 32 bytes past its index pointer
(`PS4_BUFFER_POINTER_GAP`, confidence 90; on `ag_systems\ship.rcsmodel` 9 of the
12 records), its material index sits 0x28 bytes before the record (not 0x18),
and the material table is found by the 64-bit pointers to its `.rcsmaterial`
paths (confidence 75) with each texture ranked by the sampler-name hash 0x18
bytes before its `.gnf` pointer (confidence 85). Positions, triangles and the
three-signed-byte normal decode at the same offsets: unit length, mean 0.994.
Omega's Feisar and Qirex hulls agree with 2048's ports on submeshes,
triangles and materials. The node table is read on PS4 with 8-byte pointers
([`2048-animation.md`](2048-animation.md#the-models-node-table)). Evidence and
counts: [omega-status.md](omega-status.md#racing-a-race-starts-on-this-titles-own-data).

## Omega's skinned record: a fourth gap, 200 bytes (2026-11-20, `omega-crowd-rigs`)

`data00.psarc` left **82 relocation pointers unpaired**. They are 41 records, one in each of
`Data/crowd/Rigs/{male,female}NN[_shadow].rcsmodel` (40 files) and `Data/startanim/model/start.rcsmodel`:
the vertex-buffer site sits **200 bytes** past the index-buffer site
(`PS4_DECLARED_BUFFER_POINTER_GAP`, confidence 85; tried on PS4 files only). Census over all nine
`data00..09` archives (the patch archives hold none of these files): 41 of 41 pairs have the
gap 200 and the record's word at `+0x20` (a CPU pointer) equals the vertex site, so the 200 is the
size of the declaration the record keeps between its two buffer pointers, not a format constant.
Every pair clears `one`'s arithmetic (index count divisible by three, buffers of the stated
length, stride 36 on all 40 rigs). The other unpaired pointers of the corpus are unchanged:
`data04` 2 (Sol) and `data08` 6 (the front-end scenes), asserted by the censuses.

**The declaration is two pointers deep here.** `PS4_DECLARATION_POINTER` (`+0x28`) holds zero on
this record; `+0x18` names a slot that holds the header's address (`male01`: `+0x18 = 0xca0`, the
word there `0xcb0`, a stride-36 header with six attributes). Read that way all 41 resolve.

**The vertex** (stride 36, confidence 90 for the roles, measured): position `f32` x3 at 0, normal
at 12 and tangent at 16 (the PS4's signed-byte types), `Uv1` as two halves at 20, then two
attributes whose names are not recovered (`~crc32` `0xf0768d21`, `0x45177157`): **four `u16`
skin weights at 24** (type nibble 9; the four lanes sum to 65,533..65,535 on all 21,344 vertices of
the 40 rigs) and **four `u8` bone indices at 32** (type `0xa`; every index with a non-zero weight
is below the sibling `.rcsskeleton`'s node count, 17 to 19 against 18 to 21 nodes). The
skeleton's node ids equal the model's node table on all 40. `SubMesh::skin_weights` and
`skin_indices` carry them. Positions are authored at one hundredth of a metre (the root bone
carries scale 100; the figures are 1.69 to 1.75 tall after it).

Pinned by `omega_race_ground_truth::data00_rcsmodels_decode_and_close_completely` (625 files,
38,403 submeshes, 0 unpaired, `check_crowd_rig` on each of the 40 rigs) and by
`psp2_flat_census_ground_truth::omega_data00` / `omega_declaration_ground_truth::data00_...`
(620 files, 38,403 submeshes, every record resolves its declaration). **2048 (Vita): checked, differs**: no
Vita file has a pair this gap would take (`unpaired_pointers` is zero on every Vita file, and
the gap is not tried on one), and 2048's base package lists no `crowd/rigs` path.

## The Vita's skinned banners (2026-12-14)

The tall team banners on the posts of Queens Mall, Capital Reach (`bridge`) and Subway (`postBanner*Shape`,
material `fc06_lambert_simple_bonecount2`) are skinned meshes: flags `0x0306`, no node, their
32 vertices around the mesh's own origin (7 by 45, `x` -3.5..3.5, `y` 7.5..52.5). Until this was
read they drew there, off the circuit, and only the poles showed.

**The Vita's skinned vertex** (stride 32, confidence 92): position `f32` x3, normal at 12, `uv1`
halves at 16, then **four weights as unsigned normalised bytes (type `4`) at 20** under the hash
`0xf0768d21` and **four `u16` bone indices (type `3`) at 24** under `0x45177157`: the same two
hashes as Omega's crowd rigs, in other types. No vertex weighs more than two joints.

**A bone index is global**: it counts the `.rcsskeleton`'s nodes. Each banner's vertices weigh
a run of seven of them: a post (the root, not animated on Mall), and two chains of three joints
2.33 apart, 15 and 30 units below it, keyed by a 4 s loop in the `.rcsanimclip`. Vertices on
the pole edge and the top row are weighted to the post, so the cloth hangs off its pole and waves
at the free corner.

**The inverse bind matrices are at the file header's `+0x24`** (confidence 92): one `f32[16]`
per joint in bone-index order, from that offset to the mesh table. Queens Mall and Capital Reach
hold 56, Subway 63, the start animation 34; the pointer is null on Anulpha Pass and Altima, which skin
nothing. Read by `oag_rcs::rcsmodel::psp2::nodes::Scene::inverse_binds`. The matrices carry the
whole placement: Queens Mall's first is a half turn about `y` with the translation
`(3.5, -52.5, 0)`, which puts the mesh's top row at its post (y 309.7).

A vertex draws through `p * inverse_bind[j] * world[j]` at time t, blended by its weights
(`oag_mesh::mesh::rcs::psp2`'s `banner_skin`). Evidence that it is the original's placement
(confidence 95, a capture): on the grid capture the six banners in view are Piranha, Feisar and
Auricom on the left and Qirex, AG-R and AG Systems on the right, each on the pole the original
shows it on. The 2048 grid pair's mean grey moved from 18.83 to 17.20.

Census: all 26 Vita `0x0306` mesh objects are Queens Mall's 8, Capital Reach's 8, Subway's 9 and
`Data/StartAnim/model/start.rcsmodel`'s 1. No DLC circuit has one, so Vineta K's missing logos
have another cause. The start animation (34 joints, `fc06_lambert_simple`) is **not** skinned by
this reader. Pinned by `psp2_banner_skin_ground_truth` (`oag-mesh`).

**Omega: checked, differs.** Its `environments2048/{mall,bridge,subway}/track.final.rcsmodel`
carry the same `postBanner` objects (8, 8, 9) re-cooked: 550 vertices each, bound to a node
(flags `0x0201`), no weights, material `flag_new`. The node's bind puts them where the Vita's
banners hang, and they draw through the ordinary node path; whether `flag_new`'s vertex program
waves them is unread. Which team stands on which pole there differs between the shadPS4 capture
(`omega/queens-mall-2048`) and ours, also unread.

## The flat-submesh census, and the record pointer

Measured 2026-10-27 (`2048-flat-census`), `crates/rcs/tests/psp2_flat_census_ground_truth.rs`
(15 tests, one per archive, counts pinned). Census: **1,174 Vita `.rcsmodel` entries**
(base 953, DLC1 20, DLC2 20, patch v1.04 `data1` 7 and `data2` 174; listed from each
archive's own path table) holding **276,239 submeshes**, and Omega's five base archives
plus four patch archives (**1,272 entries, 239,108 submeshes**; `data09` holds none).

**The record pointer.** The `u32` at record `+0x28` is a relocation site of the CPU
section's own table (table 0, pointers into section B; `submeshes` walks table 1) on all
276,239, and, linked at base 0, the offset of the submesh's own declaration header. Resolves on **276,239 of 276,239**, stride agrees on all.
Control group, independent of the pointer's own arithmetic: a submesh's material binds a
`lightmap` sampler (`Material::sampler(LIGHTMAP_SAMPLER)`, the Vita's `lightmap` field is
not read) **if and only if** its own declaration carries `lightmapUV`: 74,613
submeshes have both, 201,626 neither, **0 in either off-diagonal cell** (every archive
separately). A second check: 0 Vita submeshes whose own declaration names no diffuse
coordinate while the material names a `DiffuseTexture`/`DiffuseAlphaMap`/`DiffuseMap`
sampler. (Omega had 235 such in `data00` and 432 in `data04`; see "Omega's lower-case `uv1`
f32 pair" below: the coordinate exists, and the reader now reads it. Zero on every archive
today, asserted.)
**Confidence 95** that the pointer is the record's own declaration. The older 14.2%
figure is not reproduced: `find_by_header` resolves all of them today.

**The stride map picks a different attribute from the record's own on 78,685 of 276,239
Vita submeshes (28.5%)**, by `Uv1` offset or by the declaration lacking one. The layouts
show how: the stride map's "first declaration of this stride that names `Uv1`" reads
`Uv1` at `@20` of a layout whose own declaration is `7a3f521c:2x8@16`, `1aaf7631:4x4@20`
(the diffuse set is named `7a3f521c`, `Uv1` is absent, and `@20` is the vertex colour
bytes), or `lightmapUV@20` (1,763 of Empire Climb's `track.rcsmodel` submeshes read the
lightmap coordinate as the diffuse one, 2,099 the vertex colour). Diffuse sets seen under other hashes: `7a3f521c`,
`db7b4546`, `a1142f57`, `2de13574`, `e33603a6`; and 2,291 base submeshes carry the diffuse
set as a **float pair** (`2x9`), which `unpack_texcoord` does not decode.

**Wired 2026-10-27 (`2048-vita-decl`).** The Vita reader now takes the diffuse set from the
record's own declaration (`Declarations::of_record`, `VertexDecl::own_diffuse_texcoord(half)`
with the container's half type: PS4 `1`, Vita `8`), `Uv1` where named, else the first
two-component attribute that is not `lightmapUV`. The stride map and `find_by_stride` are
deleted, and tangents read the own declaration too. The tables below are the census
**before** that change (the reader as it was); the pinned counts in the test are the
after, given in "After the wiring" at the end of this section.

**Per archive, the reader as it was (stride map), before 2026-10-27.** "Flat" is empty (no `Uv1` in the chosen
declaration) plus all-zero texcoords. "Fixed" is a flat submesh whose own declaration reads
a non-zero coordinate.

| Archive | Submeshes | Flat submeshes | Flat triangles | Disagree | Flat and fixed (tris) |
| --- | ---: | ---: | ---: | ---: | ---: |
| base `data.psarc` | 170,164 | 36,441 | 5,002,875 | 56,948 | 10,659 (1,186,570) |
| DLC1 | 53,440 | 1,067 | 82,198 | 4,103 | 689 (43,075) |
| DLC2 | 23,932 | 1,190 | 946,457 | 3,096 | 470 (61,568) |
| patch `data1` | 10,410 | 2,978 | 555,137 | 6,090 | 8 (270) |
| patch `data2` | 18,293 | 8,083 | 843,060 | 8,448 | 5,688 (564,951) |

**Per circuit, base archive, without the Zone model** (a directory's `trackZone.rcsmodel` is
flat colour by design and was inflating every directory total; the rows are `track`,
`skycube` and the start-grid parts, pinned by `base_circuits_without_zone_are_pinned`).
Flat = empty plus all-zero; share is of the row's triangles:

| Circuit | Triangles | Empty | All-zero | Flat share | Partly zero |
| --- | ---: | ---: | ---: | ---: | ---: |
| bridge | 600,577 | 511,281 | 0 | **85%** | 6,488 |
| tower (Empire Climb) | 486,724 | 75,035 | 1,449 | 16% | 209,561 |
| sol | 272,600 | 38,476 | 0 | 14% | 44,708 |
| park | 381,069 | 48,429 | 0 | 13% | 24,331 |
| subway | 663,407 | 63,867 | 32 | 10% | 70,607 |
| arena | 399,934 | 32,658 | 858 | 8% | 10,341 |
| altima | 434,182 | 33,258 | 0 | 8% | 101,577 |
| cathedral | 449,440 | 30,417 | 0 | 7% | 43,860 |
| square | 510,592 | 18,427 | 0 | 4% | 21,375 |
| mall | 506,303 | 15,365 | 0 | 3% | 55,027 |

Patch v1.04 `data2` replaces `bridge` (580,679 triangles, 492,143 empty) and `park`
(365,249; 33,089 empty) main models, so a patched install draws those; `tower`'s
`track.rcsmodel` is unpatched. Bridge's flat set is nearly all of its triangles on both
base and patch: see the Omega paragraph for why that is authored.

**Empire Climb, `track.rcsmodel` (what a normal race loads)**, 4,957 submeshes, 470,840
triangles, pinned by `empire_climb_is_pinned`:

| Class | Submeshes | Triangles |
| --- | ---: | ---: |
| empty `Uv1` (reader draws the origin texel) | 685 | 59,631 |
| all-zero texcoords | 78 | 1,449 |
| flat total | 763 | 61,080 (13%) |
| partly zero | 1,760 | 209,561 |
| with a non-finite coordinate substituted | 1,456 | 184,902 |
| reader's declaration differs from the record's own | 4,477 | 390,244 (83%) |
| of those: the reader's offset lands on the lightmap, a vertex colour, a tangent or no attribute | 3,897 | 353,130 (75%) |
| of those: lands on another non-lightmap two-component attribute | 0 | 0 |
| of those: the reader found no `Uv1` (counted as empty above) | 580 | 37,114 |
| own declaration: no diffuse coordinate at all | 22 | not pinned |
| own declaration: float-pair diffuse (not decoded) | 139 | 25,125 |
| flat today and a real coordinate through the own declaration | 658 | 38,563 |

So on a normal Empire Climb race the flat submeshes are 13% of the triangles, and the
larger measured defect is that **75% of the triangles (3,897 submeshes) read a "diffuse"
coordinate out of the lightmap coordinate, a vertex colour or a tangent**, wrong whichever
attribute the diffuse one is (this count does not depend on the confidence-70 fallback;
all 3,897 are cases where the record's own declaration puts something else at that offset).
The remaining 580 differing submeshes are the ones the reader draws flat. The Zone circuit `trackZone.rcsmodel` in the same directory is 10,386 submeshes and
981,368 triangles of the 15,512 and 1,468,092 the directory tallies.

**Omega answers the same census, and it is not near zero.** Its reader already uses the
record's pointer (8 bytes), so nothing disagrees (0 of 239,108), but a submesh whose own
declaration names no diffuse coordinate is authored flat: 14,670 of `data00`'s 38,362,
36,644 of `data04`'s 108,417, and Omega's `environments2048/bridge` has 5,828 of 11,795
with no coordinate, where 2048's Vita `bridge` has 5,809 flat in the same circuit and 5,652
whose own declaration names none (file-to-file: Omega's `bridge` main model against Vita `bridge`, both with the Zone model
kept apart; **checked, applies**: the authored-flat set is the same on both titles, so it
is not a reader fault). Flat 2048 triangles that the pointer cannot
rescue are authored; 10,659 base submeshes (1,186,570 triangles) it can.

**Ready to wire, with what is still unproven.** Reading `Uv1` through the record's own
pointer (Vita `u32`, as `Declarations::of_record` already does for `bars_blend`) fixes
every case above where the own declaration names a half-pair diffuse set. It needs the
same "first non-lightmap two-component half" rule `own_diffuse_texcoord` applies, with the
Vita half type nibble (8) instead of the PS4's (1): `own_diffuse_texcoord` is currently
PS4-typed and returns `None` on a Vita `7a3f521c:2x8`. Unproven: that the first such
attribute is always the diffuse one (the lightmap control group does not tell diffuse from
`Uv2`), and the 2,291 float-pair submeshes need a decode or a refusal by name. Confidence
**85** on "resolving per record fixes the flat and wrong-attribute draws", **70** on the
fallback attribute choice. Judge the wiring against an original Empire Climb frame.

### After the wiring

Pinned by `psp2_flat_census_ground_truth.rs`; "disagree" now means the texcoords the reader
returns differ from a fresh decode of the record's own diffuse attribute, and is **0 on every
archive**. Flat = empty plus all-zero.

| Archive | Flat submeshes before | after | Flat triangles before | after |
| --- | ---: | ---: | ---: | ---: |
| base `data.psarc` | 36,441 | 46,569 | 5,002,875 | 4,655,125 |
| DLC1 | 1,067 | 515 | 82,198 | 44,926 |
| DLC2 | 1,190 | 845 | 946,457 | 891,166 |
| patch `data1` | 2,978 | 6,790 | 555,137 | 709,683 |
| patch `data2` | 8,083 | 2,897 | 843,060 | 303,563 |

The base and `data1` flat counts **rise**: submeshes the stride map drew with a stray
coordinate (a lightmap coordinate or a vertex colour read as UV, nonzero so not counted flat)
are now correctly empty, because their own declaration names no diffuse set (46,541 empty on
the base archive, mostly Zone models and authored-flat geometry, the 4,654,533 triangles of
which draw flat by design). What fell is the wrong-attribute reading, not the flat count.

| Base circuit, no Zone model | Empty before | after | All-zero before | after | Partly zero before | after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| tower (Empire Climb) | 853 / 75,035 | 22 / 432 | 78 / 1,449 | 0 | 1,760 / 209,561 | 405 / 37,903 |
| bridge | 5,220 / 511,281 | 20 / 1,132 | 0 | 0 | 96 / 6,488 | 192 / 13,828 |
| altima | 319 / 33,258 | 0 | 0 | 0 | 120 / 101,577 | 72 / 8,161 |
| arena | 313 / 32,658 | 2 / 92 | 4 / 858 | 0 | 157 / 10,341 | 139 / 9,255 |
| cathedral | 320 / 30,417 | 33 / 888 | 0 | 0 | 252 / 43,860 | 222 / 17,646 |
| mall | 193 / 15,365 | 15 / 256 | 0 | 0 | 435 / 55,027 | 354 / 24,243 |
| park | 827 / 48,429 | 4 / 77 | 0 | 0 | 243 / 24,331 | 242 / 24,268 |
| sol | 597 / 38,476 | 27 / 320 | 0 | 0 | 93 / 44,708 | 74 / 5,544 |
| square | 212 / 18,427 | 13 / 324 | 0 | 0 | 521 / 21,375 | 387 / 19,059 |
| subway | 641 / 63,867 | 8 / 174 | 2 / 32 | 0 | 629 / 70,607 | 533 / 31,554 |

(Submeshes / triangles.) Bridge's flat set (5,220 / 511,281 before, 20 / 1,132 after) fell
with the rest: the "85% flat, authored; Omega's bridge matches" reading in the Omega paragraph
above came from the stride map's count and is not re-derived here. Recheck it against this
table before quoting it.

Empire Climb `track.rcsmodel` (4,957 submeshes, 470,840 triangles), after: empty 22 / 432,
all-zero 0, partly zero 405 / 37,903, non-finite 0 (was 1,456 / 184,902), reader on the
wrong attribute 0 (was 3,897 / 353,130). Of the 4,957, **4,761 submeshes (443,593 triangles)
answer by the confidence-70 rule** (no `Uv1` named, first non-lightmap two-component
attribute), 139 (25,125) read a float pair, and 22 (432) name none. Corpus-wide with
texcoords: 80.7% of 247,536 submeshes (was 92.5% by the stride map, 27% of those wrong);
non-finite substituted vertices 520 of 27.3 million (was ~21%).

**The `2x9` float pair is decoded**, as two little-endian `f32`s, on the same terms as the
half pair: 2,291 base submeshes (349,627 triangles), 356 in DLC1, 289 in DLC2, 36 in `data1`,
527 in `data2`. Rendered through Empire Climb's float-pair submeshes it draws textured.
**Omega: float-pair diffuse sets, two families.** 23 `data02` submeshes (164,838 triangles,
stride 40) whose named `Uv1` is type nibble `0`, a PS4 `f32` pair (the reader took them as a
half pair until the "Omega `Uv1` of type 0" section below), and the lower-case `uv1` family of
"Omega's lower-case `uv1` f32 pair" below.

**Lineage, 2048 and Omega: ported.** Omega already read the record's own pointer (0
disagreements of 239,108); 2048 now does too, through the same `Declarations::of_record`, and
every Omega pin is unchanged by the wiring.

### Omega's lower-case `uv1` f32 pair

Measured 2026-11-07 (`omega-flat-meshes`), `psp2_flat_census_ground_truth.rs`. The 235
(`data00`) and 432 (`data04`) Omega submeshes whose material names a diffuse-family sampler and
whose declaration names no `Uv1` all carry **`7a3f521c:2x0`**, a two-component PS4 type-0 (`f32`)
pair, at the offset after `normal` (declarations `position, normal, 7a3f521c@16` at stride 24,
`+ 1aaf7631:4x11@24` (`NOVAColor`) at 28, and two larger ones). `0x7a3f521c` is `~crc32("uv1")`,
lower case, the name the `fc*` object-library vertex programs give their input. The fallback
rule accepted only a half pair (`1`) or the Vita's float type (`9`), so type `0` fell through.

| Where | Submeshes | Materials (all `data/environments2048/shared/objectlibrary/materials/` unless noted) |
| --- | ---: | --- |
| `data00` (mall 96 / 30,982 triangles, tower 139 / 25,125) | 235 | `fc06_lambert_simple` 59, `fc09_effects_vscroll_lambertalpha_emissive` 6, `fc10_effects_vscroll_lambertalpha_emissive` 98, `fc12_phong_simple_specpow` 56, `fc18_phong_alpha_tintspec_normal_specpow` 16 |
| `data04` (altima 35, arena 48, bridge 29, cathedral 45, park 19, sol 44, square 68, subway 144) | 432 | `fc06_lambert_simple` 131 (shared 120, sol's own 11), `fc09_..._emissive` 68, `fc10_..._emissive` 218 (shared 170, arena's own 48), `fc12_phong_simple_specpow` 15 |

**What the program does with it** (`oag-rcs` example `gcn_dump`, `fc06_lambert_simple`,
vertex `Shdr @0x29c4`, pixel `@0x2dc4`; confidence 90): the vertex program's inputs are
`position` and `uv1`; the fetch fills `v8..v9` (two dwords) and `exp param1 v8, v9` passes them
through unchanged; the pixel program interpolates `attr1.xy` and `image_sample`s
`DiffuseMapSampler` (`DiffuseAlphaMapSampler` for `fc12`) with it. So the coordinate is a
second-stream-free, plain vertex attribute, the sampler is read, and the 235 + 432 were a
reader gap, not an unused sampler. The values are real coordinates: finite, tiling ranges such
as `-0.63..1.63` (`fc06`), `v` offsets into the tens for the `vscroll` effects.

**Fix.** `VertexDecl::own_diffuse_texcoord(half, float)` takes the container's float type and
accepts it for `LOWERCASE_UV1_HASH` only (the first attempt, accepting any type-0 pair,
changed 2,115 more submeshes across all six archives that ship models: type-0 pairs under
other names, not shown to be diffuse coordinates, so it was scoped to the name the programs
read). Result: `data00` 235, `data04` 467 submeshes
gain texcoords: the 432 plus **35 `fc02_effects_uscroll_vscroll_colour_emissive_alpha`**
(`data04`; their only sampler is `EmissiveMap`, hash `0x19d166c1`, not diffuse-family; the
program reads `uv1` through `Emissive_UV_Scale` and `time` into `EmissiveMapSampler`). Flat
today: `data00` 14,438 submeshes / 2,849,186 triangles (was 14,673 / 2,905,293), `data04`
36,178 / 4,679,177 (was 36,645 / 4,892,704); `data01`, `data02`, `data03`, `data08` unchanged.
The census now asserts "diffuse-family sampler, no diffuse coordinate" is empty on every
archive, and names the material and declaration if it fires.

**Frame.** `oag-game data/extracted/ps4 --race --track 'Data\environments2048\altima\track.vex'
--hold cross --ticks 600 --size 1280x720 --no-audio`, quick build, before from `main`: the
gate frame at the right of the chase view (a pylon with a red-striped panel) was one flat
grey and white; after, it carries the rock and metal texture and the red stripes. 71,461 of
921,600 pixels differ at tick 600, 3,138 at tick 120.

**2048 lineage: ported.** 2048 carries the same family as a float pair `7a3f521c:2x9`, which
the fallback already read. File to file, the per-circuit sum of the submeshes' coordinate boxes
(`min u + max u + min v + max v`, in hundredths) is **identical** on `tower` (139 submeshes,
25,125 triangles, -4,094.02), `park` (19, 1,568, -799.47), `sol` (44, 40,736, 98.48) and
`square` (68, 3,680, -3,721.34), pinned in both titles' tests. The other six circuits differ
in count (Omega has fewer float-pair submeshes: altima 70 against 89, mall 96 against 110,
bridge 29 against 94, ...): Omega's re-cook spells the rest as half pairs, which are read.

## What `bind_textures` leaves without a picture, by exit

Counted by `oag_mesh::mesh::rcs::psp2::Report::unbound`, summed per circuit by
`omega_transparency_ground_truth.rs` (the existing pass over these archives; `oag-rcs` cannot
reach the binder, so the counts live beside the Omega ones), one `trace` line per material
(`RUST_LOG=oag_mesh::mesh::rcs::psp2=trace`), the breakdown on the circuit's loader line.
An unbound draw samples the shared white texel. Exits: placeholder (`fc01_dummy`), Zone colour,
**names no texture** (no sampler or `.gxt` of its own, a lightmap aside), **names a texture, none
diffuse**, tunnel glass, lighting-only without a colour, archive miss, decode refused.

**Result.** On every 2048 circuit (base, `dlc1`, `dlc2`) and every Omega circuit, the only
draws left unbound are materials that name no texture of their own (`fc05_simplecolouremissive`,
`fc05_colour_lambert`, `fc05_colour_phong`, `fc01_colour_emissive`, `cf_constantcolourglow`,
`dc_metallic_noref`, a lightmap aside), which draw flat by design: the test asserts "names a
texture, none diffuse", archive miss and decode refused are 0. Two causes were ours:

| Cause | Where | Draws, before | after |
| --- | --- | ---: | ---: |
| Truncated path in the Vita texture scan outranked the lighting-only fallback (`fc15_effects_vscroll_water`, `ata/art/.../brick_win emissivea.gxt`) | 2048 `square` | 4 | 0 |
| Micro-tiled BC1 refused (`grass_terrain_bc1.gnf` and the four `grass_patch_*_terrain_bc1.gnf`; `gnf.md`, "BC1 under `TileMode(13)`") | Omega `park` 61, `arena` 42, `square` 32, `tower` 25 | 160 | 0 |

Square's water is four draws at the edge of a frame: of five frames of 2048 Square read before and
after (grid, and the autopilot at 500, 1,000, 1,600 and 2,300 ticks) four are pixel-identical and
one (1,600) differs by a faint global shift, so no frame shows the water as a surface that changed.

The Vita scan took any word that holds an address inside a longer path as a texture; it now
requires a string to start where the pointer says (the PS4 scan already did).

Unresolved draws per circuit (before; after, all by design). 2048: altima 19, arena 9, bridge
30, cathedral 41, mall 29, park 4, sol 27, square 17 then 13, subway 25, tower 22; DLC
Anulpha Pass 10, Metropia 85, Moa Therma 147, Sebenco Climb 6 (28 reversed), Ubermall 91,
Vineta K 38, amphiseum 223, talons 2, tech de ra 2, zone_1 to zone_4 118, 79, 296, 154.
Omega (`track.final`): altima 449, amphiseum 1,032, arena 367 then 325, chenghou 320, mall 174,
metropia 661, moa therma 120, park 395 then 334, sebenco 588, square 362 then 330, subway 289,
talons 4, tower 218 then 193, ubermall 1,004, vineta k 796 (3 of them pictureless glass), the
rest 0. Omega's counts are higher than 2048's on the same circuits because the circuits are
re-cooked into 3 to 14 times the submeshes while the same few colour-only materials stay.

`diffuse_spec_constant` and `fc05_colour_lambert` have since been read and bound
([rcsmaterial.md](rcsmaterial.md), "2048's constant diffuse families"), which lowers the 2048 counts above
(amphiseum 89, talons 0, Ubermall 81, Metropia 67, Anulpha Pass 0, Sebenco Climb 0; base circuits: altima 3, arena 0,
bridge 18, cathedral 36, subway 6).

Open question, not this change's: the other colour-only materials draw the white texel although they
author a colour parameter (`fc05_simplecolouremissive` carries one four-float parameter). A draw
that names no texture is flat on the disc's own terms, but whether its colour is the parameter
or the vertex colour is unmeasured.

### Omega `Uv1` of type 0

The 23 submeshes are in the Omega Zone circuits' `Data/environments/zone_1` to `zone_4`
`track.rcsmodel` (4, 5, 7 and 7); no `.final` model exists for them, so a race loads exactly these
(`zone_2`: 115 submeshes, 84 of them "name no texture"). Their material is
`tracktexture_with_normal`. **No frame I could produce moves**: `zone_2` before against after is
pixel-identical (0 of 2,073,600) on the grid in `single_race` and `zone` mode, and in `zone` mode
with the autopilot at 600 and 1,500 ticks. Not shown, only suspected: the draws that carry these
coordinates sample no diffuse picture (the material names none), so the coordinate is read by
nothing the frame shows. The census pins the reader: one that takes the pair as halves disagrees
with its own declaration on exactly these 23. Lineage, 2048 against Omega: **checked, differs**
(the Vita pair is type `9`, already decoded).

### Lineage of the exit counts (2048 and Omega)

- The exit census itself: **ported**. Both titles are counted by the same `Report::unbound` and
  asserted by the same `only_by_design`, 2048 on base, `dlc1`, `dlc2` and the patch archives, Omega
  on every circuit of the five base archives.
- The string-start check in the Vita texture scan: **checked, differs**. The PS4 scan already
  required a NUL before the string; only the Vita one lacked it.
- Micro-tiled BC1: **checked, differs**. 2048's textures are `.gxt`; none refuses on a 2048 circuit.

## What is not decoded

Named here rather than left to be rediscovered:

- **Section B's object graph**, past the declaration above, the second
  record shape that [closes every GPU pointer the corpus
  names](#a-second-record-shape-closes-every-previously-unpaired-pointer),
  and - since 2026-09-16 - the **node table and mesh objects** that walk
  from the file header down to every one of those records
  ([2048-animation.md](2048-animation.md#the-models-node-table)):
  `psp2::Model::unpaired_pointers` is a real field for a file this reading has
  not yet met, not evidence of a gap left in the 993 it has.
- **`RcsModel_Load`'s actual consumer** - whichever function binds a
  declaration's fields into a GPU vertex-attribute setup at runtime. Not
  located this session or the one that cracked `tangent` (see above); all
  three of `normal`, `Uv1` and `tangent` were settled empirically instead,
  which is why none of `t5`, `t8`'s symbolic SceGxm names are confirmed, only
  recognised by behaviour - and why `tangent`'s own reading stops at
  confidence 76 rather than reaching `normal`'s 96: there is no HD twin to
  check its content against, only internal consistency.
- **The high word of the 64-bit hash** each mesh object carries - the low
  word is `~crc32` of the shape's own full Maya path, on all 1,153 of
  `altima`'s ([2048-animation.md](2048-animation.md#the-models-node-table)) -
  the two unidentified 32-bit words each material header carries, and the
  three words beside the material index at `-0x20`, `-0x10` and `-0x08`. The
  binding itself is read - see the material index section above - but at
  confidence 90, off measurement rather than off the executable.
- **The section tags** at each descriptor's `+0x00` (`0xe35e00df` and
  `0xe9f17935` on `altima`).

A model with **no GPU section at all** is an ordinary state, not a failure: 43
of the 993 declare one section, and `RcsModel_Load` skips the whole second
allocation when its size is zero.

## What it looks like

`just play 2048 --race` draws a **textured** Altima and a textured craft.

- The circuit: 413,358 triangles over 2,800 submeshes, **2,782 of them
  textured**, from 521 of its 527 materials. 18 draws name a `.gxt` that does
  not resolve in the archive or will not decode, and get no texture rather than
  a neighbour's.
- The craft: 7,416 triangles over 16 submeshes, **16 of 16 textured**, from 5
  of its 6 materials - the Feisar livery, its tech panels, its plastics, its
  light strips and its canopy glass, each on the submeshes the file's own
  index names.
- Both lit off the file's own authored normals where a submesh's stride carries
  one - 33,335,682 of 33,335,682 across the corpus - and off computed face
  normals only where it does not, which is not observed on any shipped file.

The screenshot is not kept in the repository: the start straight
with legible grandstand advertising, the overhead gantry banner, panelled road
surface and the craft's own wordmark on its tail.

Still absent from that picture, and unrelated to anything above: the
`.envsettings` sun/fog/bloom blocks do not parse for this title, so the race
draws with a stand-in lighting rig, unfogged and without bloom. (`track.pvs`
was listed here as "not this project's HD PVS layout, so every chunk draws":
it is that layout's little-endian dialect and it is read and culls since
2026-09-30 - [hd-pvs.md](hd-pvs.md), "The 2048 lineage's dialect". Four of the
Vita's DLC1 `track_reversed.pvs` files do not belong to their model and are
refused; the rest agree.)
