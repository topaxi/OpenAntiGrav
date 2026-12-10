//! What one `--drive` run of the game left behind.

use std::process::Output;

use serde_json::Value;

pub(super) struct Run {
    pub(super) output: Output,
    pub(super) states: Vec<Value>,
    pub(super) profile: oag_testdata::scratch::TempDir,
}

impl Run {
    pub(super) fn last(&self) -> &Value {
        self.states.last().expect("the game reported no state")
    }

    /// Why the run did not succeed: its exit status and the lines that are not driver log noise.
    pub(super) fn why_not_success(&self) -> String {
        format!("{:?}\n{}", self.output.status, self.stderr())
    }

    pub(super) fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }
}
