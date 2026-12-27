//! The recorded render pipelines a title carries.

/// A title's recorded render pipelines, for [`Title::race_pipelines`]: a list for
/// wgpu, which a console build does not link, so it carries none
/// (`docs/tools/releases.md`, "What a console build leaves out"). The argument is
/// not expanded there, so the file is not linked in.
#[cfg(not(any(target_os = "psp", target_os = "horizon")))]
#[macro_export]
macro_rules! recorded_pipelines {
    ($list:expr) => {
        Some($list)
    };
}

/// A console build's form: no list.
#[cfg(any(target_os = "psp", target_os = "horizon"))]
#[macro_export]
macro_rules! recorded_pipelines {
    ($list:expr) => {
        None
    };
}
