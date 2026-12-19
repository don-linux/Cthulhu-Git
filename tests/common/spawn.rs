//! Starting a helper process from a unit test. `src/git/reap.rs` and
//! `src/ui/test_support.rs` include this file by path: one is in the
//! library, the other in the binary, and neither test module sees the other.

use std::process::{Child, Command, Stdio};

/// No stdio, so the child holds no pipe of the test runner.
pub fn spawn_silent(command: &mut Command) -> Child {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn")
}
