---
status: blocked-maintainer
titles: [2048]
updated: 2026-11-28
summary: "Maintainer call: our PVRTC-II decoder ports Vita3K additions under a file header that states MIT for Imagination only."
categories: [rendering]
size: S (30)
---

# The PVRTC decoder port has no stated licence for its Vita3K additions

## Open

`crates/texture/src/pvrtc.rs` ports Vita3K's `vita3k/renderer/src/texture/pvrt-dec.cpp`.
The file's header is Imagination Technologies' MIT notice and says the PVRT2 path is by the
Vita3K team; the repository's `COPYING.txt` is the GNU GPL version 2 (read at `master`,
2026-11-28), and no licence is stated for those additions. The LICENCES screen reproduces the MIT notice
([licences](../../docs/tools/licences.md)); whether that is enough is not for a lane to decide.

## Next Steps

1. Maintainer picks: ask the Vita3K team what covers the additions; or rewrite the
   PVRTC-II path from the Khronos Data Format Specification 1.4, "Format PVRTC2 4bpp"
   (local palette included). The rewrite goes to someone who is not given `pvrtc.rs`, with
   the spec and the existing checks (`crates/texture/tests/gxt_ground_truth.rs`, the
   corpus census). The spec lists words in linear order; the Vita container's twiddle is
   this repository's own finding (`docs/formats/gxt.md`).
