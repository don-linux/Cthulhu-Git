//! The check for a test that re-runs its own test binary as a child process.
//!
//! The integration tests reach it through `common`. The window's unit tests
//! cannot see `tests/`, so `src/ui/test_support.rs` includes this file by
//! path. Std only, so it compiles in both.

use std::process::Output;

/// Panics unless the child test passed and ran: a name filter that matches
/// no test also exits 0. `label` names the child in the message.
pub fn assert_child_ok(output: &Output, label: &str) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "{label} child failed:\n{stdout}\n{stderr}"
    );
    assert!(
        stdout.contains("1 passed"),
        "{label} child did not run:\n{stdout}\n{stderr}"
    );
}
