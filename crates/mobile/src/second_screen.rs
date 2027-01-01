//! Android secondary-display bridge: shows a CPU-rendered RGB565 frame on a second panel
//! (dual-screen handhelds or external USB-C displays) via `OagActivity`'s `Presentation`.

/// Whether a secondary display is currently attached.
#[must_use]
pub fn available() -> bool {
    imp::available()
}

/// Shows a row-major top-down RGB565 image (`pixels.len() >= width * height`) on the secondary
/// display, if one is attached.
pub fn show_rgb565(width: u32, height: u32, pixels: &[u16]) {
    imp::show_rgb565(width, height, pixels);
}

/// Clears and dismisses the secondary display's presentation window, if shown.
pub fn clear() {
    imp::clear();
}

#[cfg(target_os = "android")]
mod imp {
    use jni::objects::JValue;
    use jni::{jni_sig, jni_str};

    use crate::export::Error;

    fn sys(e: jni::errors::Error) -> Error {
        Error::System(e.to_string())
    }

    pub(super) fn available() -> bool {
        crate::android::with_activity(|env, activity| {
            env.call_method(activity, jni_str!("hasSecondScreen"), jni_sig!("()Z"), &[])
                .and_then(|v| v.z())
                .map_err(sys)
        })
        .unwrap_or(false)
    }

    pub(super) fn show_rgb565(width: u32, height: u32, pixels: &[u16]) {
        let Some(needed) = (width as usize)
            .checked_mul(height as usize)
            .filter(|&count| pixels.len() >= count)
        else {
            return;
        };
        let mut bytes = Vec::with_capacity(needed * 2);
        for &pixel in &pixels[..needed] {
            bytes.extend_from_slice(&pixel.to_le_bytes());
        }
        let Ok(w) = i32::try_from(width) else {
            return;
        };
        let Ok(h) = i32::try_from(height) else {
            return;
        };
        let _ = crate::android::with_activity(|env, activity| {
            let array = env.byte_array_from_slice(&bytes).map_err(sys)?;
            env.call_method(
                activity,
                jni_str!("showSecondScreenRgb565"),
                jni_sig!("(II[B)V"),
                &[JValue::Int(w), JValue::Int(h), JValue::from(&array)],
            )
            .map_err(sys)?;
            Ok(())
        });
    }

    pub(super) fn clear() {
        let _ = crate::android::with_activity(|env, activity| {
            env.call_method(
                activity,
                jni_str!("clearSecondScreen"),
                jni_sig!("()V"),
                &[],
            )
            .map_err(sys)?;
            Ok(())
        });
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    pub(super) fn available() -> bool {
        false
    }

    pub(super) fn show_rgb565(_width: u32, _height: u32, _pixels: &[u16]) {}

    pub(super) fn clear() {}
}
