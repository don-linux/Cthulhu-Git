//! Finding git: `CTHULHU_GIT`, then `PATH`, then the platform fallbacks,
//! probed for real against fake gits that answer `--version`.

use std::env;
use std::ffi::OsString;

use cthulhu_git::git::{DiscoverInputs, GitError, OVERRIDE_VAR, discover_with};
use tempfile::TempDir;

use crate::support::{fake_git, run_child};

#[derive(Debug)]
enum Expected {
    /// The link that wins, relative to the case's temp dir, and its raw version.
    Found(&'static str, &'static str),
    TooOld(&'static str),
    BadOverride,
    /// `--version` exits non-zero, or prints no version: the probe's error.
    Failed,
    Rejected,
}

struct Case {
    name: &'static str,
    /// Links to the fake git, relative to the temp dir, and their versions.
    fakes: &'static [(&'static str, &'static str)],
    override_path: Option<&'static str>,
    path: &'static [&'static str],
    fallbacks: &'static [&'static str],
    exe_name: &'static str,
    expected: Expected,
}

/// What a row leaves out: no override, no `PATH` entry, no fallback.
const NONE: Case = Case {
    name: "",
    fakes: &[],
    override_path: None,
    path: &[],
    fallbacks: &[],
    exe_name: "git",
    expected: Expected::BadOverride,
};

/// What `discover_with` does with the probe results. Every probe here answers:
/// `a_hung_version_probe_is_killed_and_skipped` takes the path of one that
/// does not, and each probe here can miss its 250 ms limit on a busy machine.
const CASES: &[Case] = &[
    // The first supported git wins, so `PATH` comes before the fallbacks.
    Case {
        name: "PATH before the fallbacks",
        fakes: &[("path/git", "2.43.0"), ("fallback/git", "2.40.0")],
        path: &["path"],
        fallbacks: &["fallback/git"],
        expected: Expected::Found("path/git", "2.43.0"),
        ..NONE
    },
    Case {
        name: "a release candidate override is too old",
        fakes: &[("pinned/git", "2.15.0-rc0")],
        override_path: Some("pinned/git"),
        expected: Expected::TooOld("2.15.0-rc0"),
        ..NONE
    },
    // Reported before the search, which would find the git on `PATH`.
    Case {
        name: "a missing override",
        fakes: &[("path/git", "2.43.0")],
        override_path: Some("pinned/git"),
        path: &["path"],
        expected: Expected::BadOverride,
        ..NONE
    },
    Case {
        name: "an override whose --version fails",
        fakes: &[("pinned/git", "broken")],
        override_path: Some("pinned/git"),
        expected: Expected::Failed,
        ..NONE
    },
    Case {
        name: "an override that prints no version",
        fakes: &[("pinned/git", "garbage")],
        override_path: Some("pinned/git"),
        expected: Expected::Rejected,
        ..NONE
    },
    Case {
        name: "a candidate whose --version fails is skipped",
        fakes: &[("broken/git", "broken"), ("path/git", "2.43.0")],
        path: &["broken", "path"],
        expected: Expected::Found("path/git", "2.43.0"),
        ..NONE
    },
    Case {
        name: "an old candidate loses to a newer one",
        fakes: &[("old/git", "2.9.5"), ("new/git", "2.43.0")],
        path: &["old", "new"],
        expected: Expected::Found("new/git", "2.43.0"),
        ..NONE
    },
    Case {
        name: "only old candidates",
        fakes: &[("old/git", "2.9.5")],
        path: &["old"],
        expected: Expected::TooOld("2.9.5"),
        ..NONE
    },
    Case {
        name: "Windows names: git.exe, never git or git.cmd",
        fakes: &[
            ("path/git", "2.43.0"),
            ("path/git.cmd", "2.43.0"),
            ("Git/cmd/git.exe", "2.43.0.windows.1"),
        ],
        path: &["path"],
        fallbacks: &["Git/cmd/git.exe"],
        exe_name: "git.exe",
        expected: Expected::Found("Git/cmd/git.exe", "2.43.0.windows.1"),
        ..NONE
    },
];

#[test]
fn discovery_takes_the_first_supported_git() {
    for case in CASES {
        let name = case.name;
        let tmp = TempDir::with_prefix("cthulhu-discover-").expect("temp dir");
        let at = |relative: &str| tmp.path().join(relative);
        for (link, version) in case.fakes {
            fake_git(&at(link), version, "");
        }
        let inputs = DiscoverInputs {
            override_path: case.override_path.map(|path| at(path).into()),
            path_var: Some(env::join_paths(case.path.iter().map(|dir| at(dir))).expect("PATH")),
            exe_name: case.exe_name,
            fallbacks: case.fallbacks.iter().map(|path| at(path)).collect(),
            skip_paths: Vec::new(),
        };
        match (discover_with(&inputs), &case.expected) {
            (Ok(git), Expected::Found(link, raw)) => {
                assert_eq!(git.path, at(link), "{name:?}");
                assert_eq!(git.version.raw, *raw, "{name:?}");
            }
            (Err(GitError::TooOld(version)), Expected::TooOld(raw)) => {
                assert_eq!(version.raw, *raw, "{name:?}");
            }
            // The message names the variable the user has to fix.
            (Err(error @ GitError::BadOverride(_)), Expected::BadOverride) => {
                // The prefix ends at the space, so a renamed variable cannot
                // hide behind a shared prefix such as `CTHULHU`.
                assert!(
                    error
                        .to_string()
                        .starts_with(&format!("{OVERRIDE_VAR} is set to ")),
                    "{name:?}: {error}"
                );
            }
            (Err(GitError::Command { command, .. }), Expected::Failed) => {
                assert_eq!(command, "git --version", "{name:?}");
            }
            (Err(GitError::Rejected { command, reason }), Expected::Rejected) => {
                assert_eq!(command, "git --version", "{name:?}");
                assert!(
                    reason
                        .starts_with("unrecognized version output: this is not git version output"),
                    "{name:?}: {reason}"
                );
            }
            (result, expected) => panic!("{name:?}: expected {expected:?}, got {result:?}"),
        }
    }
}

const CHILD_PATH: &str = "CTHULHU_IT_DECOY_PATH";

/// A relative `CTHULHU_GIT` names the file in the working directory, with or
/// without a slash, even when a bare `git` would be found on `PATH`. It is
/// kept absolute, so commands that run inside a repository run the same file.
/// The working directory belongs to the child, never to this process.
#[test]
fn relative_override_runs_the_git_in_the_working_directory() {
    let tmp = TempDir::with_prefix("cthulhu-discover-").expect("temp dir");
    let cwd = tmp.path().join("cwd");
    let decoy = tmp.path().join("path");
    fake_git(&cwd.join("git"), "2.43.0", "");
    fake_git(&decoy.join("git"), "2.40.0", "");
    let mut path = OsString::from(&decoy);
    path.push(":/usr/bin:/bin");
    run_child("discover::relative_override_child", |child| {
        child
            .current_dir(&cwd)
            .env("PATH", path)
            .env(CHILD_PATH, &decoy);
    });
}

#[test]
#[ignore = "run by relative_override_runs_the_git_in_the_working_directory"]
fn relative_override_child() {
    let Some(decoy) = env::var_os(CHILD_PATH) else {
        return;
    };
    let cwd = env::current_dir().expect("working directory");
    for case in ["git", "./git"] {
        let git = discover_with(&DiscoverInputs {
            override_path: Some(case.into()),
            path_var: Some(decoy.clone()),
            exe_name: "git",
            fallbacks: Vec::new(),
            skip_paths: Vec::new(),
        })
        .expect(case);
        assert_eq!(git.path, cwd.join("git"), "{case:?}: left relative");
        assert_eq!(git.version.raw, "2.43.0", "{case:?}: ran the git on PATH");
    }
}
