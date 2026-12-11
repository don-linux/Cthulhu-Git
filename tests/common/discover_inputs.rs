//! The discovery inputs most discovery tests start from.
//! `src/git/discover.rs` and `tests/discover.rs` both include this file: the
//! library's unit tests reach the private search, the integration tests the
//! public API. The includer has `DiscoverInputs` in scope.

use std::env;
use std::path::{Path, PathBuf};

use super::DiscoverInputs;

/// `git` searched in `path_dirs`, then in `fallbacks`; no override, no skips.
pub fn inputs(path_dirs: &[&Path], fallbacks: Vec<PathBuf>) -> DiscoverInputs {
    DiscoverInputs {
        override_path: None,
        path_var: Some(env::join_paths(path_dirs).expect("joinable PATH")),
        exe_name: "git",
        fallbacks,
        skip_paths: Vec::new(),
    }
}
