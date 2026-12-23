# `.gxp` - SceGxm shader programs (Wipeout 2048)

Status: **container understood; instruction stream classified and, for 21 of
its 23 used classes, listed** (2026-10-27). Wipeout 2048, PS Vita.

Every shader program the game runs is a `GXP\0` container, and there is no
`.gxp` file on the disc: they are embedded, in the executable and inside
`.rcsmaterial` files. **97,899 of 97,899 of them decode** - header, code
extents, the literal/uniform/container tables, and the parameter table with
its **names** - swept across both eboots and all three `.psarc` packages,
22,056 files. The GPU bytecode inside is classified word by word and listed
operand by operand for **97,799 of the 97,899 programs** (the other 100 hold a
load/store or an 8-bit packed multiply that is refused by name); see
[The instruction stream](#the-instruction-stream).

Two readings are stacked here and they agree:

- **First read 2026-08-30**, to answer one question - what the Zone colour
  grade does to the picture. It read the parameter tables of the base build's
  111 embedded programs off Vita3K's documented `SceGxmProgram`, and found the
  Zone composite. That work is [below](#the-composite-family-and-the-zone-one),
  unchanged.
- **2026-09-02**, the corpus decoder: every field re-derived from the bytes by
  corpus-wide survival, a closure argument, a census over the whole disc, and
  a Rust implementation. The two arrived at the same field assignment from
  opposite directions - documentation and arithmetic - which is why the header
  below is at 95 and not at 88.

Read it with [`scripts/vita-gxp.py`](../../scripts/vita-gxp.py), the reference
the Rust ports, the way
[`scripts/ps3-microcode.py`](../../scripts/ps3-microcode.py) is the reference
for [the PS3 half](rcsmaterial.md):

```sh
python3 scripts/vita-gxp.py census data/extracted/vita/PCSF00007/patch-v104/eboot.elf
python3 scripts/vita-gxp.py dump   <psarc>:<entry> 14
python3 scripts/vita-gxp.py grep   <psarc> shadow
```

`oag_rcs::gxp` is the implementation and
`crates/rcs/tests/gxp_ground_truth.rs` is the sweep, `#[ignore]`d because
it needs game content.

## Where they are

| Source | Files carrying one | Programs | Vertex | Fragment | Stray magics |
| --- | ---: | ---: | ---: | ---: | ---: |
| `base/eboot.elf` | 1 | 111 | 47 | 64 | 0 |
| `patch-v104/eboot.elf` | 1 | 67 | 32 | 35 | 0 |
| `base/PSP2/data.psarc` | 693 | 44,536 | 36,413 | 8,123 | 1 |
| `dlc1/PSP2/dlc1.psarc` | 327 | 30,777 | 24,582 | 6,195 | 1 |
| `dlc2/PSP2/dlc2.psarc` | 240 | 22,408 | 17,915 | 4,493 | 1 |
| **total** | **1,262** | **97,899** | **78,989** | **18,910** | **3** |

*(Of 22,056 files opened. The sweep reads every archive entry, not the
`.rcsmaterial` files it would be natural to sample - see
[the trap](#the-trap-this-page-exists-to-record). The three files holding only
a stray magic are not counted as carrying one.)*

**There are no `.gxp` entries in `data.psarc`** - checked against the whole
18,430-entry directory, whose census carries `.gxt`, `.at9`, `.vex`,
`.rcsmodel` and twenty other extensions but no shader files. The `.xfx` files
that look like a candidate by name are ship engine audio. They are found by
scanning for the magic instead, which is what the two shapes they ship in
require:

- **In an executable**, runs of back-to-back programs in the `.data` segment,
  each padded to a 4-byte boundary - three such runs in the patch build, the
  first at file offset `0x52628c`; the base build's run starts at `0x515f70`.
  **64 of the 66 gaps between consecutive programs are exactly
  `align4(size)`**, and the two that are not are the run boundaries, where
  unrelated `.data` sits between. That is the container-array closure: each
  program's own declared size predicts where the next one starts, 64 times
  running.
- **In a `.rcsmaterial`**, likewise back to back - `cf_alpha4glow.rcsmaterial`
  holds 86 - which is the same arrangement the PS3's `SHO` blocks have inside
  the same file type.

**The two builds embed different numbers of programs against the same names.**
The base executable holds 111 and the v1.04 patch holds 67, while both carry
the same 67 `_vp`/`_fp` shader-name strings. The natural reading is that the
patch stripped variants nothing registers, but that is a reading; what matters
here is that **sweeping one build would have made whichever it was look like
the number**, so the ground-truth test sweeps both.

**The three stray magics are not programs.** `GXP\0` is four bytes and a
1.7 GiB corpus contains it by accident; all three sit inside `.probes` files
and declare a "size" that runs past the file holding them. They are reported
as rejected magics rather than as failed decodes, so a real regression cannot
hide inside a known false positive. Confidence: **95**.

## The header, and the parameter table

Little-endian throughout, like the rest of this title's package and unlike
[`.rcsmaterial`](rcsmaterial.md)'s big-endian PS3 microcode.

The layout is the vitasdk/Vita3K-documented `SceGxmProgram`
([Vita3K's `gxm/types.h`](https://github.com/Vita3K/Vita3K), the community
reverse-engineering of Sony's format). **Every field below was also
independently re-derived from the bytes** by the sweep in
[the closure argument](#the-closure-argument) - the same double standard
[`gxt.md`](gxt.md) holds its own header to.

| Offset | Type | Field | Confidence |
| --- | --- | --- | ---: |
| `+0x00` | `u32` | magic `GXP\0` | 100 |
| `+0x04` | `u8` | major version - `1` on all 97,899 | 90 |
| `+0x05` | `u8` | minor version - `4` on all 97,899 | 90 |
| `+0x06` | `u16` | toolchain version - `0x0165` on all 97,899 | 60 |
| `+0x08` | `u32` | size, the whole program | 100 |
| `+0x0c` | `u32` | binary guid | 60 |
| `+0x10` | `u32` | source guid | 60 |
| `+0x14` | `u32` | `program_flags`; **bit 0 set = fragment** | 90 |
| `+0x24` | `u32` | parameter count | 100 |
| `+0x28` | `u32` | parameter table offset, self-relative | 100 |
| `+0x2c` | `u32` | input block offset, self-relative (read on fragment programs: [the input records](#which-pa-register-holds-which-sampler-the-fragment-input-records-2026-11-18-w2048-fc07)) | 75 |
| `+0x30` | `u16` | primary register count, the `pa` words a program reads | 70 |
| `+0x3c` | `u32` | primary instruction count | 95 |
| `+0x40` | `u32` | primary code offset, self-relative | 95 |
| `+0x44` | `u32` | secondary instruction count | 95 |
| `+0x48` | `u32` | secondary code offset, self-relative | 95 |
| `+0x4c` | `u32` | secondary code end, self-relative | 95 |
| `+0x58` | `u32` | uniform-image length, in 4-byte words | 85 |
| `+0x70` | `u32` | literal count | 85 |
| `+0x74` | `u32` | literal table offset, self-relative | 95 |
| `+0x78` | `u32` | count of the 8-byte records at `+0x7c` | 70 |
| `+0x7c` | `u32` | that table's offset, self-relative | 85 |
| `+0x80` | `u32` | count of the 4-byte records at `+0x84` | 75 |
| `+0x84` | `u32` | that table's offset, self-relative | 85 |
| `+0x88` | `u32` | count of the records at `+0x8c` - zero on all 97,899 | 50 |
| `+0x8c` | `u32` | that table's offset, self-relative | 85 |
| `+0x90` | `u32` | container count | 80 |
| `+0x94` | `u32` | container table offset, self-relative | 85 |

and each 16-byte `SceGxmProgramParameter`:

| Offset | Type | Field | Confidence |
| --- | --- | --- | ---: |
| `+0x00` | `i32` | `name_offset`, **self-relative to the parameter struct**; `0` means unnamed | 95 |
| `+0x04` | `u8` | `category:4`, `type:4` - low nibble first | 90 / 85 |
| `+0x05` | `u8` | `component_count:4`, `container_index:4` | 90 / 80 |
| `+0x08` | `u32` | `array_size` - `1` for a scalar or vector, `4` for a `float4x4` | 85 |
| `+0x0c` | `u32` | `resource_index` - register, or texture unit for a sampler | 85 |

**A "self-relative" offset is the field's own position plus its value**, not
an offset from the start of the program. That is not a stylistic detail: read
as absolute, none of the tables land anywhere and the closure below fails on
every program.

Every other header word is **left unread**, per
[the confidence rubric](../reverse-engineering/confidence-rubric.md) - below 50
nothing gets a name. `+0x38`, `+0x5c`, `+0x64`, `+0x68`, `+0x98` and `+0xa8`
all carry non-constant values and none of them survived a sweep for a meaning
(`+0x2c` and the low half of `+0x30` did, 2026-11-18, above).

### Category and type, checked against the names they carry

`category` is `ATTRIBUTE, UNIFORM, SAMPLER, AUX_SURFACE, UNIFORM_BUFFER`;
`type` is `F32, F16, C10, U32, S32, U16, S16, U8, S8, AGGREGATE`. Four
category values and three type values occur, over 1,167,316 parameters:

| `category` | `type` | Count | Examples |
| ---: | ---: | ---: | --- |
| 0 `ATTRIBUTE` | 0 `F32` | 292,835 | `position`, `normal`, `uv1`, `lightmapUV` |
| 1 `UNIFORM` | 0 `F32` | 489,361 | `viewProj`, `fogColour`, `eyePositionWorldSpace` |
| 1 `UNIFORM` | 1 `F16` | 341,049 | `offset0`..`offset3`, `bloomFactor` |
| 2 `SAMPLER` | 0 `F32` | 43,999 | `lightmap`, `DiffuseMap`, `occlusionMap`, `shadowMap` |
| 4 `UNIFORM_BUFFER` | 9 `AGGREGATE` | 72 | unnamed, every one |

Three things make this a check rather than a transcription of the enum.

- The names are in the file and `position` is not a sampler, which pins
  `category` directly.
- **`type == 9` occurs on exactly the 72 `UNIFORM_BUFFER` parameters and
  nowhere else.** `AGGREGATE` is index 9 of the documented enum and a uniform
  buffer is exactly what an aggregate parameter is, so two independent facts
  land on each other.
- **A `type == 1` parameter occupies exactly half the registers a `type == 0`
  one of the same width does**, which is what half precision means and is not
  something the enum's ordering could have produced. Measured on the
  `resource_index` gap between adjacent uniforms in the same program:

  | `type` | components | array | next register | pairs |
  | ---: | ---: | ---: | ---: | ---: |
  | 0 `F32` | 3 | 1 | **+4** | 32,505 |
  | 0 `F32` | 4 | 1 | **+4** | 99,435 |
  | 0 `F32` | 4 | 4 | **+16** | 55,985 |
  | 1 `F16` | 3 | 1 | **+2** | 102,412 |
  | 1 `F16` | 4 | 1 | **+2** | 36,289 |
  | 1 `F16` | 3 | 6 | **+12** | 232 |

  A `float3` or `float4` takes a whole four-slot register; a half3 or half4
  takes two, and an array scales linearly from there.

Confidence: **90** for `category`, **85** for `type`.

`component_count` takes 0-4, which is what a component count can be, and is 0
on precisely the aggregates.

**A zero name offset is *no name*, not a name at position zero.** Read as an
offset it points back at the parameter's own entry and the name region stops
closing - which is what the 72 aggregate entries look like when it is read
wrong. A skinned material's 6,144-element palette buffer is the case in hand,
unnamed while the `skinPalette` uniform that indexes it is named right above
it. Confidence: **85**.

## The closure argument

Nothing in the tables above rests only on the published structure. Each field
is the **only** assignment that survived the whole corpus, and the test that
did the separating is arithmetic that cannot come out even unless the reading
is right.

### Step 1: which word is the parameter count

Sweeping every 4-byte-aligned header word for a pair `(count, offset)` under
which the parameter table lands inside the program and every entry's name
resolves to a NUL-terminated ASCII string leaves **three** survivors:
`(+0x20, +0x28)`, `(+0x20, +0x2c)` and `(+0x24, +0x28)`.

Two of the three are **vacuous**: `+0x20` is zero, and zero parameters fit
anywhere. Adding one requirement - **the last parameter name's NUL is the
program's last byte** - decides it 3,540 to 0. `(+0x24, +0x28)` closes on
every program that declares a parameter; the other two close on none.

That is also what fixes the parameter stride at 16 and the name offsets as
self-relative: a stride of 12 or 20, or an absolute name offset, does not land
the last NUL on the size field's own value 3,540 times. Confidence: **95**.

### Step 2: the six tables tile the space exactly

Between the primary code's end and the parameter table sit six spans, each
declared by a `(count, offset)` pair or derived from one:

```text
literals            8 bytes per record,  count at +0x70, offset at +0x74
uniform image       4 bytes per word,    count at +0x58, immediately after
table at +0x7c      8 bytes per record,  count at +0x78
table at +0x84      4 bytes per record,  count at +0x80
table at +0x8c      empty on all 97,899, count at +0x88
containers          8 bytes per record,  count at +0x90, offset at +0x94
```

They **tile that space with no gap and no overlap on all 97,899 programs**.
That is one check on six strides at once: one wrong stride shifts every table
after it and the chain stops meeting the parameter table.

**Their order is not fixed and is not assumed.** The table at `+0x7c` follows
the containers on the 72 skinned programs that have one
(`fc06_lambert_simple_bonecount2.rcsmaterial`, three circuits) and sits empty
at the parameter table on the other 97,827. The check sorts the six by start
rather than hard-coding a layout - which is how those 72 stopped being
"failures" and became the evidence for `+0x78`. Confidence: **85**.

### Step 3: `+0x74` states the primary program's end a second time

`0x74 + u32@0x74` equals `primary_offset + 8 * primary_instruction_count` on
**all 97,899 programs**. Two independent statements of the same address agree
every time, and that is what fixes the **USSE instruction width at 8 bytes**
without decoding a single instruction: at 4 or 16 the two disagree
immediately. The same shape holds for the secondary program, whose `+0x4c`
end field equals `offset + 8 * count` on all 97,899. Confidence: **90**.

### What is left over

`primary_offset - secondary_end` is **4 on 97,144 programs and 8 on the other
755, and never zero** - alignment padding between the last code block and the
primary program, 394,616 bytes over the corpus. It is reported rather than
enforced: a third width would be a fact about the container worth learning,
not a decode failure.

### The fragment bit

Bit 0 of `+0x14` is the whole of the vertex/fragment test, and the evidence
for it is one check, not two:

- **Within a program.** A vertex program declares vertex inputs and a fragment
  program cannot. Every program with the bit clear declares at least one
  `ATTRIBUTE` parameter and every program with it set declares none -
  **97,899 of 97,899, no exceptions.** Confidence: **90**.
- **A count that agrees, and does not generalise.** In the patch build the bit
  splits its 67 programs 32 / 35, and that executable's string table holds 32
  `_vp` and 35 `_fp` names. That looks like a second, independent
  confirmation - and the base build refuses it: 111 programs, 47 / 64, against
  the same 67 names. So the container-to-name correspondence is **not
  structural** and the count match is suggestive at **40**. It is recorded
  because it is true, and explicitly *not* the reason the bit is believed.

## The trap this page exists to record

**`+0x20` is zero on all 44,603 programs in one eboot and `data.psarc`, and is
not zero.** Sweeping `dlc1.psarc` and `dlc2.psarc` as well turns up 24
programs carrying `1` or `0x112` there. A first pass named it `always_zero`
and enforced it, which is a check that passes on two thirds of the corpus and
fails on the rest for no reason a reader could act on.

It stays **unread**. The general lesson, and the reason
`scripts/vita-gxp.py census` walks every entry of every archive and both
eboots rather than the `.rcsmaterial` files it would be natural to sample:
*a field that is constant over a sample is not a constant.* The 111-against-67
split between the two builds is the same lesson at file scale.

## The instruction stream

2026-10-27, lane `gxp-usse-decoder`. The stream is PowerVR SGX543 USSE code,
one 64-bit little-endian word per instruction, in two blocks per program: the
**primary** program (per vertex or per pixel) and the **secondary** program
(per draw call, run before it, writing the uniform registers). Its extent has
been exact since the container work; its **content** is now read.

```sh
python3 scripts/vita-usse.py disasm <eboot.elf|psarc[:entry]> <program index>
python3 scripts/vita-usse.py census <source> [...]
```

`oag_rcs::gxp::usse` (`crates/rcs/src/gxp/usse.rs`) is the Rust half: it names
the class of a word and says whether the listing reads its operands. The
listing itself is Python (`scripts/vita-usse.py`), the way
`scripts/ps3-microcode.py` is the reference for the PS3 half: nothing at
runtime consumes operands yet, and the census needs only classes. Operand
decode belongs in Rust when a renderer needs a shader's arithmetic.

### Classes (confidence 90)

A word's class is the first of **35 ordered layouts** whose fixed bits it
carries (the short-opcode classes are prefixes of the long ones, so order
matters). Every layout is 64 characters: fixed bits and named fields. Names
and listing syntax are ours.

**Census** (`crates/rcs/tests/gxp_ground_truth.rs`, over the same 97,899
programs and 22,056 files as the container; **5,883,746 words** in both
blocks, every one matching a layout; the 178 eboot programs - 111 base, 67
patch - included, and the Rust and Python censuses agree on every count):

| Class | Words | What it is | Listed |
| --- | ---: | --- | --- |
| `nmad32` + `nmad16` | 648,251 + 1,529,291 | vector add, multiply, min, max, fract, dot, derivative (f32 / f16) | yes |
| `pck` | 1,004,731 | pack / unpack between f32, f16, 8 and 16-bit integers, c10 | yes |
| `comp` | 706,227 | reciprocal, reciprocal square root, log2, exp2 | yes |
| `mad` | 705,429 | 3- and 4-vector multiply-add through the internal registers | yes |
| `mad2` | 532,342 | multiply-add, three sources (f32 / f16) | yes |
| `mov` | 302,346 | move, conditional move | yes |
| `bw` | 128,062 | and, or, xor, shifts, rotate (also the immediate load) | yes |
| `phase` | 98,654 | phase boundary (texture / feedback scheduling) | yes |
| `spec` | 90,417 | special marker | yes |
| `dp` | 61,957 | 3- and 4-component dot product | yes |
| `nop` | 47,565 | no-op | yes |
| `slsi` | 13,174 | sets the repeat increments of the next instructions | yes |
| `smp` | 11,762 | texture sample | yes |
| `tst` | 2,305 | test (sets a predicate) | yes, **sign / zero / combine fields raw** |
| `kill` | 753 | discard pixel | yes |
| `ldst` | 288 | load / store | **refused by name** |
| `imad32` | 144 | 16 x 16 to 32-bit integer multiply-add | yes |
| `sop2m` | 28 | two-source op with a mask | **refused by name** |
| `imad16` | 13 | 16-bit integer multiply-add | yes |
| `branch` | 3 | branch | yes, **raw offset** |
| `imad32x2` | 2 | 32-bit integer multiply-add | yes |
| `depthf` | 2 | depth feedback | yes |

Twelve of the 35 layouts never occur (`dual`, `sop2`, `sop3`, `imad8`,
`imad8x2`, `tstmsk`, `sbo`, `limm` and the four illegal opcodes); the test pins
that, so a corpus that grows one fails by name. **Zero words are unclassified**
(`seen.unclassified == 0`). Operands are listed for 5,883,430 of the
5,883,746 words (99.995%); 316 words in 100 programs are `ldst` or `sop2m` and
are refused by name. **The 178 eboot programs are listed in full**
(`census` on the two executables: 178 of 178; the brief's 111 + 67). The
`rcsmaterial` corpus is listed for 97,621 of 97,721 programs.

The earlier sweep on this page (323,937 programs, 17,377,433 primary words)
used a different source set, base and patch archives counted separately;
the numbers above are the 97,899 of the container census.

### How the layouts were established, and what they were checked against

The field maps and the operand semantics were taken from a reading of Vita3K's
USSE translator (GPL-2.0-or-later: read for facts about the hardware's
encodings; the tables here are re-expressed as masks, values and `(name,
lowest bit, width)` field lists under our own names, the listing code and its
syntax are handwritten, and mnemonics are ours) and from public SGX documentation. The
listing is then **checked against the emulator's own disassembly logs**:
a scratch harness (not landed, since it has to parse that emulator's own text) decodes every
distinct line of 589 `.dsm` logs (4,765 (word, text) lines, written by Vita3K runs of 2048's menus and
races; 552 programs have both log and container) and compares mnemonic and
operands:

| Class | Lines agreeing | Differing |
| --- | ---: | --- |
| `nmad` | 2,215 | 0 |
| `mad2` | 908 | 0 |
| `pck` | 557 | 5 (repeat steps) |
| `mov` | 282 | 29 (repeat steps) |
| `comp` | 249 | 0 |
| `mad` | 205 | 0 |
| `bw` | 115 | 13 (repeat steps) |
| `smp` | 96 | 6 (the log prints the lod operand as `INVALID`) |
| `dp`, `imad16`, `slsi`, `tst`, `kill`, `depthf`, `phase`, `spec`, `nop` | 33, 6, 19, 14, 4, 1, 2, 4, 2 | 0 |

Every non-repeating line of every sampled class agrees; the remaining
differences are the log printing one line per repeat step with register
numbers stepped (that is how the repeat count was confirmed: a program whose log is longer
than its block differs by repeated words). `slsi`, `kill`, `tst` and `spec` are compared on decode success
and mnemonic only, and **`imad32`, `imad32x2`, the integer forms of `tst`, and
`branch` have no log line to check against** (and the never-occurring `limm` is not listed at all) (confidence 60 on those operands,
90 on the others). Classes `ldst` and `sop2m` are the open part.

**Register naming and the constant bank (confidence 85).** `pa` primary
attributes (vertex inputs, or iterated varyings / sampled texels in a pixel
program), `sa` secondary attributes (uniforms and the sampler descriptors),
`r` temporaries, `o` outputs, `i` the internal registers, `c` a hardware
constant ROM (`c0.x` = 0, `c15.y` in f16 = 1.0). Vectors of f16 occupy
register *pairs*, so `pa2.xyzw` in f16 is words `pa2` and `pa3`; the number
printed is the 32-bit word. A uniform's `resource` field in the parameter
table **is its `sa` register**: on the composite program (blob #77) the
parameters read `bloomFactor` 0, `accumFactor` 2, `screenTintColour` 4,
`zoneEdgeColour` 6, and the code uses `sa6.xyzw` as a colour multiplier of the
edge strength and `sa4.xyzw` as the closing add.

**The literal record resolved (confidence 75; was 45).** An 8-byte record is
`(u32 word index, u32 value bits)`: the word is placed in the secondary
attribute file at that index within its container, and the value is read as
`f32` or as a pair of `f16` by whichever instruction uses it. On Canvas3D's
vertex program the records (indices 8 to 15) are `0`, `5.0`, `2.0`, `4.0`,
`1.0`, `3.0`, `1/6` as two f16 and `6.0`, which the code uses as the
permutation `v * 6 + {3, 1, 4, 2, 5, 0}` and an f16 `1/6` weight; on its
fragment program, `(1.0, 0.0)` and `0.005` as two f16. That is the 8-byte
record the container work found, and it is why the vertex program's constants
read as nonsense under a per-program-type f32 or f16 rule.

### The cross-checks (acceptance 4)

- **Blob #77 (`zoneEdgeColour`, base eboot, `wo_composite`)** lists as a
  three-tap edge detector: two differences of three `mainTex` taps, absolute
  values summed (`abs(a - b) + abs(a - c)`), dotted with a constant vector
  (from the constant ROM), scaled by `sa6` (`zoneEdgeColour`) plus a bias, clamped
  to `[0, 1]`, and blended; `screenTintColour` (`sa4`) is a final add. That
  agrees with the page's earlier reading that `zoneEdgeColour` is the Zone
  grade's own colour and `screenTintColour` is not.
- **`fc01_dummy`'s fragment program** (see
  [`2048-material-params.md`](2048-material-params.md)) lists as
  `sa2 = -fogColour + 0` in the secondary program and
  `out = pa0.x * sa2 + sa0 = fogColour * (1 - pa0.x)`, then alpha 1.0.
  **That corrects the 2026-10-19 reading** ("clamps the negated `fogColour`
  at zero, so the pixel is `fogColour` whatever the interpolant holds"): the
  op is an add (`op2 = 1`, which the oracle confirms as an add on 2,215 other
  words), not a max (`op2 = 6`). The interpolant is the vertex program's
  exponential-squared fog visibility: `o4.x = min(sa36.x, exp2(-(sa32.w *
  z)^2 * sa36.z))` with `z` the view depth (clip `w`), 1 near and 0 far. So the road is **black near and
  `fogColour` far**, not flat `fogColour`. Confidence 85 on the arithmetic
  (the operand decode agrees with the oracle), 60 on the interpretation of the
  vertex output as a fog visibility. No renderer is changed here; the owner of
  the 2048 material path should re-read what `psp2::FOG_FLAT` draws.

### Canvas3D's lattice shaders

Decoded and explained on
[`canvas3d-lattice.md`](../ghidra/functions/vita-2048-eu-v104/canvas3d-lattice.md).

### Omega cross-check

**Checked, differs.** Omega's programs are PS4 GCN (`.sb`), not USSE; none of
this decoder applies. Its eboot carries `Canvas3D_vp`/`Canvas3D_fp` as the
lattice page records, so the GCN half of the same law is the open work on
that title. 2048's DLC and Omega's re-shipped `.rcsmaterial` programs differ
only in this instruction set, so a law read here (the fog visibility above) is
checked against Omega's own program, never assumed.

### The Detonator mine's visualiser program (2026-11-25)

`electricity.rcsmaterial`'s fragment programs are read by `oag_rcs::gxp::electricity`, the narrow decode
[`texcoord_flip`](../../crates/rcs/src/gxp/texcoord_flip.rs) set the pattern for: `smp`, `mad2` (`f32`) and `nmad`
operands by their bits. Two facts it rests on, both new here:

- **Prefetched texels.** A fragment input record with a fetch nibble other than `0xf` is a texel of the record's
  sampler at that interpolant, written into the `pa` file before the program runs; it has no `smp` word. The
  visualiser's two bass and treble taps are fetched that way, so its code holds three `smp` words for five taps.
- **Container 19 and the dependent-sampler table.** Container 19 (present on every program swept) is the `sa` area the
  literal records and the dependent samplers are relative to: `sa = base + index`. The table at `+0x84` holds four
  records per dependently sampled sampler, `resource * 4 + k` in the low half and the `sa` offset in the high half
  (2,577 of 2,577 fragment programs of `data.psarc`'s materials that carry it: every record names a declared sampler,
  and every `smp`'s sampler word is one the table lists). Confidence 80.

The law and its listing are on
[detonator-mine-draw.md](../ghidra/functions/ps3-hdfury-eu/detonator-mine-draw.md) ("The visualiser, wired", the 2048
line).

### The Detonator cannon bolt's program (2026-11-25)

`oag_rcs::gxp::cannon_bolt` reads it with the same operand and header-table reading as the visualiser's
(`crates/rcs/src/gxp/operands.rs`). The law, the colour tap's square and the census are on
[hd-unlit-programs.md](../rendering/hd-unlit-programs.md#the-detonator-cannon-bolt-on-2048-and-omega-2026-11-25-det-cannon-bolt-2048-omega).

### What is still unread

- `ldst` (288 words) and `sop2m` (28): refused by name, in 100 programs.
- `tst`'s sign, zero and combine fields are kept raw; `branch`'s offset unit.
- The unread header words and the per-program name binding on this page's
  earlier lists are unchanged.
- The `smp` `lod` and `fconv` fields are listed raw (`lod2` is the only mode
  the sampled programs use with a lod register); the gather and info modes
  never occur in the corpus.

### History: the opcode field was located first (2026-09-04)

What follows is the earlier derivation and its trap, kept because the trap
generalises. It is **superseded** where it says nothing is named.

### The opcode field is located, corpus-wide - nothing is named yet

`scripts/vita-gxp.py opcodes` (2026-09-04) sweeps every instruction word in
both regions' full corpus - both eboots, `data.psarc`/`data1.psarc`/
`data2.psarc`, `dlc1.psarc`, `dlc2.psarc` - 323,937 programs,
17,377,433 primary and 1,975,822 secondary instructions, each a 64-bit
little-endian word, bit-indexed by the word's own bit position (`bit 0` is
the LSB of the unpacked `u64`, not a position from any external ISA
reference). The base and patch archives are counted separately and likely
repeat much of the same shipped material, so the instruction *counts* below
overweight whatever both builds carry, but the *ratios* the findings rest on
are not sensitive to that. Two findings, both derived from the bytes here and
checked afterward against Vita3K's own USSE decoder as an **oracle, not a
source** - see the license note below:

- **Primary op1 is a variable-width prefix, not one fixed field width.** At
  5 bits, primary code resolves into 9 dominant values covering 99.7% of
  instructions. Widening to 6 bits leaves 8 of those 9 unchanged - each
  one's dominant 6-bit child still holds over 99.9% of it - but the largest,
  `00000` (1,750,703 instructions, 10.1% of the corpus), is not one opcode
  at 5 bits: it splits roughly 2:1 into `000001`/`000000` at bit 6, and
  several of the resulting groups keep splitting through at least 8 bits,
  never closing the clean way the other 8 groups do by 6-7 bits. **A first
  pass here read "9 of 9 groups cover 99.7%+ regardless of width" as a knee
  at 5 bits and was wrong** - the statistic it used (top-9 coverage) is
  monotone by construction across widths and can't show a split; following
  each dominant group to its own children is what catches one, the same
  "check the claim against the population it was read from" trap this
  project keeps re-finding elsewhere in its own reverse-engineering work.
  Secondary
  code shows the same shape at smaller scale: 8 of 9 dominant 5-bit groups
  are stable by 6 bits, and the ninth, `11111` (155,211 instructions, 7.9%
  of secondary code), splits roughly 86/14 at bit 6 before settling.
- **Secondary code's last instruction always sets bit 50, and by both of the
  two tests that can find an end bit - surviving a check for the vacuous
  case too.** All 247,049 non-empty secondary blocks have bit 50 set on the
  final instruction (the *sufficiency* test - it never fails to mark the
  end). Of the 227,944 programs where bit 50 fires on exactly one
  instruction, that one is the last on all 227,944 (the *discrimination*
  test - when it fires once, it is never early) - and restricting that test
  to the 230,422 blocks with **two or more** instructions, excluding the
  16,627 single-instruction ones where "fires once" and "fires on the last"
  are the same statement by construction, still gives 211,317 of 211,317,
  100%. The remaining 19,105 also set it on an earlier instruction, so it is
  not exclusively an end marker, but it never misses the end. Confidence
  **80**: an exact, corpus-wide closure by two independent tests that
  survives the vacuous-case check, but a located flag rather than a decoded
  meaning.
- **Primary code has no equally clean end bit, by either test.** The best
  discrimination candidate, bit 56, lands on the last instruction on 92.3%
  of the programs where it fires exactly once (261,370 of 283,088); the best
  sufficiency candidate, bit 31, covers 99.6% of programs but is usually also
  set on earlier instructions, reading more like a commonly-true field than
  a marker. No primary bit clears both bars the way secondary's bit 50 does -
  consistent with primary op1's own variable width above: an end flag whose
  bit position moves with the instruction format cannot show up as one clean
  bit across every format at once.

**Naming an opcode was not attempted then (superseded 2026-10-27), and the oracle rule
changed (2026-10-19).** The two findings above were derived from the bytes
and checked afterward against Vita3K's USSE decoder. Approval has since been
given for reading Vita3K's frames, its behaviour, the `.dsm` shader logs it
writes and its source code as evidence. Everything that lands here is
handwritten: no opcode tables, bit-field names, mnemonics or code are pasted,
ported line by line or translated, and the `.dsm` files stay under
`data/scratch`, never tracked (Vita3K is GPL-2.0-or-later, and
[ADR-0024](../architecture/adr/0024-in-process-codecs-and-ffmpeg-as-a-last-resort.md)
still bars a strong copyleft from this project's sources). Each finding names
where it came from: the bytes, a frame, or a `.dsm`. First use:
`fc01_dummy`'s fragment program, read from the bytes and from the `.dsm`
logs of neighbouring programs, in
[2048-material-params.md](2048-material-params.md).

Two smaller things are also left unread on purpose:

- **The literal record's interpretation (resolved above, 2026-10-27).** An 8-byte record reads as
  `(u32 index, 4 raw bytes)` with the bytes being `f32` in vertex programs and
  a pair of `f16` in fragment ones, on three records read by hand.
  Confidence: **45**, so the tool exposes a count and a span and no values.
  `0x3dc6` (log2 e) and `0x3c00` (1.0) sitting next to a fog term in
  `cf_alpha4glow` is the suggestive case.
- **Which of an executable's programs carries which `_vp`/`_fp` name.** The
  ordinal correspondence is at 40 and nothing is named on it; the reasoning is
  in the handover thread on 2048's GXP containers (`just threads --category tooling`).

## Which sampler carries the colour (2026-10-19, `normal-maps-as-colour`)

**No instruction is read for this.** A `.rcsmaterial` holds a fragment program per
permutation of one shader source, and the compiler declares a sampler only in a permutation
that reads it. The smallest permutation declares `constantAmbientColour` and `fogColour` and
no `liveLighting*` uniform: the surface with the lights off. Over `data.psarc`'s 204 material
families that have both that permutation and a lit one, **eight families' ambient-only program
declares no sampler at all while their lit ones do**: `constantdiffuse_specular_normal` and
`New` (`Texture1`, `norm`), `ds_booth_glass` (`Texture1`), `fc15`/`fc17_effects_vscroll_water`
(`NormalMap`), `dc_seawater`, `dc_seawater_cheap` and `reflectplane_dc_seawater`
(`DiffuseTexture`, `DiffuseTexture1`). Their colour is the one other uniform that program
declares (`Constant1`, `ColourConstant`, `Watercolour`); the texture is a lighting lookup.
Confidence 80: the rule is structural, and it agrees on the one family HD's traced program
settles (`constantdiffuse_specular_normal`: `Texture1` only through a `2c - 1` unpack into
the light dots, `rcsmaterial.md`).

**The rule never looks at a name, and the names agree with it.** Every sampler it calls
lighting-only over the whole package (`psp2_sampler_use_ground_truth` pins the list): `Norm`,
`Normal`, `NormalMap`, `NormalAndSpecular`, `NormalMapTexture`, `NormalTexture`, `Normal_Map`,
`NormalAlphaMap`, `Spec`, `SpecularTexture`, `Specular_Texture`, `norm`, plus `Texture1/2/4`,
`screenSpaceRefractionTex` and the seawaters' `DiffuseTexture`/`DiffuseTexture1`. The last
two are the check that it is the programs and not the author's names that decide: the
seawater shaders call their wave normal map `DiffuseTexture` (`dc_waternormalmap`), and the
rule refuses it where a name rule (`Material::diffuse_texture`'s `DIFFUSE_SAMPLER_NAMES`)
bound it. Engine samplers (`lightmap`, `occlusionMap`, `shadowMap`, the reflection
captures) are lit-only by construction and left out.

**Only these eight are acted on.** The build refuses a sampler and draws the constant only where
`SamplerUse::colourless` holds (no material sampler in the ambient-only permutation). Many other
families carry an extra lit-only sampler beside a picture they do sample (`NormalMap`,
`Specular_Texture`, `NormalTexture` and so on, with colour uniforms that are not colours such as
`time` or `Bloom`): recorded here, **not wired**. The state word of `ds_booth_glass` (2048 and Omega) and Omega's
`reflectplane_dc_seawater` is `124`, mode 0, opaque, so the constant's alpha turns no see-through
draw opaque there; the other 2048 water files' words were not read.

**A permutation that does sample in the ambient-only case is a colour or a mask, not a
lookup, and the rule leaves it alone**: `m_diffuse_normal_constantspecular` declares
`Texture1` (`Norm` on `New`) there, and the Altima water edge declares `NormalMap` there
(beside an `Opacity` uniform). The water edge stays open; the first family is **closed
2026-10-31** (its colour is `Constant1` times the map's alpha, read and wired below).

**Omega: checked, applies, inherited** (`rcsmaterial.md`): its programs are PS4 and unread;
three of these families carry 2048's instance record exactly and take the answer.

**`m_diffuse_normal_constantspecular`, second pass (2026-10-20, `normal-maps-2`): still
open, with what was learned.** Read from the bytes plus the dictionary of 64-bit words
labelled by every `.dsm` Vita3K had written (a `.dsm` file name is the SHA-256 of the whole
GXP container):

- The family's ambient-only fragment program (#1 on Moa Therma, Anulpha, Vineta K; `NEW`
  on Chenghou is #1 with `Norm`) is four primary words: `PHAS`, two unlabelled
  `VF16MAD2`-shaped words, and the output scale. Compared with the five-word ambient
  programs of sibling families, its second word has the fog-mix shape (`pa2.xxxx` factor,
  `fogColour` as `sa4`) and its first word reads `pa0.wwww`, the sampled texel's alpha.
  So the sample's **alpha** reaches the colour, not an rgb picture; what it multiplies is
  not decoded (confidence 40). It is not classified. **Superseded 2026-10-31**: decoded
  below, the alpha multiplies `Constant1 * constantAmbientColour` (confidence 88).
- The texture is `ds_pipe_nc.gxt` (Vineta K, Moa Therma, Anulpha, Chenghou). The suffixes
  on the start-line set read `_cs` colour+spec, `_ne` normal+emissive, `_ns` normal+spec,
  `_nc` normal+constant; the texels read as a tangent-space normal map
  (`track_albedo::is_normal_map`). Name agreement only, not a program reading.
- On Vineta K the three draws (materials 550, 553, 554 of `track.rcsmodel`, state word 124)
  sit at (11, 37, -107), radius about 27, 28 units ahead of grid slot 1: the start line's
  chain strip, beside `ds_sfline_trench`, `ds_sfblend_ns` and `ds_sf_cs/ne`.
- **Vita3K compiled none of this family's fragment programs** over two laps of Vineta K
  from the grid (358 `.dsm` logs; the word-level search finds only the shared `lightmap`
  program #10), while `diffuse_normal_specular*` and the seawater programs of the same
  circuit did compile. Either the original does not draw these three draws in a race, or
  the log misses them; one race is not enough to say which. Ours draws a dark chain band
  across the road there; the original frames at the grid and at lap 2's line show plain
  road.

To close it: a Vita3K race on a circuit whose start line is reachable at a matched pose
(Chenghou's `ds_sf_ne`/trench draws are the largest set), then label words 1 and 2 of #1.
**2026-10-31: the words are labelled by the decoder (below), no race needed for the law.
The Chenghou `ds_sf_ne`/`ds_sfline_trench_ne` draws are not this family**: their material is
`diffuse_normal_specular_emmissivenew` (7 of the 41 slots; closed 2026-11-11, below). Whether the
original draws the pipe strip in a race at all is still the Vita3K question above.

## `m_diffuse_normal_constantspecular` colours by `Texture1`'s alpha (2026-10-31, `2048-normal-maps-re`)

**The law: the ambient-only program's colour is `mix(fogColour, Constant1 *
constantAmbientColour * T.a, v)`, with `T` the `Texture1` (`Norm` on `New`) texel and `v` the
vertex program's fog visibility; `T.rgb` never reaches it. The lit permutation unpacks
`T.rgb` as `2T - 1` into the light dots and multiplies the light sum by `Constant1 * T.a`.**
So the texture is a normal map whose alpha is the grey the constant scales: HD's
`AlphaUse::Product` (`rcsmaterial.md`, "Scenery that is a constant"; `mesh::rcs::skin`'s
`ALPHA_DIFFUSE`), now read on 2048's own programs and on Omega's. **Confidence 88**: an
unambiguous operand listing on two independent compiles of the shader source, on two
instruction sets (USSE, GCN), agreeing term for term and with HD's RSX block; no live run.

**2048, USSE** (`python3 scripts/vita-usse.py disasm
"data/extracted/vita/PCSF00007/base/PSP2/data.psarc:Vineta_K/materials/m_diffuse_normal_constantspecular.rcsmaterial" 1`;
the operand decode is the one checked against Vita3K's logs above, `mad2` 908 of 908 and
`nmad` 2,215 of 2,215 lines agreeing). Program #1 declares `Constant1` at `sa0`,
`constantAmbientColour` at `sa2`, `fogColour` at `sa4` (parameter `resource` = `sa`
register) and the one sampler `Texture1`:

```text
secondary  0  10a44386a0040001  mul.f16 sa0.xyz, sa0.xyz, sa2.xyz        ; Constant1 * ambient
primary    1  0480928ef00c0002  mad.f16 pa0.xyzw, pa0.wwww, sa0.xyzw, -sa4.xyzw   ; T.a * k - fog
           2  04809286b0001002  mad.f16 pa0.xyzw, pa2.xxxx, pa0.xyzw, sa4.xyzw    ; v * (...) + fog
           3  10c117869004000f  mul.f16 pa0.xyzw, pa0.xyz0, c15.yyyy             ; * 1.0, alpha 0
```

`pa0` is the texel (the program's only four-component input; it issues no `smp`, so the
fetch is the non-dependent one) and `pa2.x` the fog visibility (vertex program #0 writes
`o4.xy` = `Uv1` and `o6.x` = `min(sa36.x, exp2(-(sa32.w * z)^2 * sa36.z))`, the shape of the
fog interpolant read for `fc01_dummy` above). That mapping is read off the program's
shape (confidence 80 alone); Omega's listing, where the inputs are named, is what backs it.
The same four words, byte for byte, are #1 of Anulpha Pass, Moa Therma and Chenghou's
`NEW` (where the sampler is `Norm`). The lit program #3 (29 words) unpacks the texel's
rgb with `mad r0 = T * sa18.z - 1` (the `2T - 1` literal) into the tangent frame, and
word 23, `mul pa0.xyz = sa0.xyz * pa2.www`, is `Constant1 * T.a` (`pa2.w` is the texel's
alpha, no instruction before it writes that lane), which multiplies `ambient + N.L *
diffuse` (word 24); specular `pow(N.H, Constant2) * liveLighting0specular` is added unmasked.

**Omega, GCN: ported** (wired with 2048, Omega's ground truth the per-circuit ratchets of
`omega_transparency_ground_truth.rs`; `cargo run -p oag-rcs --example gcn_dump --
data/extracted/ps4/omega-eu/uroot/data01.psarc
Data/environments/01_vineta_k/Materials/M_Diffuse_Normal_ConstantSpecular.rcsmaterial`).
The ambient pixel program (`Shdr @0x3244`, 55 instructions, constants `Constant1`,
`constantAmbientColour`, `fogColour`, `fadeResCoeffs`, one sampler `Texture1Sampler`)
fetches **`image_sample v6, v5, ... dmask:0x8`: the alpha channel alone**, so the rgb cannot
reach the colour. It then computes `C1 * amb * v` per channel, `(C1 * amb * v) * T.a + fog -
fog * v`: the same mix. Every lit pixel program of the file samples `Texture1` with `dmask:0xf`
(the normal). Omega's lit programs were not taken apart further.

**What the 41 and 149 are** (`omega_transparency_ground_truth.rs`, run `--no-capture`, slots
attributed to materials by the `.rcsmaterial` name ahead of each texture path in the model):

| Title | Slots | `ds_pipe_nc` (this family) | Rest |
| --- | ---: | ---: | --- |
| 2048 | 41 | **31** (Vineta K 3 + 4, Moa Therma 4 + 8, Anulpha 4, Chenghou 4 + 4) | 7 `diffuse_normal_specular_emmissivenew` (Chenghou `ds_sf_ne`, `ds_sfline_trench_ne`; closed, 10 to 3), Altima water edge 1, `temp_diffuse` 2 |
| Omega | 149 | **82** (all twelve HD/Fury circuits Omega ships; 82 of the 87 `ds_pipe_nc` references in the models follow this family's name) | `jd_ubermall_gold_n` 16, `rocks_01_normal_alpha` 12, `amb_glass` 8, 12 other files of 1 to 4 |

`ds_pipe_nc`'s alpha is a real grey, not a constant (decoded `.gxt`, 128x128 on Anulpha,
Chenghou, Moa Therma and 64x64 on Vineta K: min 0, max 233-255, mean 93 of 255, about 29% of
texels under 32), so the strip draws as a dark, patterned `Constant1` band.

**Wired 2026-10-31, same lane**: `mesh::rcs::psp2::alpha_product`
binds the product picture for the family on both titles; the census moved as predicted, **2048
41 to 10 and Omega 149 to 67** (every Omega circuit's ratchet re-set in
`omega_transparency_ground_truth.rs`). Not compared against an original frame (no Vita3K race pose
of a start line; shadPS4 race frames are not trusted here).

**The binding rule.** For `m_diffuse_normal_constantspecular` (and `New`) on 2048
and Omega, bind no picture from `Texture1`/`Norm`'s rgb: the colour slot is `Constant1 * T.a`
per texel, opaque, HD's `AlphaUse::Product` picture. Expected census: 2048 **41 to 10**, Omega
**149 to 67**, *provided the colour slot no longer holds the map itself*;
`track_albedo::is_normal_map` judges a bound texture's rgb, so a build that keeps the map
bound and masks it in the shader still counts as a fault unless the detector learns alpha
use. Notes for the wire: the program's output alpha is 0 in both compiles (`xyz0`; `mrt0`'s
alpha lane 0), harmless under the family's state word 124 (opaque) but wrong if anything
blends on it; the encode of the product (`skin::raw_to_texel` on HD, `psp2.rs`'s unorm
constant on 2048) is the renderer's choice: the wire binds unorm bytes like 2048's other
constants, **chosen, not measured**; HD's sRGB encode is **checked, applies, not wired**, as on
`rcsmaterial.md`. On Omega the family sits on all twelve HD/Fury circuits (the 2048 DLC
four among them), and the same rule covers every one.

## `diffuse_normal_specular_emmissivenew` colours by `Texture1` and adds `Norm`'s alpha (2026-11-11, `w2048-normal-colour`)

**The law: the ambient-only program's colour is `mix(fogColour, constantAmbientColour * T1^2 +
Constant1 * N.a, v)`, `T1` the `Texture1` texel (the `_cs` colour+spec map) and `N` the `Norm`
texel (the `_ne` normal+emissive map); `N.rgb` never reaches it. The lit permutations
add the same `N.a * Constant1` after the light (outside it) and before the specular and the fog.**
So the family is the plain `diffuse_normal_specular_emmissive` with its samplers renamed
(`Texture2` is `Norm` here), the colour map `Texture1`, and the material lists the `_ne` map
**first**, so `Material::diffuse_texture`'s first-listed rule drew the tangent normal as the
picture: Chenghou's start gantry was violet (7 of the 10 slots left after the pipe strip).
**Confidence 88**: unambiguous operand listings on two instruction sets (below), agreeing term
for term and with HD's `_ne.a * C` (`rcsmaterial.md`, "Purple start line"); no live run.

**2048, USSE** (`python3 scripts/vita-usse.py disasm
"data/extracted/vita/PCSF00007/dlc1/PSP2/dlc1.psarc:Chenghou_Project/materials/diffuse_normal_specular_emmissiveNEW.rcsmaterial" 1`).
Program #1 declares `Constant1` at `sa0`, `constantAmbientColour` at `sa2`, `fogColour` at `sa4`
and the samplers `Texture1` (resource 0, texel `pa0`) and `Norm` (resource 1, texel `pa2`):

```text
 1  mul.f16 pa2.xyz, sa2.xyz, pa0.xyz            ; ambient * T1
 2  mul.f16 pa0.xyz, pa2.xyz, pa0.xyz            ; * T1 again: ambient * T1^2
 3  mad.f16 pa0.xyzw, pa2.wwww, sa0.xyzw, pa0    ; + N.a * Constant1  (pa2.w not yet written)
 4  add.f16 pa0.xyz, -sa4.xyz, pa0.xyz
 5  mad.f16 pa0.xyzw, pa4.xxxx, pa0.xyzw, sa4    ; fog mix by the visibility pa4.x
```

The lit program #3 (30 words) ends `mul pa0.xyz = pa6^2` (the squared colour texel), `mul = lit *
that`, `mad pa4 = pa2.wwww * sa0 + that` (word 21: `N.a * Constant1` added after the light),
then the specular `pow` term and the fog mix; the lightmapped program #12 does the same at
word 25. `Constant1` is `(1, 0, 0)` on every slot of Chenghou's: a **red** start line, the
colour Sol 2's start strip has on HD.

**Omega, GCN: checked, applies (a differently named file).** Omega ships no `...new` file: its
Chenghou models use the plain `Diffuse_Normal_Specular_Emmissive` with `Texture1` = `ds_sf_cs`,
`Texture2` = `ds_sf_ne` (hashes `3bdc0403`, `a2d555b9`), listing `Texture1` first, so Omega's
census slice was already 0 (the colour was bound right). Its ambient pixel program
(`data01.psarc`, `Shdr @0x3244`, 60 instructions, `cargo run -p oag-rcs --example gcn_dump --
data/extracted/ps4/omega-eu/uroot/data01.psarc
Data/environments/04_chenghou_project/Materials/Diffuse_Normal_Specular_Emmissive.rcsmaterial
--at 0x3244`) fetches `Texture2` with `dmask:0x8` (alpha alone) and `Texture1` with `dmask:0x7`
and computes `v0 * (Constant1 * T2.a + constantAmbientColour * T1.rgb) + fog * (1 - v0)`: the
same two terms (Omega has no `T1^2`: its colours are linear). The lightmapped lit program `@0xaf44`
also multiplies `Constant1` by `Texture2`'s alpha register and sums it in before the fog mix
(`2048-material-params.md`, "Against Omega"; the sampler assignment is a reflection-order inference,
confidence 80). Wired: `emissive_add` admits Omega's plain member too (HD, 2048 and Omega's ambient
agree); the 13 Omega circuits that ship the plain file change; Omega's `_emmissive_alpha` stays Vita only (its programs are unread).

**Wired 2026-11-11:** `mesh::rcs::psp2::emissive_add` admits the family (mask `Norm`, colour
named `Texture1`); the 2048 census moves **10 to 3** (`omega_transparency_ground_truth.rs`),
Omega unchanged at its slice (its colour was right; its glow was missing). Headless frames at
the Chenghou start gantry (camera `-288,32,451` looking `-0.74,-0.30,-0.55`): violet before,
red glow with metal after, on 2048 and on Omega; Omega Vineta K's blue floor panels now glow
(the same plain family). Not compared against an original frame (no pair exists for Chenghou).

## Which `pa` register holds which sampler: the fragment input records (2026-11-18, `w2048-fc07`)

A fragment program's texels arrive in `pa` registers with no `smp` instruction (the
non-dependent fetch), so which register is which sampler was until now read off a program's
shape (confidence 80 on the two readings above). The container states it.

`+0x2c` (self-relative) points at an input block. At block `+0x0c` a `u16` record count, at
`+0x10` a self-relative `u32` offset to 16-byte records:

```text
+0x00 u32  info      bits 12-15: the interpolant iterated into the next registers, 0xf none
                     bits 0-3:   the interpolant a texture fetch takes its coordinate from, 0xf none
+0x04 u32  resource  the fetched sampler's resource index (the parameter table's)
+0x08 u32  size      ((size >> 4) & 3) + 1 words for the interpolant,
                     ((size >> 6) & 3) + 1 words for the texel after it
+0x0c u32  component info, unread (0x20 on every texel record of the file below)
```

A record can do both: iterate an interpolant and then fetch a texel. Registers are handed out in
record order, the interpolant before its texel. `python3 scripts/vita-gxp.py dump <source>
<index>` lists them (`fragment inputs`), and `census` counts the programs whose records add up to
the `u16` at `+0x30`:

| Source | Fragment programs | Records add up to `+0x30` |
| --- | ---: | ---: |
| `data.psarc` | 8,123 | 7,844 |
| `dlc1.psarc` | 6,195 | 6,097 |
| `dlc2.psarc` | 4,493 | 4,436 |
| base `eboot.elf` | 64 | 62 |
| all | 18,875 | **18,439** |

The other 436 list 2 words (107 programs) or 3 words (329) fewer than `+0x30` says, in a dozen
record shapes that are all unlit programs with one sampler or none (`cf_alpha4glow`,
`fc01_colour_emissive`, the eboot's `lightColour` program): what holds their extra registers is
**not read**. Confidence 75 on the record layout where it adds up (a count that closes on 97.7 %
of the corpus, and on every program checked by hand it puts the texels where the code squares or
multiplies them); the field names are ours. Vita3K's translator was read for the idea that such a
table exists; the layout above is re-derived from the bytes and the counts.

On `fc07_blend_vertred_lambert_2diff`'s vertex-lit program (#12 of Altima's copy):

```text
pa0   interpolant 0, 2 words            rgb = NOVAColor.rgb * scale + bias, w = the blend weight
pa2   texel of sampler 0 (DiffuseMap) at interpolant 3
pa4   interpolant 1, 2 words            NOVAColor as stored; w = the sun mask
pa6   texel of sampler 1 (DiffuseMap01) at interpolant 3
pa8   interpolant 2, 2 words            eye vector, w = fog visibility
pa10  interpolant 4, 2 words            normal
```

**Omega: not checkable by this reader** (its programs are GCN, whose reflection already names
each sampler's slot, `gcn_dump`).

## `fc07_blend_vertred_lambert_2diff` mixes two pictures by the vertex red (2026-11-18, `w2048-fc07`)

**The law: `albedo = mix(DiffuseMap^2, DiffuseMap01^2, VertexColour1.r)`, then the light, then
the fog.** A vertex painted red 0 shows `DiffuseMap`, one painted red 255 shows `DiffuseMap01`:
Altima's rock faces go to grass (`rift_wall_*_d` to `rift_grass_d_01`) and its gravel shore to
grass and earth (`rocks01_d` to `rift_grass_d_01`, `rocks01_d` to `rift_wall_lower_03_d`).
**Confidence 90**: one operand listing repeated on every picture program of every copy, the
sampler in each register stated by the program's own input records, the weight traced into the
vertex programs, Omega's GCN compile agreeing term for term, and a frame of the original at a
matched pose (below). No live register readout.

**The ambient-only program** (`python3 scripts/vita-usse.py disasm
"data/extracted/vita/PCSF00007/base/PSP2/data.psarc:altima/materials/fc07_blend_vertred_lambert_2diff.rcsmaterial" 1`;
`constantAmbientColour` at `sa0`, `fogColour` at `sa2`; inputs `pa0` the `DiffuseMap` texel, `pa2`
the `DiffuseMap01` texel, `pa4` interpolant 1):

```text
 1  10a44384a0040000  mul.f16 r0.xyz, pa0.xyz, pa0.xyz                 ; D0^2
 2  04a0928e80001040  mad.f16 pa0.xyzw, pa2.xyzw, pa2.xyzw, -r0.xyzw   ; D1^2 - D0^2
 3  0480928680002000  mad.f16 pa0.xyzw, pa4.xxxx, pa0.xyzw, r0.xyzw    ; w * (...) + D0^2
 4  04a0928ef0000001  mad.f16 pa0.xyzw, pa0.xyzw, sa0.xyzw, -sa2.xyzw  ; * ambient - fog
 5  04809286b0042001  mad.f16 pa0.xyzw, pa4.yyyy, pa0.xyzw, sa2.xyzw   ; fog mix by the visibility
 6  10c117869004000f  mul.f16 pa0.xyzw, pa0.xyz0, c15.yyyy
```

Its vertex program (#0) copies the `VertexColour1` word out as interpolant 1 and overwrites
its second lane with the fog visibility (`pck pa4.-y, pa0.-x`, `or o6, pa4`), so `pa4.x` is
`VertexColour1.x`. **The other eight picture programs** (lit, vertex-lit, lightmapped, lightmapped
with the occlusion and shadow maps, each with and without the vertex lights: #3, #5, #12, #14,
#16, #18, #20, #22) run the same three words on their own registers with the weight in the
fourth lane of the first interpolant, which every one of their vertex programs writes with `mov
o.-y, pa(VertexColour1).-x`. The vertex-lit one (#12, the family of Altima's shore and cliffs):

```text
 4  mul.f16 pa4.xyz, pa2.xyz, pa2.xyz                 ; D0^2 (pa4.w keeps NOVAColor.a)
 5  mad.f16 pa2.xyzw, pa6.xyzw, pa6.xyzw, -pa4.xyzw   ; D1^2 - D0^2
 6  mad.f16 pa6.xyzw, pa0.wwww, pa2.xyzw, pa4.xyzw    ; the mix
 7-10                                                 ; sun * max(0, N.L) * NOVAColor.a + (NOVAColor.rgb * scale + bias)
11  mad.f16 pa0.xyzw, pa0.xyzw, pa6.xyzw, -sa4.xyzw   ; light * mix - fog
12  mad.f16 pa0.xyzw, pa8.wwww, pa0.xyzw, sa4.xyzw    ; fog mix
```

**Every copy agrees.** The file ships nine times (base `altima`, `arena`, `park`, `square`,
`subway`, `shared/objectlibrary` and Moa Therma; DLC1 Moa Therma; DLC2 Tech de Ra; eight distinct
by hash). A listing match of the three words against the registers the input records name finds
the mix in 9 of 9 picture programs of each, and `VertexColour1.x` written out by every vertex
program that declares the attribute (69 of 69 in the base copies, 78 of 78 in the DLC ones). The
file's other five fragment programs sample no picture (the lightmap pass and the four Zone ones).

**Where it is** (`track.rcsmodel` of each circuit; every submesh of the family carries
`VertexColour1`, four unsigned bytes):

| Circuit | Materials | Submeshes | Triangles | Vertex-lit / lightmapped |
| --- | ---: | ---: | ---: | --- |
| Altima | 21 | 203 | 75,597 | 189 / 14 |
| Park | 68 | 462 | 37,924 | 20 / 442 |
| Tech de Ra (DLC2, both directions) | 3 | 79 | 57,178 | 50 / 29 |
| Square | 11 | 15 | 3,727 | 0 / 15 |
| Moa Therma (DLC1, both directions) | 1 | 8 | 3,368 | 8 / 0 |
| Arena | 11 | 14 | 1,694 | 3 / 11 |
| Subway | 1 | 1 | 524 | 1 / 0 |
| Cathedral | 4 | 13 | 484 | 0 / 13 |

Altima's 49,615 family vertices: red 0 on 21,893, 255 on 4,156, between on 23,566. Park's ground
is the family (`grass_plain` to `rift_top_drivable10`, `grass_scorched` to `grass_plain`). Park's
`fc14_blend_vertred_phong` (1 material, 4 submeshes) binds the same two samplers; its programs are
**not read** and it is not wired.

**Omega: checked, applies, not wired.** Omega ships the plain file on its 2048 circuits (Altima
12 materials on 14 submeshes, Park 3 on 3, Subway 1 on 1, plus unused copies) with GCN programs of
the same permutations. Its ambient pixel program (`cargo run -p oag-rcs --example gcn_dump --
data/extracted/ps4/omega-eu/uroot/data04.psarc
Data/environments2048/altima/materials/fc07_Blend_VertRed_lambert_2Diff.rcsmaterial --at 0x2e04`,
65 instructions) fetches `DiffuseMap01` (slot 1) and `DiffuseMap` (slot 0) with `dmask:0x7`,
computes `D0 + (D1 - D0) * attr2.x` and then `ambient * v * mix + fog * (1 - v)`; its vertex
program (`--at 0x29c4`) fetches one lane of `VertexColour1` and exports it as that parameter. The
same mix with no squares (Omega's texels are decoded by the texture unit). It is not wired: most
of Omega's surfaces use the re-authored `fc07_blend_vertred_lambert_2diff_new` (Altima, 38
materials on 189 submeshes) and `fc07_blend_vertred_lambert_2diffnormal` (Park, 34 on 325), whose
programs are unread. Omega's Altima and Park grids are pixel-identical before and after this
change (0 of 921,600 pixels, 1280x720, tick 100).

**Wired 2026-11-18** (`oag_rcs::rcsmodel::psp2::vertex_blend` names the two samplers and the
lane; `mesh::rcs::psp2::vertex_blend` binds `DiffuseMap01` third, writes the weight into the
second coordinate pair's `x` and takes one glow-table entry of `PROGRAM_VERTEX_BLEND`;
`shade.wesl` mixes the two decoded texels before the light). Tests:
`psp2_vertex_blend_lit_path` (a fixture through the shader) and
`the_blend_family_mixes_its_second_picture_by_the_vertex_red` over every circuit model of
`data.psarc` (`omega_transparency_ground_truth.rs`: the materials admitted per circuit, the pair
bound, and the weights drawn against the file's reds, value for value).

**Against the original** (Vita3K, Altima, craft placed at `-250,25,1385` yaw -15, two boots,
960x544; ours at the same pose with the rigid close camera, `--hold-exposure 1.15`,
`--anisotropy off`; boxes `x0,y0,x1,y1` fixed on the original's frame before ours was drawn with
the mix; mean RGB):

| Box | Original | Ours before | Ours after |
| --- | --- | --- | --- |
| Shore: gravel, earth band and grass edge `760,300,920,420` | 82.6 / 74.4 / 65.9 | 89.5 / 84.1 / 83.7 | **79.1 / 71.1 / 62.7** |
| Grass edge at the cliff base `840,260,940,330` | 58.7 / 50.4 / 36.6 | 60.5 / 52.2 / 42.5 | 56.9 / 48.8 / 35.0 |
| Cliff face `800,60,940,200` | 55.9 / 47.5 / 35.3 | 54.2 / 45.4 / 36.7 | 54.5 / 46.2 / 34.0 |
| Gravel beside the pond wall `700,330,800,430` | 73.8 / 71.1 / 73.5 | 61.8 / 59.4 / 61.4 | 57.3 / 54.2 / 54.8 |
| Left shore `60,260,260,330` | 18.3 / 17.8 / 20.9 | 14.8 / 14.3 / 16.6 | 13.3 / 12.5 / 14.2 |

The shore box went from 17.8 levels off (blue) to 3.6; the original's two boots agree to 0.2
levels in every box. The picture: ours' shore was one grey gravel and its cliff plain rock, and
now runs gravel to earth to a green edge under a cliff with grass on it, as the original's does.
**Not closed by this:** the gravel beside the pond wall is 16 to 19 levels darker than the
original's and the mix made it 5 darker (ours draws a hard dark band along the wall where the
original has a soft gradient: the light there, not the picture), and the original's gravel is
crisper. No 2048 original exists for Park, the circuit that changes most (its whole ground;
Omega's own frame of that grid shows worn grass where ours drew near-black before, by eye, a
different title).

Other circuits' grids, before against after (1280x720, tick 100): Altima 4.5 % of pixels, Park
97 % (the ground, and the composite's exposure follows it), Arena 322 pixels, Cathedral 163, Tech
de Ra 13; Square, Subway and Moa Therma 0 (the family is out of view there), Mall, which has
none, 0.

## Which instance entry a program's uniform takes: the record before a program (2026-11-18, `w2048-fc17`)

Inside a `.rcsmaterial` a `0x30`-byte record sits before a program and says where each of its
uniforms and samplers comes from. Offsets in it are relative to the payload base, the `u32` at
file `+0x0c` (`0x1400` on the two files read by hand):

```text
+0x00 u32  hash-shaped, unread
+0x04 u32  the program's size, rounded up
+0x08 u16  count of uniforms and samplers      +0x0a u16  count of attributes
+0x0c u32  the program
+0x10 u32  one (u16 source, u16 register) pair per uniform or sampler
+0x14 u32  their names, ~crc32(name), in the same order
+0x18 u32  the attributes' pairs               +0x1c u32  the attributes' names
```

`register` is the uniform's `resource_index`, or `0x8000 | unit` for a sampler. `source` is
`0xffff` for what the engine supplies (`fogColour`, `liveLighting0diffuse`, `occlusionMap`),
`0x4000` on `time`, and otherwise **the index of an entry in the model's material instance
table** ([2048-material-params.md](2048-material-params.md)). On Altima's
`fc17_effects_vscroll_wateredge_vertexcol`, fragment program #14:

```text
NormalMap 0 -> unit 0     lightmap 1 -> unit 1     occlusionMap, shadowMap ffff -> units 2, 3
Opacity 2 -> sa0          SpecularPower 4 -> sa12  Watercolour 6 -> sa14   SpecularColour 3 -> sa16
```

and the instance's table in `altima/track.rcsmodel` lists, in order, `NormalMap`, `lightmap`,
`Opacity`, `SpecularColour`, `SpecularPower`, `Speed`, `Watercolour`, `time`. Park's
`fc17_effects_vscroll_water` has no `Opacity`: its records say `SpecularColour` 2,
`SpecularPower` 3, `Speed` 4, `Watercolour` 5, and Park's instance lists exactly that order.
So a program's `Watercolour` is the instance's entry of that name, by position, and both
tables carry the name's hash.

**How far it is checked.** Taking the record to be the `0x30` bytes before the program (its
`+0x0c` points at the program and its size fits), it is found on 24,866 of the 44,536 programs
in the 693 material files of the base `data.psarc`; on every one of those the two counts are
the program's own and the name hashes are the program's uniform and sampler names. The other
19,680 records are not at that distance (a program that follows another's tables) and were not
located; the variant table that would say where is not read. Confidence 75 for the layout
where found, 70 for `source` as the instance entry's index (two material files against two
instances, entry for entry; not read in the executable). **Omega: not checked** (its container
around the GCN programs is a different one, `gcn_dump` reads the programs' own reflection).

## The composite family, and the Zone one

*Read 2026-08-30, against the base build. Blob indices below are that build's;
the patch build renumbers them, and both are given.*

Three programs share the post-processing composite shape, distinguished by
which uniforms they declare:

| blob | file offset | size | parameters |
| ---: | ---: | ---: | --- |
| #75 | `0x51e690` | 619 | `bloomFactor[4]`, `luminanceFactor[4]`, `screenTintColour[3]`, `accumFactor[1]`; samplers `mainTex`, `alphaTex`, `bloomTex` |
| #76 | `0x51e8fc` | 458 | `bloomFactor[4]`, `accumFactor[1]`, `screenTintColour[3]`; samplers `mainTex`, `bloomTex` |
| **#77** | **`0x51eac8`** | **650** | `bloomFactor[4]`, `accumFactor[1]`, `screenTintColour[3]`, **`zoneEdgeColour[3]`**; samplers `mainTex`, `alphaTex`, `bloomTex` |

**Blob #77 is the Zone composite**: it is the *only* program of the 111 that
declares `zoneEdgeColour`, established by enumerating every uniform and
sampler name in all 111 blobs. The executable's own shader-name table
(`wo_composite_zone_fp`/`_vp`, `wo_composite_zone_hdfury_fp`/`_vp`, beside
`wo_composite_vp`, `wo_bloom_gate_*`, `wo_blur_*`) is the naming side of the
same family - see
[zone-environment-fallback.md](../ghidra/functions/vita-2048-eu-v104/zone-environment-fallback.md).

**In the v1.04 patch the same program is blob #39 at `0x52a9c0`**, 634 bytes,
and is still the only one of that build's 67 declaring `zoneEdgeColour`
(`resource_index` 6 in both builds). A blob index without its executable is a
stale reference waiting to happen; both are recorded for that reason.

## How the engine binds the two colours - traced, and not what was expected

Each uniform name exists **twice** in the executable: once inside its blob's
own parameter-name table, once as a code-side string the engine looks the
parameter up by. `screenTintColour` is at `0x81424e18` and `zoneEdgeColour`
at `0x81424e38`, both used only in `FUN_81037670`, which caches the returned
resource indices:

```
81037d38  movw/movt r1, #0x81424e18   ; "screenTintColour"
81037d40  blx  0x813f22b0             ; sceGxmProgramFindParameterByName
81037d5a  str  r2, [0x8151c650]       ; cached index

81037d66  movw/movt r1, #0x81424e38   ; "zoneEdgeColour"
81037d6e  blx  0x813f22b0
81037d88  str  r3, [0x8151c654]       ; cached index
```

and the per-frame writer pairs each cached index with a colour:

```
8103a9b8  movw r1,#0xc650             ; screenTintColour's index
8103a9be  vldr.32 s0,[sp,#0x78]       ; <- staged from 0x816af060
8103a9cc  vstr.32 s0,[r2]

8103a9d6  movw r1,#0xc654             ; zoneEdgeColour's index
8103a9e4  vldr.32 s0,[sp,#0x80]       ; <- staged from 0x816af070
8103a9ee  vstr.32 s0,[r2]
```

where `sp+0x78`/`sp+0x80` were filled at `0x810394a0`/`0x810394b2` from
`0x816af060` and `g_zone_blended_stage_colour` (`0x816af070`) respectively.

**So the blended Zone stage colour drives `zoneEdgeColour`, not
`screenTintColour`.** Confidence **85** - two independent copies of each
name, cached indices matched at both the bind site and the use site, and the
two colours staged in the same order they are consumed. The whole-frame tint
takes a *different* global (`0x816af060`, written by `FUN_8103875c` and
`FUN_81038780`, unchased), so **whether the frame-wide tint is also
Zone-driven is not established**.

That is a narrower result than the name "composite grade" suggests, and it is
recorded that way deliberately: an *edge* colour is not a full-screen tint,
and what the shader does with it is in the bytecode, listed under
[The instruction stream](#the-instruction-stream).

## What this settles for 2048's shadows

[`docs/rendering/shadows.md`](../rendering/shadows.md) could name
`track_proximity_shadow_vp`/`_fp` and `shadowMap` from the string table and
read neither. With the container decoded:

- **Revised 2026-10-19:** the receiver reads as a depth compare. Vita3K's `.dsm`
  for `fc06_lambert_simple` #14 and `diffuse_normal_specular` #14 subtract the
  sample from the fragment's light-space depth and select between two values on
  the sign ([ship-shadows.md](../ghidra/functions/vita-2048-eu-v104/ship-shadows.md),
  confidence 70). The "not a depth map the renderer projects and compares" below
  is the container-only reading it supersedes; the single-channel finding stands.
- **`shadowMap` is a single-channel sampler**, `comp = 1` on all **1,799**
  programs that bind it, at texture unit 3, immediately beside `lightmap`
  (4,467 programs, unit 1, four channels) and `occlusionMap` (1,895 programs,
  unit 2). So the track's shadow term is a **one-channel texture sampled per
  pixel next to the lightmap**, not a depth map the renderer projects and
  compares - consistent with the "track proximity" the shader pair's name
  claims and inconsistent with HD's shadow-map pipeline, which the same page
  had already shown 2048 does not carry.
- **`ShadowColour`, `ShadowSelect` and `ShadowAlpha` are uniforms, with no
  sampler beside them** - `Ships/materials/Debris.rcsmaterial`. The
  `ShadowColour` technique the executable's technique ladder names is a flat
  colour with a select and an alpha, not a lookup.
- **`track_proximity_shadow_fp` binds no parameter whose name contains
  "shadow".** Whatever it draws, it does not sample a named shadow texture.

## `fc16_phong_alphaspec_normal_emissive` adds its emissive map (2026-11-19, `2048-leftovers`)

**The law: `rgb = light * D^2 + E^2 + spec`, then the fog, with `E` the `EmissiveMap` texel at the
diffuse coordinate and no tint.** The track surface of the 2048 circuits (road `Track_A_Floor`,
wall `Track_A_Wall`, `road_a_*`) is this one file, `shared/objectlibrary/materials/
fc16_phong_AlphaSpec_Normal_Emissive.rcsmaterial` in the base `data.psarc` (no DLC copy). Its
lightmapped program (#16; `pa14` the `EmissiveMap` texel per its input records, `sa0` =
`novaScaleBiasPower`, `sa2` = `liveLighting0diffuse`, `sa4` = `liveLighting0specular`, `sa6` =
`shadowLightSpecularDiffuse`, `sa8` = `liveLighting0direction`, `sa10` = `SpecPower`):

```text
sec 0-1    sa6.xyz = 1 - s.w;   sa2 = diffuse * (1 - s.w)
 1-14      N from the normal map through the tangent frame; R = 2(N.E)N - E
15-17      x = sat(N.L), y = sat(R.L)
18-23      light = scale * lm.rgb + bias + diffuse * (1 - s.w) * lm.a * x + s.w * y * lm.rgb^2
24-25      light * D^2
26         mad.f16 pa4, pa14, pa14, light * D^2          ; + E^2
27-32      + liveLighting0specular * D.a * lm.a * y^SpecPower
33-34      fog mix by the visibility
```

**Census, confidence 90:** of the file's 14 fragment programs, the 9 that fetch `EmissiveMap`
(#1, #3, #5, #12, #14, #16, #18, #20, #22) all carry `mad x, E, E, y` on the register its input
records name (the other 5 are `fc01`-style dummies and the Zone programs, which fetch none); the
material authors no tint uniform (`SpecPower` alone, 70 on Altima). One listing repeated per
permutation and Omega's own compile agreeing (below); no live register readout. `fc18_phong_
alpha_tintspec_normal_specpow` (the run-off) is the same program without the `E` line and with
`SpecTint` (1, 1, 1 on every Altima instance) multiplying the specular colour.

**Superseded (2026-12-22):** the whole program is drawn by `psp2::nova_phong`, the emissive picture on the fourth
binding and the normal map on the third ([2048-material-params.md](2048-material-params.md), "The files that compile the
program-40 law"). What follows is how the term alone was first wired.

**Wired:** `oag_mesh::mesh::rcs::psp2::emissive_add` admits the file as a unit-tint member of
`PROGRAM_EMISSIVE_ADD` (mode 8: the third binding's `decode(rgb)` added after the light and
before the fog). Test: `the_track_surface_adds_its_emissive_map` in
`omega_transparency_ground_truth.rs` (10 base circuit models author it: Altima, Arena, Bridge,
Cathedral, Mall, Park, Sol, Square, Subway, Tower; every one's draws bind its own `EmissiveMap`
pictures third under a unit-tint entry; red on the code before, which bound none).

**Against the original** (Vita3K frames already on file; ours with `--hold-exposure 1.15`, the
pixels the change moves by more than 40 levels, mean RGB):

| Pose | Pixels | Original | Ours before | Ours after |
| --- | ---: | --- | --- | --- |
| Queens Mall grid (`2048-vita/mall`'s pair, tick 178) | 1,849 | 81.1 / 85.8 / 81.4 | 50.4 / 39.8 / 33.2 | 93.2 / 94.5 / 89.1 |
| Altima pond `-250,25,1385` yaw -15 (`altima2c`) | 129 | 123.0 / 125.2 / 126.2 | 56.3 / 57.7 / 59.0 | 111.7 / 116.1 / 116.9 |

The picture: Queens Mall's cool grey lane line beside the light strip, and Altima's faint teal
lane lines and wall marks, now drawn where the original draws them; the frames' poses differ by
the grid offset the pair records, so a pixel set is a rough match, read with side-by-side crops.
5,273 pixels of the Mall frame and 611 of Altima's moved by more than 8 levels.

**Omega: checked, applies, not wired.** Omega's Altima binds the same file on 10 materials
(walls, `track_a_wall_e.gnf`). Its lightmapped pixel program (`cargo run -p oag-rcs --example
gcn_dump -- data/extracted/ps4/omega-eu/uroot/data00.psarc
Data/environments2048/shared/objectlibrary/materials/fc16_phong_AlphaSpec_Normal_Emissive.rcsmaterial
--at 0xad44`) fetches `EmissiveMapSampler` with `dmask:0x7` into `v[13:15]` and ends `v_mac v13, light, D`
plus the specular, then the fog: `E + light * D + spec`, the square gone because the PS4 texture
unit decodes. Not wired: a PS4 submesh of this file binds its normal map third
(`psp2::normal_map`), which the emissive picture would displace.

**Superseded (2026-12-23): Altima's violet is Vita3K reading past a texture's last level**, not a light
([2048-material-params.md](2048-material-params.md), "The short-level fault over the compare pairs"). The measurements
below stand; the lobe reading does not.

**What the violet is not, and where it is (Altima's band, `water.md` Open 4a).** The violet band
at `533,172,541,196` and the dotted violet line along the far edge are **not** a term of these
programs read with the circuit's authored values. Measured in ours at the pose with temporary
probes (none kept): the lightmap texel there is a mild lavender (103/102/110 through the
composite), fog visibility `min(1, exp2(-(fogColour.w * w)^2 * k))` with Altima's density
0.0002 is 1 at that distance, the `s.w * sat(R.L) * lm^2` term at 0.3 moves the box by 0.4
levels, and **the sun's specular lobe `D.a * lm.a * sat(R.L)^70` is zero over the whole frame**.
The band's shape is the run-off picture's light parallelogram (`track_a_floor_runoff_ds`, alpha
near 1 there and dark elsewhere), which is exactly where `D.a` gates the specular, so the band
reads as fc18's specular lobe from a light whose direction is not the sun's and whose colour is
violet (70/70/143 on the plate). The lobe test used ours' bound sun direction and its sign
convention (`Lighting.Sun direction`, toward the sun), not a value read off the original's
`liveLighting0direction`; Altima's `.envsettings` authors no second or local light key (its
`Lighting.*` keys are the sun, the shadow light, fog, exposure, sky, ship and lens-flare ones).
A Zone frame (`2048-vita/zone-altima-z5`'s flags) draws no lane lines: the change moved only
the hull there. Hypothesis, confidence 45: the engine binds `liveLighting0*`
per draw from a light other than the `.envsettings` sun. Where to look next: the parameter table
built by `FUN_8101d068` (EU v1.04) registers `liveLighting0specular` as slot `0xf` (string
`0x81508d48`, `liveLighting0direction` slot `0xe`, `liveLighting0diffuse` slot `0x10`); the
writer of those three slots per draw is not traced.

## Sources for the instruction stream

Read, never copied (landed code and text are handwritten): Vita3K's USSE
translator (`vita3k/shader`: the instruction layouts, register banks, the
constant ROM and operand semantics) and its shader logs (`.dsm`) as the
oracle. No other documentation of the instruction set was used.

## Related

- [`rcsmaterial.md`](rcsmaterial.md) - the PS3 sibling, and the file type that
  holds 97,721 of these on the Vita. **Every** archive entry carrying a
  container is a `.rcsmaterial` - 693, 327 and 240 of them across the three
  packages, and no entry of any other extension holds one.
- [`gxt.md`](gxt.md) - the Vita's texture container, the same little-endian
  package.
- [`2048-status.md`](2048-status.md) - what else the Vita disc holds.
- [`effectsettings.md`](effectsettings.md) - what the Zone read was for.
- [`../rendering/shadows.md`](../rendering/shadows.md) - what this unblocked.
