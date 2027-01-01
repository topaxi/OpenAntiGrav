//! What a phone needs around the windowed game, for every mobile OS at once.
//!
//! A phone differs from a desktop in ways that are not the game's business:
//! there is no command line and no working directory worth the name, the app's
//! files live where the OS says (not under `$XDG_*`), the window system's event
//! loop has to be built the OS's way, and what the OS offers (shared storage,
//! the clipboard, the display's rate where winit reports none) is reached
//! through its own interfaces.
//!
//! **The entry points stay in `oag-game`.** The windowed `App` lives in the
//! binary's own modules and no crate may depend on `oag-game` (rule 2 of
//! `just check-deps`), so a crate below it cannot call `run`. `oag-game`'s
//! `oag_android` example and its iOS binary are therefore the thin per-OS
//! entries, and each calls into here first. See ADR-0065.
//!
//! The suspend/resume and surface-recreation half of the lifecycle is not here:
//! it is winit's `Suspended`/`Resumed` events, handled in the game's `App`
//! identically on every platform (`suspended`/`resumed`), so there is nothing
//! per-OS to hold.

#[cfg(target_os = "android")]
pub mod android;
pub mod clipboard;
pub mod documents;
pub mod export;
#[cfg(target_os = "ios")]
pub mod ios;
pub mod packaged;
pub mod refresh;
pub mod second_screen;
pub mod shared;

/// Whether this build targets a phone or tablet: the touch overlay is on by
/// default and a way to quit is not offered (the OS owns the app's lifetime).
/// A constant of the build, not a probe of the machine.
pub const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));

#[cfg(test)]
mod tests {
    /// Android refuses every socket to an app without `INTERNET`: LAN JOIN GAME's host
    /// browser failed to open and the player landed back on the LAN page.
    #[test]
    fn the_apk_manifest_asks_for_the_network() {
        let script = include_str!("../../../scripts/build-apk.sh");
        assert!(
            script.contains(r#"<uses-permission android:name="android.permission.INTERNET" />"#)
        );
    }
    /// The nightly installs beside the release on both phones.
    #[test]
    fn a_nightly_is_an_app_of_its_own() {
        let apk = include_str!("../../../scripts/build-apk.sh");
        let ipa = include_str!("../../../scripts/build-ios-app.sh");
        assert!(apk.contains(r#"package="$release_package.nightly""#));
        assert!(ipa.contains(r#"bundle_id="$bundle_id.nightly""#));
        for script in [apk, ipa] {
            assert!(script.contains("nightly-*)"));
            assert!(script.contains("OpenAntiGrav (nightly)"));
            assert!(script.contains("--icon-nightly"));
        }
    }
    /// `just deploy android` replaces neither the release nor the nightly on the phone, and
    /// reads the release's games as the nightly does.
    #[test]
    fn a_deployed_build_is_an_app_of_its_own() {
        let apk = include_str!("../../../scripts/build-apk.sh");
        assert!(apk.contains(r#"package="$release_package.dev""#));
        assert!(apk.contains(r#"label="OpenAntiGrav (dev)""#));
        assert!(apk.contains(r#""$package" == *.dev"#));
        let activity = include_str!("../java/org/openantigrav/game/OagActivity.java");
        assert!(activity.contains(r#"{".nightly", ".dev"}"#));
        let deploy = include_str!("../../../scripts/deploy-to-android.sh");
        assert!(deploy.contains("build-apk.sh\" --dev"));
    }

    #[test]
    fn android_activity_supports_secondary_presentation_screen() {
        let activity = include_str!("../java/org/openantigrav/game/OagActivity.java");
        assert!(activity.contains("DISPLAY_CATEGORY_PRESENTATION"));
        assert!(activity.contains("FLAG_NOT_FOCUSABLE"));
        assert!(activity.contains("showSecondScreenRgb565"));
    }
}
