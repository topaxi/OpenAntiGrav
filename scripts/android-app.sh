# Sourced by scripts/launch-android.sh and scripts/push-game-data.sh, never run:
# which of the installed OpenAntiGrav apps the caller means.
#
# `pick_android_app NAME` sets `package`. NAME is `release`, `nightly`, `dev` or an
# application id; empty takes the app `just deploy android` installs (`dev`) where the
# device has it, else the release. Expects an `adb` that talks to one device.

pick_android_app() {
    local release=org.openantigrav.game
    case "${1:-}" in
        release) package=$release ;;
        nightly | dev) package=$release.$1 ;;
        *.*) package=$1 ;;
        "")
            package=$release.dev
            adb shell pm list packages --user 0 "$package" | tr -d '\r' | grep -qx "package:$package" \
                || package=$release
            ;;
        *) die "--app takes release, nightly, dev or an application id, not '$1'" ;;
    esac
}
