//! Log lines from a module: `oag.log`, the host's debug log under the mod's id.
//!
//! A line is an output. The call returns nothing, so a module cannot tell whether its line
//! was emitted (the host emits only in debug builds or with `OAG_MOD_LOG=1`, keeps at most 8
//! lines a tick, 256 bytes a line and 256 lines a race) and cannot play a different race for
//! being watched. Levels are the engine's; `Info` is written at `debug` by the host.

/// How loud a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Level {
    /// The module failed at something it can carry on without.
    Error = 1,
    /// Degraded but working.
    Warn = 2,
    /// Written at `debug` by the host: a mod's chatter is never an `info` line.
    Info = 3,
    /// What the module did.
    Debug = 4,
    /// One line per item.
    Trace = 5,
}

/// Writes `text` at `level`.
pub fn log(level: Level, text: &str) {
    write(level as u8, text);
}

/// Writes `text` at [`Level::Debug`].
pub fn debug(text: &str) {
    log(Level::Debug, text);
}

/// Writes `text` at [`Level::Warn`].
pub fn warn(text: &str) {
    log(Level::Warn, text);
}

#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
fn write(level: u8, text: &str) {
    #[link(wasm_import_module = "oag")]
    unsafe extern "C" {
        #[link_name = "log"]
        fn host_log(level: i32, ptr: *const u8, len: i32);
    }
    // SAFETY: the host reads `len` bytes at `ptr` and keeps nothing past the call.
    unsafe { host_log(i32::from(level), text.as_ptr(), text.len() as i32) }
}

#[cfg(all(not(target_arch = "wasm32"), any(test, feature = "test")))]
fn write(level: u8, text: &str) {
    crate::test::record_log(level, text);
}

#[cfg(all(not(target_arch = "wasm32"), not(any(test, feature = "test"))))]
fn write(_level: u8, _text: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reaches_the_test_log_with_the_hosts_level_number() {
        let _ = crate::test::take_logged();
        debug("one");
        log(Level::Warn, "two");
        assert_eq!(
            crate::test::take_logged(),
            vec![(4, "one".to_string()), (2, "two".to_string())]
        );
    }
}
