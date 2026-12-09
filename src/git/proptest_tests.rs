//! Property tests for git output parsers.
//!
//! Nothing in this module spawns git. Each property runs 64 cases. Inputs are
//! capped (byte strings at `0..4096`) so the suite stays a fast fuzz harness.

use std::path::Path;
use std::process::ExitStatus;

use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::exec::{GitError, GitVersion, classify_failure};
use super::log::{SHORT_OID_LEN, short_oid};

fn status_raw(raw: i32) -> ExitStatus {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        ExitStatus::from_raw(raw)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::ExitStatusExt;
        ExitStatus::from_raw(raw as u32)
    }
}

fn proptest_config() -> ProptestConfig {
    ProptestConfig {
        cases: 64,
        failure_persistence: Some(Box::new(FileFailurePersistence::Off)),
        ..ProptestConfig::default()
    }
}

fn arb_text(max_chars: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(any::<char>(), 0..=max_chars)
        .prop_map(|chars| chars.into_iter().collect())
}

fn arb_version_input() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => arb_text(128),
        2 => arb_text(64).prop_map(|suffix| format!("git version {suffix}")),
        2 => (0u32..20_000, 0u32..20_000, 0u32..20_000, arb_text(12)).prop_map(
            |(major, minor, patch, suffix)| format!("git version {major}.{minor}.{patch}{suffix}")
        ),
        1 => prop::collection::vec(prop::char::range('0', '9'), 10..20).prop_map(|digits| {
            let digits: String = digits.into_iter().collect();
            format!("git version {digits}.{digits}.0")
        }),
    ]
}

fn arb_stderr() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => arb_text(160),
        1 => prop::collection::vec(any::<u8>(), 0..4096).prop_map(|bytes| {
            String::from_utf8_lossy(&bytes).into_owned()
        }),
        2 => arb_text(80).prop_map(|text| format!("{text}not a git repository{text}")),
        2 => (arb_text(48), arb_text(48)).prop_map(|(path, tail)| {
            format!("fatal: detected dubious ownership in repository at '{path}'\n{tail}")
        }),
        1 => Just(
            "fatal: not a git repository (or any of the parent directories): .git".to_owned(),
        ),
    ]
}

fn line_is_not_a_repository(stderr: &str) -> bool {
    stderr.lines().any(|line| {
        let line = line.trim_start().to_ascii_lowercase();
        line.starts_with("fatal: not a git repository")
            || line.starts_with("fatal: gitfile does not point to a valid repository")
    })
}

proptest! {
    #![proptest_config(proptest_config())]

    #[test]
    fn git_version_parse_never_panics_and_matches_numeric_prefix(
        input in arb_version_input(),
        numbers in (0u32..4, 0u32..60, 0u32..10),
        suffix in prop::sample::select(&[
            "", ".windows.1", " (Apple Git-154)", "-rc0", "-RC2", "-alpha", "-beta2", "-pre1",
        ][..]),
    ) {
        if let Some(parsed) = GitVersion::parse(&input) {
            assert_eq!(parsed.numbers(), (parsed.major, parsed.minor, parsed.patch));
            assert_ne!(parsed.raw, "");
            assert_eq!(parsed.raw.trim(), parsed.raw);
            assert_eq!(parsed.to_string(), parsed.raw);
        }
        // Versions around the floor, with the suffixes real builds print.
        let (major, minor, patch) = numbers;
        let line = format!("git version {major}.{minor}.{patch}{suffix}");
        let parsed = GitVersion::parse(&line).expect("version");
        assert_eq!(parsed.numbers(), numbers, "{line:?}");
        let prerelease = suffix.starts_with('-');
        assert_eq!(parsed.is_supported(), numbers >= (2, 15, 0) && !prerelease, "{line:?}");
    }

    #[test]
    fn short_oid_is_a_char_safe_prefix(text in arb_text(80)) {
        let got = short_oid(&text);
        assert!(text.starts_with(got));
        let end = SHORT_OID_LEN.min(text.len());
        if text.is_char_boundary(end) {
            assert_eq!(got, &text[..end]);
            assert_eq!(got.len(), end);
        }
    }

    #[test]
    fn classify_failure_never_panics(
        cwd in arb_text(80),
        args in prop::collection::vec(arb_text(24), 0..6),
        status_bits in any::<i32>(),
        stderr in arb_stderr(),
    ) {
        let cwd_path = Path::new(&cwd);
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let status = status_raw(status_bits);
        let error = classify_failure(cwd_path, &arg_refs, status, &stderr);
        let rendered = error.to_string();
        assert_ne!(rendered, "");

        if line_is_not_a_repository(&stderr) {
            match &error {
                GitError::NotARepository(path) => {
                    assert_eq!(path, cwd_path);
                    if !cwd.is_empty() {
                        assert!(rendered.contains(&cwd_path.display().to_string()));
                    }
                }
                other => panic!("expected NotARepository, got {other:?}"),
            }
        } else if stderr.contains("detected dubious ownership") {
            let GitError::UnsafeRepository(path) = &error else {
                panic!("expected UnsafeRepository, got {error:?}");
            };
            // A path git did not find by walking up from cwd is replaced by
            // cwd. On this platform that means an absolute ancestor, or cwd.
            assert!(
                path == cwd_path || (path.is_absolute() && cwd_path.starts_with(path)),
                "path {} is neither cwd nor a directory that contains it",
                path.display()
            );
            if !path.as_os_str().is_empty() {
                assert!(rendered.contains(&path.display().to_string()));
            }
        } else {
            match &error {
                GitError::Command {
                    command,
                    status: got_status,
                    stderr: got_stderr,
                } => {
                    assert_eq!(got_status.to_string(), status.to_string());
                    assert_eq!(got_stderr, &stderr);
                    assert_eq!(command, &format!("git {}", args.join(" ")));
                }
                other => panic!("expected Command, got {other:?}"),
            }
        }
    }
}

/// A cut at 12 bytes inside a character keeps the characters before it.
#[test]
fn short_oid_never_splits_a_character() {
    let oid = format!("{}é", "a".repeat(11));
    assert!(!oid.is_char_boundary(SHORT_OID_LEN));
    for text in [oid.clone(), format!("{oid}{}", "z".repeat(100))] {
        assert_eq!(short_oid(&text), "a".repeat(11), "{text:?}");
    }
}

/// An apostrophe in the path is escaped in git's suggested command as `'\''`.
#[test]
fn dubious_ownership_apostrophe_keeps_the_path() {
    let (root, cwd, quoted) = if cfg!(windows) {
        (
            "C:/srv/o'brien/repo",
            "C:/srv/o'brien/repo/src",
            "safe.directory 'C:/srv/o'\\''brien/repo'",
        )
    } else {
        (
            "/srv/o'brien/repo",
            "/srv/o'brien/repo/src",
            "safe.directory '/srv/o'\\''brien/repo'",
        )
    };
    let stderr = format!(
        "fatal: detected dubious ownership in repository at '{root}'\n\
         To add an exception for this directory, call:\n\n\
         \tgit config --global --add {quoted}"
    );
    let error = classify_failure(
        Path::new(cwd),
        &["rev-parse", "--show-toplevel"],
        status_raw(128),
        &stderr,
    );
    let GitError::UnsafeRepository(path) = &error else {
        panic!("expected UnsafeRepository, got {error:?}");
    };
    assert_eq!(path, Path::new(root));
    let rendered = error.to_string();
    assert!(rendered.contains("brien"), "{rendered}");
    assert!(rendered.contains(quoted), "{rendered}");
}
