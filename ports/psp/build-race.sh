#!/bin/sh
# Builds the game prototype (`pulse/`): the stand-in `std`, `sqrt.s` in a patched `libm`, and
# this folder's allocator in a patched `psp`. Both copies stay under `target/`.
set -e
cd "$(dirname "$0")"
registry() {
    cargo +nightly-2026-10-08 metadata --format-version 1 |
        jq -r ".packages[] | select(.name == \"$1\" and .source != null) | .manifest_path" |
        head -n1 | xargs dirname
}
libm=$PWD/target/libm-psp
psp=$PWD/target/psp-patched
rm -rf "$libm" "$psp"
mkdir -p target
cp -a "$(registry libm)" "$libm"
cp -a "$(registry psp)" "$psp"
patch -s -d "$libm" -p1 <libm-sqrt.patch
patch -s -d "$libm" -p1 <libm-sincos.patch
cp sincos.rs "$libm/src/math/sincosf_fixed.rs"
# The debug screen's font, for the figures drawn over the race.
sed -i 's/^const MSX_FONT/pub const MSX_FONT/' "$psp/src/debug.rs"
# `sceSas`, which the crate does not declare.
cp sascore.rs "$psp/src/sys/sascore.rs"
printf 'mod sascore;\npub use sascore::*;\n' >>"$psp/src/sys/mod.rs"
cp alloc_impl.rs "$psp/src/alloc_impl.rs"
cp mem.rs "$psp/src/mem.rs"
python3 -I psp-std.py "$psp"
# The crate's own `truncf` and `fmaxf` give other values than a PC's.
python3 -I psp-maths.py "$psp"
# Its `sinf` and `cosf` are the VFPU's and not a PC's bits, so no simulation crate may call them.
python3 -I ../../scripts/check-transcendentals.py
# `cargo psp` reads the title from the folder it runs in.
cp race/Psp.toml Psp.toml
trap 'rm -f Psp.toml' EXIT
# Two crates that name no PSP: no user folders, and no randomness (nothing here draws any).
rm -rf target/dirs-psp target/getrandom-psp
cp -a "$(registry dirs)" target/dirs-psp
sed -i 's/target_arch = "wasm32"/any(target_arch = "wasm32", target_os = "psp")/g' target/dirs-psp/src/lib.rs
cp -a "$(registry getrandom)" target/getrandom-psp
sed -i 's/if #\[cfg(getrandom_backend = "unsupported")\]/if #[cfg(any(target_os = "psp", getrandom_backend = "unsupported"))]/' target/getrandom-psp/src/backends.rs
# `zip`'s zstd is C, and there is no C compiler for the PSP here; the race reads no zip at all.
rm -rf target/zip-psp
cp -a "$(registry zip)" target/zip-psp
python3 -I - target/zip-psp <<'END'
import pathlib, re, sys
root = pathlib.Path(sys.argv[1])
manifest = root / "Cargo.toml"
text = manifest.read_text()
text = re.sub(r"\n\[[^\]\n]*dependencies\.zstd\]\n(?:[^\[\n].*\n)*", "\n", text)
text = re.sub(r"\nzstd = \[[^\]]*\]", "\nzstd = []", text)
text = re.sub(r"\n    \"zstd/[^\"]*\",", "", text)
manifest.write_text(text)
for source in root.rglob("*.rs"):
    source.write_text(source.read_text().replace('feature = "zstd"', "any()"))
# `oag-mod` names the method itself, so the name stays; only the codec goes.
methods = root / "src/compression.rs"
text = methods.read_text()
for line in ["Zstd,", "pub const ZSTD: Self = CompressionMethod::Zstd;", "93 => CompressionMethod::Zstd,", "CompressionMethod::Zstd => 93,"]:
    old = next(m for m in re.findall(r"#\[cfg\(any\(\)\)\]\n\s*" + re.escape(line), text))
    text = text.replace(old, old.replace("any()", "all()"))
text = text.replace("#[cfg(not(any()))]\n    pub const ZSTD", "#[cfg(any())]\n    pub const ZSTD")
def arm(body, head, pattern):
    assert head in body, head
    return body.replace(head, head + "\n            " + pattern + ' => panic!("no zstd"),', 1)


text = arm(text, "pub const fn into_compression(self) -> Compression {\n        match self {", "CompressionMethod::Zstd")
writer = root / "src/write.rs"
body = writer.read_text()
at = body.index("match compression {\n            Stored =>")
writer.write_text(body[:at] + arm(body[at:], "match compression {", "CompressionMethod::Zstd"))
methods.write_text(text)
END
build() {
    ./build-real-std.sh -p psp-race \
        --config "patch.crates-io.zip.path='$PWD/target/zip-psp'" \
        --config "patch.crates-io.dirs.path='$PWD/target/dirs-psp'" \
        --config "patch.crates-io.getrandom.path='$PWD/target/getrandom-psp'" \
        --config "patch.crates-io.libm.path='$libm'" \
        --config "patch.crates-io.psp.path='$psp'" "$@"
}
out=target/mipsel-sony-psp/release
build "$@"
# Again with the hot functions placed in the instruction cache, which takes their sizes.
mkdir -p target/order
PSP_ORDER=$(python3 -I order.py "$out/psp-race" race/places.txt target/order)
export PSP_ORDER
build "$@"
python3 -I order.py --check "$out/psp-race" race/places.txt
# cargo writes the patched paths into the lock file.
git checkout -q -- Cargo.lock 2>/dev/null || true
# PPSSPP gives a program its small memory unless the file asks for the large one.
tools=$(dirname "$(command -v cargo-psp)")
python3 -I memsize.py "$out/psp-race.PARAM.SFO"
python3 -I fix-prx.py "$out/psp-race.prx"
"$tools/pack-pbp" "$out/psp-race.EBOOT.PBP" "$out/psp-race.PARAM.SFO" NULL NULL NULL NULL NULL "$out/psp-race.prx" NULL
