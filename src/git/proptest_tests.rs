//! Property tests for git output parsers.
//!
//! Nothing in this module spawns git. Inputs are capped (byte strings at
//! `0..4096`) so the suite stays a fast fuzz harness.

use std::path::Path;

use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::exec::tests::status_raw;
use super::exec::{GitError, GitVersion, classify_failure};
use super::stage::parse_status;

fn proptest_config() -> ProptestConfig {
    ProptestConfig {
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
        let _ = GitVersion::parse(&input);
        // Versions around the floor, with the suffixes real builds print.
        let (major, minor, patch) = numbers;
        let line = format!("git version {major}.{minor}.{patch}{suffix}");
        let parsed = GitVersion::parse(&line).expect("version");
        prop_assert_eq!(parsed.numbers(), numbers, "{:?}", line);
        let prerelease = suffix.starts_with('-');
        prop_assert_eq!(parsed.is_supported(), numbers >= (2, 15, 0) && !prerelease, "{:?}", line);
    }

    #[test]
    fn a_status_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..4096)) {
        let _ = parse_status(&bytes);
    }

    /// Whatever the names hold, no change is lost and none is listed twice.
    #[test]
    fn a_status_lists_each_path_once(
        rows in prop::collection::btree_map(
            "[^\\x00]{1,12}",
            (prop::sample::select(&b" MTADU?"[..]), prop::sample::select(&b" MTADU?"[..])),
            0..32,
        ),
    ) {
        let mut stdout = Vec::new();
        for (path, (index, work_tree)) in &rows {
            stdout.extend([*index, *work_tree, b' ']);
            stdout.extend(path.bytes());
            stdout.push(0);
        }
        let listed = parse_status(&stdout).expect("well formed");
        let paths: Vec<&str> = listed.iter().map(|change| change.path.as_str()).collect();
        let expected: Vec<&str> = rows.keys().map(String::as_str).collect();
        prop_assert_eq!(paths, expected);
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
        prop_assert!(!rendered.is_empty());

        if line_is_not_a_repository(&stderr) {
            match &error {
                GitError::NotARepository(path) => {
                    prop_assert_eq!(path, cwd_path);
                    if !cwd.is_empty() {
                        prop_assert!(rendered.contains(&cwd_path.display().to_string()));
                    }
                }
                other => prop_assert!(false, "expected NotARepository, got {other:?}"),
            }
        } else if stderr.contains("detected dubious ownership") {
            let GitError::UnsafeRepository(path) = &error else {
                return Err(TestCaseError::fail(format!("expected UnsafeRepository, got {error:?}")));
            };
            // A path git did not find by walking up from cwd is replaced by
            // cwd. On this platform that means an absolute ancestor, or cwd.
            prop_assert!(
                path == cwd_path || (path.is_absolute() && cwd_path.starts_with(path)),
                "path {} is neither cwd nor a directory that contains it",
                path.display()
            );
            if !path.as_os_str().is_empty() {
                prop_assert!(rendered.contains(&path.display().to_string()));
            }
        } else {
            match &error {
                GitError::Command {
                    command,
                    status: got_status,
                    stderr: got_stderr,
                } => {
                    prop_assert_eq!(got_status.to_string(), status.to_string());
                    prop_assert_eq!(got_stderr, &stderr);
                    prop_assert_eq!(command, &format!("git {}", args.join(" ")));
                }
                other => prop_assert!(false, "expected Command, got {other:?}"),
            }
        }
    }
}
