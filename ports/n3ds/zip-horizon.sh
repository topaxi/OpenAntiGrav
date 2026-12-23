# Sourced by `build.sh` with the toolchain: makes the Horizon copy of `zip` under `target/`
# and the C compiler `zstd-sys` (under `zip`) needs.
version=9.10.1
ZIP_HORIZON=$PWD/target/zip-$version-horizon
if [[ ! -f $ZIP_HORIZON/Cargo.toml ]]; then
    source=("${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/zip-$version)
    [[ -d ${source[0]} ]] || { echo "zip $version is not in cargo's registry" >&2; return 1; }
    mkdir -p "$PWD/target"
    cp -r "${source[0]}" "$ZIP_HORIZON"
    extract=$ZIP_HORIZON/src/read/extract.rs
    sed -i 's/libc::\(O_DIRECTORY\|O_NOFOLLOW\|AT_SYMLINK_NOFOLLOW\)\b/horizon_gap::\1/g' "$extract"
    cat >>"$extract" <<'RUST'

/// Constants `libc` does not define for Horizon (3DS). Nothing on that target extracts a zip.
#[cfg(unix)]
mod horizon_gap {
    #[cfg(not(target_os = "horizon"))]
    pub(super) use libc::{AT_SYMLINK_NOFOLLOW, O_DIRECTORY, O_NOFOLLOW};
    #[cfg(target_os = "horizon")]
    pub(super) const AT_SYMLINK_NOFOLLOW: libc::c_int = 0;
    #[cfg(target_os = "horizon")]
    pub(super) const O_DIRECTORY: libc::c_int = 0;
    #[cfg(target_os = "horizon")]
    pub(super) const O_NOFOLLOW: libc::c_int = 0;
}
RUST
fi
export CC_armv6k_nintendo_3ds=arm-none-eabi-gcc AR_armv6k_nintendo_3ds=arm-none-eabi-ar
export CFLAGS_armv6k_nintendo_3ds="-march=armv6k -mtune=mpcore -mfloat-abi=hard -mtp=soft -D__3DS__ -ffunction-sections"
