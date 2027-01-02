use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use super::exec::{Git, GitError};

/// Environment variable that pins the git executable and skips the search.
pub const OVERRIDE_VAR: &str = "CTHULHU_GIT";

/// Never `git.cmd` / `git.bat` on Windows: those need a shell to run.
const EXE_NAME: &str = if cfg!(windows) { "git.exe" } else { "git" };

/// Everything the search depends on, so it can be exercised without touching
/// the process environment.
#[derive(Debug, Clone)]
pub struct DiscoverInputs {
    /// `CTHULHU_GIT`; empty counts as unset. When set, nothing else is searched.
    pub override_path: Option<OsString>,
    /// `PATH` as inherited. Its empty and relative entries are skipped.
    pub path_var: Option<OsString>,
    /// `git`, or `git.exe` on Windows.
    pub exe_name: &'static str,
    /// The known install locations, tried after `PATH`.
    pub fallbacks: Vec<PathBuf>,
    /// Absolute executables removed from `PATH` candidates before fallbacks.
    ///
    /// [`DiscoverInputs::from_env`] sets this to `/usr/bin/git` on macOS only.
    /// Finder's `PATH` lists that path first, and without the Command Line
    /// Tools it is an `xcrun` shim that opens the installer and often never
    /// exits. Linux tests set the list explicitly. Matching uses the canonical
    /// path, so a symlink to the same file is dropped too. Fallbacks are not
    /// filtered: the macOS table still appends `/usr/bin/git` when a real
    /// developer git is installed.
    pub skip_paths: Vec<PathBuf>,
}

/// Executables found on disk, in priority order, plus every location looked at.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Candidates {
    pub existing: Vec<PathBuf>,
    pub searched: Vec<PathBuf>,
}

impl DiscoverInputs {
    /// The running process's environment and this OS's install locations.
    /// Tests build the inputs by hand instead.
    pub fn from_env() -> Self {
        Self {
            override_path: env::var_os(OVERRIDE_VAR).filter(|value| !value.is_empty()),
            path_var: env::var_os("PATH"),
            exe_name: EXE_NAME,
            fallbacks: platform_fallbacks(),
            skip_paths: path_skips_from_env(),
        }
    }
}

/// `/usr/bin/git` on macOS. Other platforms leave the list empty so a Linux
/// test can opt in by filling [`DiscoverInputs::skip_paths`] itself.
fn path_skips_from_env() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        vec![PathBuf::from(MACOS_SHIM_GIT)]
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

impl Git {
    /// Finds the system git: `CTHULHU_GIT`, then `PATH`, then well-known install locations.
    /// The one found is kept until its file changes.
    pub fn discover() -> Result<Self, GitError> {
        static KEPT: Kept = Kept::new();
        KEPT.or_search(|| discover_with(&DiscoverInputs::from_env()))
    }
}

/// The last git found. Every action of the window asks for git, and asking
/// the executable for its version costs as much as a short read.
struct Kept(Mutex<Option<(Git, FileStamp)>>);

impl Kept {
    const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// The kept git while its file is the one that was found, or else what
    /// `search` finds. An error is not kept: the next action searches again.
    /// The lock is free during the search, so a git that does not answer
    /// holds up only the action that asked.
    fn or_search(&self, search: impl FnOnce() -> Result<Git, GitError>) -> Result<Git, GitError> {
        let kept = self.slot().clone();
        if let Some((git, stamp)) = kept
            && file_stamp(&git.path) == Some(stamp)
        {
            return Ok(git);
        }
        let git = search()?;
        *self.slot() = file_stamp(&git.path).map(|stamp| (git.clone(), stamp));
        Ok(git)
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<(Git, FileStamp)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Date and size: Nix gives every file the same date.
type FileStamp = (SystemTime, u64);

/// `None` when the file is gone.
fn file_stamp(path: &Path) -> Option<FileStamp> {
    let meta = path.metadata().ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// The first candidate that runs and reports a supported version wins; a
/// candidate that fails `--version` does not stop the search.
pub fn discover_with(inputs: &DiscoverInputs) -> Result<Git, GitError> {
    if let Some(raw) = &inputs.override_path {
        let requested = PathBuf::from(raw);
        // Anchored once, here. Every later command runs in its repository,
        // where `Command` would look a bare `git` up on PATH and a relative
        // `bin/git` up inside the repository. std asks for an absolute program
        // when `current_dir` is set.
        let path = anchored_override(&requested)?;
        return Git::probe(&path).and_then(supported);
    }

    let candidates = find_git_in(inputs);
    let mut too_old = None;
    let mut silent = Vec::new();
    let mut broken = None;

    for candidate in &candidates.existing {
        match Git::probe(candidate) {
            Ok(git) if git.version.is_supported() => return Ok(git),
            Ok(git) => {
                too_old.get_or_insert(git.version);
            }
            Err(GitError::TimedOut { .. }) => silent.push(candidate.clone()),
            Err(error) => {
                broken.get_or_insert((candidate.clone(), error));
            }
        }
    }

    Err(match (too_old, broken) {
        _ if !silent.is_empty() => GitError::NoAnswer(silent),
        (Some(version), _) => GitError::TooOld(version),
        (None, Some((path, error))) => GitError::Broken(path, Box::new(error)),
        (None, None) => GitError::NotFound {
            tried: candidates.searched,
        },
    })
}

/// The override as an absolute path, or [`GitError::BadOverride`] with the
/// path the user set. A relative override is resolved against the directory
/// the process was started in, not against a repository opened later.
fn anchored_override(requested: &Path) -> Result<PathBuf, GitError> {
    match std::path::absolute(requested) {
        Ok(path) if is_executable(&path) => Ok(path),
        _ => Err(GitError::BadOverride(requested.to_path_buf())),
    }
}

fn supported(git: Git) -> Result<Git, GitError> {
    if git.version.is_supported() {
        Ok(git)
    } else {
        Err(GitError::TooOld(git.version))
    }
}

/// Lists executable candidates from `PATH` and the fallbacks, without spawning anything.
///
/// Relative and empty `PATH` entries are skipped: they resolve against the
/// current directory, which would let a repository plant its own `git.exe`.
/// [`DiscoverInputs::skip_paths`] drops PATH entries only. A fallback that
/// names the same file is still searched.
pub(crate) fn find_git_in(inputs: &DiscoverInputs) -> Candidates {
    let from_path = inputs
        .path_var
        .iter()
        .flat_map(env::split_paths)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(inputs.exe_name))
        .filter(|path| !is_skipped_path(path, &inputs.skip_paths));

    let mut candidates = Candidates::default();
    for path in from_path.chain(inputs.fallbacks.iter().cloned()) {
        if candidates.searched.contains(&path) {
            continue;
        }
        if is_executable(&path) {
            candidates.existing.push(path.clone());
        }
        candidates.searched.push(path);
    }
    candidates
}

fn is_skipped_path(path: &Path, skip: &[PathBuf]) -> bool {
    skip.iter().any(|skipped| same_absolute_path(path, skipped))
}

/// Literal equality, then the canonical path so a symlink and its target match.
/// A path that is not absolute matches nothing; one that does not exist matches
/// only literally.
fn same_absolute_path(left: &Path, right: &Path) -> bool {
    if !left.is_absolute() || !right.is_absolute() {
        return false;
    }
    if left == right {
        return true;
    }
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

#[cfg(unix)]
pub(crate) fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
pub(crate) fn is_executable(path: &Path) -> bool {
    path.is_file()
}

const MACOS_HOMEBREW_GIT: &str = "/opt/homebrew/bin/git";
const MACOS_USR_LOCAL_GIT: &str = "/usr/local/bin/git";
const MACOS_MACPORTS_GIT: &str = "/opt/local/bin/git";
const MACOS_CLT_GIT: &str = "/Library/Developer/CommandLineTools/usr/bin/git";
const MACOS_XCODE_GIT: &str = "/Applications/Xcode.app/Contents/Developer/usr/bin/git";
/// The folder `xcode-select -s` chose. Absent until someone chooses one.
const MACOS_SELECTED_GIT: &str = "/var/db/xcode_select_link/usr/bin/git";
const MACOS_SHIM_GIT: &str = "/usr/bin/git";

/// Finder starts the app with a `PATH` that has no Homebrew. `/usr/bin/git`
/// on macOS is a stub that opens the Command Line Tools installer and often
/// never exits, so it is searched only when a real developer git is already
/// installed. MacPorts lives at `/opt/local/bin/git`, after Homebrew and
/// `/usr/local`. The developer copies come in the order `/usr/bin/git` picks
/// from: `DEVELOPER_DIR`, the folder `xcode-select -s` chose, Xcode.app and
/// then the Command Line Tools. `developer_dir` and `exists` are injected so
/// Linux tests can lock the table.
#[cfg_attr(
    all(not(test), not(target_os = "macos")),
    expect(
        dead_code,
        reason = "macOS search paths run on macOS, and tests call them on every OS"
    )
)]
fn macos_fallback_paths(
    developer_dir: Option<OsString>,
    exists: impl Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let always = [MACOS_HOMEBREW_GIT, MACOS_USR_LOCAL_GIT, MACOS_MACPORTS_GIT];
    let mut paths = always.map(PathBuf::from).to_vec();
    // `DEVELOPER_DIR` may name the Xcode app itself or the folder inside it.
    let chosen = developer_dir
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .into_iter()
        .flat_map(|dir| ["usr/bin/git", "Contents/Developer/usr/bin/git"].map(|git| dir.join(git)));
    let known = [MACOS_SELECTED_GIT, MACOS_XCODE_GIT, MACOS_CLT_GIT].map(PathBuf::from);
    paths.extend(chosen.chain(known).filter(|path| exists(path)));
    if paths.len() > always.len() {
        paths.push(PathBuf::from(MACOS_SHIM_GIT));
    }
    paths
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_fallback_paths() -> Vec<PathBuf> {
    ["/usr/bin/git", "/usr/local/bin/git"]
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

#[cfg(target_os = "macos")]
fn platform_fallbacks() -> Vec<PathBuf> {
    macos_fallback_paths(env::var_os("DEVELOPER_DIR"), Path::is_file)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_fallbacks() -> Vec<PathBuf> {
    linux_fallback_paths()
}

/// Git for Windows (machine and per-user installs), Scoop, the 64-bit
/// `ProgramW6432` view, and Chocolatey. GUI apps often start before the
/// installer has updated `PATH`. A relative base is ignored.
#[cfg(windows)]
fn platform_fallbacks() -> Vec<PathBuf> {
    windows_fallback_paths(|name| env::var_os(name))
}

/// Joins each `(env var, relative tail)` whose base is absolute.
///
/// `var` is injected so Linux tests can lock the table, including
/// `ProgramW6432` and Chocolatey, without a Windows `PATH` or a real Git.
#[cfg(any(windows, test))]
fn windows_fallback_paths(var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    const TAILS: &[(&str, &str)] = &[
        ("ProgramFiles", r"Git\cmd\git.exe"),
        ("ProgramFiles", r"Git\bin\git.exe"),
        ("ProgramFiles(x86)", r"Git\cmd\git.exe"),
        ("LOCALAPPDATA", r"Programs\Git\cmd\git.exe"),
        ("USERPROFILE", r"scoop\shims\git.exe"),
        ("ProgramW6432", r"Git\cmd\git.exe"),
        ("ProgramData", r"chocolatey\bin\git.exe"),
    ];
    TAILS
        .iter()
        .filter_map(|(key, tail)| {
            let base = PathBuf::from(var(key)?);
            base.is_absolute().then(|| base.join(tail))
        })
        .collect()
}

#[cfg(not(any(unix, windows)))]
fn platform_fallbacks() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
#[path = "../../tests/common/discover_inputs.rs"]
mod test_inputs;

#[cfg(test)]
mod tests {
    use super::test_inputs::inputs;
    use super::*;
    use crate::git::exec::GitVersion;
    use crate::git::test_executable::write_executable;
    use tempfile::TempDir;

    #[test]
    fn missing_override_is_reported_before_searching() {
        let mut inputs = inputs(&[], Vec::new());
        inputs.override_path = Some("/no/such/cthulhu-git".into());
        let error = discover_with(&inputs).expect_err("missing override");
        assert!(
            matches!(error, GitError::BadOverride(path) if path == Path::new("/no/such/cthulhu-git"))
        );
    }

    /// An upgrade replaces the file, an uninstall removes it, and a git that
    /// was missing may be installed while the window is open.
    #[test]
    fn a_git_is_searched_again_only_when_its_file_changed_or_none_was_found() {
        enum Then {
            Nothing,
            Touched,
            Resized,
            Removed,
        }
        // (case, what the first search finds, what happens to its file,
        // whether the second call searches)
        let cases = [
            ("the same file", true, Then::Nothing, false),
            ("a newer date", true, Then::Touched, true),
            ("the same date, another size", true, Then::Resized, true),
            ("no file", true, Then::Removed, true),
            ("no git the first time", false, Then::Nothing, true),
        ];
        for (case, found, then, searches) in cases {
            let dir = TempDir::with_prefix("cthulhu-kept-git-").expect("temp dir");
            let path = dir.path().join("git");
            std::fs::write(&path, "old").expect("git file");
            let git = |raw: &str| Git {
                path: path.clone(),
                version: GitVersion::parse(raw).expect("version"),
            };
            let kept = Kept::new();
            let first = kept.or_search(|| {
                found
                    .then(|| git("git version 2.20.0"))
                    .ok_or(GitError::NotFound { tried: Vec::new() })
            });
            assert_eq!(first.is_ok(), found, "{case:?}");

            let date = file_stamp(&path).expect("stamp").0;
            let set_date = |date| {
                std::fs::File::options()
                    .write(true)
                    .open(&path)
                    .and_then(|file| file.set_modified(date))
                    .expect("set the date");
            };
            match then {
                Then::Nothing => {}
                Then::Touched => set_date(date + std::time::Duration::from_secs(60)),
                Then::Resized => {
                    std::fs::write(&path, "a longer file").expect("git file");
                    set_date(date);
                }
                Then::Removed => std::fs::remove_file(&path).expect("remove git"),
            }
            let mut searched = false;
            let second = kept
                .or_search(|| {
                    searched = true;
                    Ok(git("git version 2.50.0"))
                })
                .expect("second call");
            assert_eq!(searched, searches, "{case:?}");
            assert_eq!(second.version.minor == 50, searches, "{case:?}");
        }
    }

    #[test]
    fn override_pointing_to_a_directory_is_rejected() {
        let dir = TempDir::with_prefix("cthulhu-override-").expect("temp dir");
        let mut inputs = inputs(&[], Vec::new());
        inputs.override_path = Some(dir.path().into());
        let error = discover_with(&inputs).expect_err("directory is not git");
        assert!(matches!(error, GitError::BadOverride(path) if path == dir.path()));
    }

    /// A relative override is resolved against the process directory. Commands
    /// later run inside the repository, so the stored program has to be absolute.
    #[test]
    fn a_relative_override_is_anchored_to_the_process_directory() {
        // Under the process directory, including on Windows, where a temp
        // folder on another drive cannot be written as a relative path.
        let dir = env::current_dir()
            .expect("cwd")
            .join("target/cthulhu-override-rel");
        let _cleanup = RemoveDir(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let name = if cfg!(windows) { "git.exe" } else { "git" };
        let program = dir.join(name);
        write_executable(&program, "#!/bin/sh\nprintf '%s\\n' 'git version 2.43.0'\n");

        let relative = PathBuf::from("target/cthulhu-override-rel").join(name);
        assert!(relative.is_relative(), "{}", relative.display());
        let anchored = anchored_override(&relative).expect("executable override");
        assert!(anchored.is_absolute(), "{}", anchored.display());
        assert_eq!(
            std::fs::canonicalize(&anchored).expect("canon override"),
            std::fs::canonicalize(&program).expect("canon program")
        );

        // The program git later runs is that absolute path, not the relative one.
        #[cfg(unix)]
        {
            let mut inputs = inputs(&[], Vec::new());
            inputs.override_path = Some(relative.clone().into());
            let git = discover_with(&inputs).expect("relative override runs");
            assert!(git.path.is_absolute());
            assert_eq!(
                std::fs::canonicalize(&git.path).expect("canon stored"),
                std::fs::canonicalize(&program).expect("canon program")
            );
        }

        // The path the error reports is the one the user set, not the anchor.
        let missing = PathBuf::from("no-such-cthulhu-git");
        let error = anchored_override(&missing).expect_err("missing relative override");
        assert!(matches!(error, GitError::BadOverride(path) if path == missing));
    }

    struct RemoveDir<'a>(&'a Path);

    impl Drop for RemoveDir<'_> {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0);
        }
    }

    #[test]
    fn relative_and_empty_path_entries_are_not_searched() {
        // `/usr/bin` is not absolute on Windows, so the one absolute entry has
        // to be a path this platform actually treats as absolute.
        let absolute = if cfg!(windows) {
            PathBuf::from(r"C:\Program Files\Git\cmd")
        } else {
            PathBuf::from("/usr/bin")
        };
        let mut path_var = env::join_paths([
            Path::new("."),
            Path::new(""),
            Path::new("bin"),
            absolute.as_path(),
        ])
        .expect("PATH");
        // Unquoting must not turn a quoted relative entry into a searched one.
        // `join_paths` refuses a quote on Windows, so it is appended by hand.
        path_var.push(if cfg!(windows) {
            ";\"bin\""
        } else {
            ":\"bin\""
        });
        let inputs = DiscoverInputs {
            override_path: None,
            path_var: Some(path_var),
            exe_name: "git",
            fallbacks: Vec::new(),
            skip_paths: Vec::new(),
        };
        let searched = find_git_in(&inputs).searched;
        assert_eq!(searched, vec![absolute.join("git")]);
    }

    #[test]
    fn duplicate_locations_are_searched_once() {
        let inputs = inputs(
            &[Path::new("/opt/a"), Path::new("/opt/a")],
            vec![PathBuf::from("/opt/a/git")],
        );
        assert_eq!(
            find_git_in(&inputs).searched,
            vec![PathBuf::from("/opt/a/git")]
        );
    }

    /// The window shows the message, so it names every place it looked, and
    /// no list at all when there was nowhere to look.
    #[test]
    fn not_found_lists_every_searched_location() {
        let empty = TempDir::with_prefix("cthulhu-empty-").expect("temp dir");
        let fallback = empty.path().join("fallback").join("git");
        // (case, PATH folders, fallbacks, the places named)
        let cases = [
            (
                "a folder and a fallback",
                vec![empty.path()],
                vec![fallback.clone()],
                vec![empty.path().join("git"), fallback.clone()],
            ),
            (
                "no PATH and no fallback",
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ),
        ];
        for (case, dirs, fallbacks, named) in cases {
            let error = discover_with(&inputs(&dirs, fallbacks)).expect_err(case);
            let message = error.to_string();
            let GitError::NotFound { tried } = error else {
                panic!("{case:?}: expected NotFound, got {error:?}");
            };
            assert_eq!(tried, named, "{case:?}");
            assert!(
                message.starts_with("Git was not found."),
                "{case:?}: {message}"
            );
            let list = named
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            if named.is_empty() {
                assert!(!message.contains("Searched"), "{case:?}: {message}");
            } else {
                assert!(
                    message.ends_with(&format!(" Searched: {list}")),
                    "{case:?}: {message}"
                );
            }
        }
    }

    /// A candidate that never answers `--version` is not "Git was not found".
    #[cfg(unix)]
    #[test]
    fn a_version_probe_that_times_out_is_not_a_missing_git() {
        let dir = TempDir::with_prefix("cthulhu-slow-git-").expect("temp dir");
        let program = dir.path().join("git");
        write_executable(&program, "#!/bin/sh\nsleep 30\n");
        let error = discover_with(&inputs(&[dir.path()], Vec::new())).expect_err("slow git");
        match error {
            GitError::NoAnswer(paths) => assert_eq!(paths, vec![program]),
            other => panic!("expected NoAnswer, got {other:?}"),
        }
    }

    /// Home and Settings show a probe failure: what the program said, an
    /// unrecognized answer or the error of one that failed, is cut to the
    /// start of its first line.
    #[cfg(unix)]
    #[test]
    fn what_a_version_probe_said_is_cut_to_its_first_line() {
        let long = "x".repeat(200);
        let kept = "x".repeat(80 - "not a git ".len());
        // (what the program prints, whether it prints it as an error and
        // fails, how the message ends)
        let cases = [
            (
                format!("not a git {long}"),
                false,
                format!("unrecognized version output: not a git {kept}…"),
            ),
            (
                "not a git\nsecond line".to_owned(),
                false,
                "unrecognized version output: not a git".to_owned(),
            ),
            (
                format!("not a git {long}"),
                true,
                format!(": not a git {kept}…"),
            ),
            (
                "not a git\nsecond line".to_owned(),
                true,
                ": not a git".to_owned(),
            ),
        ];
        for case @ (printed, fails, shown) in &cases {
            let dir = TempDir::with_prefix("cthulhu-odd-git-").expect("temp dir");
            let program = dir.path().join("git");
            let script = if *fails {
                format!("#!/bin/sh\nprintf '%s\\n' '{printed}' >&2\nexit 1\n")
            } else {
                format!("#!/bin/sh\nprintf '%s\\n' '{printed}'\n")
            };
            write_executable(&program, &script);
            let mut inputs = inputs(&[], Vec::new());
            inputs.override_path = Some(program.into_os_string());
            let message = discover_with(&inputs).expect_err("odd git").to_string();
            assert!(message.ends_with(shown.as_str()), "{case:?}: {message}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn file_without_execute_bit_is_not_a_candidate() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let tmp = TempDir::with_prefix("cthulhu-exec-bit-").expect("temp dir");
        let plain = tmp.path().join("plain");
        let executable = tmp.path().join("executable");
        for (dir, mode) in [(&plain, 0o644), (&executable, 0o755)] {
            fs::create_dir(dir).expect("dir");
            fs::write(dir.join("git"), "").expect("write");
            fs::set_permissions(dir.join("git"), fs::Permissions::from_mode(mode)).expect("chmod");
        }

        let found = find_git_in(&inputs(&[&plain, &executable], Vec::new()));
        assert_eq!(found.existing, vec![executable.join("git")]);
        assert_eq!(found.searched.len(), 2);
    }

    /// (case, the developer gits that exist, what follows Homebrew,
    /// `/usr/local` and MacPorts).
    #[test]
    fn macos_fallbacks_put_the_xcode_stub_last_and_only_behind_a_developer_git() {
        let cases: [(&str, &[&str], &[&str]); 6] = [
            ("none", &[], &[]),
            (
                "command line tools",
                &[MACOS_CLT_GIT],
                &[MACOS_CLT_GIT, MACOS_SHIM_GIT],
            ),
            (
                "xcode-select under another name",
                &[MACOS_SELECTED_GIT],
                &[MACOS_SELECTED_GIT, MACOS_SHIM_GIT],
            ),
            (
                "Xcode.app",
                &[MACOS_XCODE_GIT],
                &[MACOS_XCODE_GIT, MACOS_SHIM_GIT],
            ),
            (
                "the one xcode-select chose comes before the others",
                &[MACOS_CLT_GIT, MACOS_XCODE_GIT, MACOS_SELECTED_GIT],
                &[
                    MACOS_SELECTED_GIT,
                    MACOS_XCODE_GIT,
                    MACOS_CLT_GIT,
                    MACOS_SHIM_GIT,
                ],
            ),
            (
                "with none chosen, Xcode.app comes before the tools",
                &[MACOS_CLT_GIT, MACOS_XCODE_GIT],
                &[MACOS_XCODE_GIT, MACOS_CLT_GIT, MACOS_SHIM_GIT],
            ),
        ];
        for (case, present, tail) in cases {
            let paths = macos_fallback_paths(None, |path| {
                present.iter().any(|one| path == Path::new(one))
            });
            let expected: Vec<PathBuf> =
                [MACOS_HOMEBREW_GIT, MACOS_USR_LOCAL_GIT, MACOS_MACPORTS_GIT]
                    .iter()
                    .chain(tail)
                    .map(PathBuf::from)
                    .collect();
            assert_eq!(paths, expected, "{case:?}");
        }
    }

    /// `DEVELOPER_DIR` wins over `xcode-select`, as it does for `/usr/bin/git`.
    #[test]
    fn macos_fallbacks_take_an_absolute_developer_dir_first() {
        let app = Path::new(if cfg!(windows) { r"C:\" } else { "/" }).join("Beta.app");
        let inside = app.join("Contents/Developer");
        let git = inside.join("usr/bin/git");
        let relative = Path::new("Beta.app/Contents/Developer");
        // (case, DEVELOPER_DIR, whether its git comes first)
        let cases = [
            ("the developer folder", inside.as_path(), true),
            ("the Xcode app", app.as_path(), true),
            ("a relative folder", relative, false),
            ("empty", Path::new(""), false),
        ];
        for (case, dir, first) in cases {
            let paths = macos_fallback_paths(Some(dir.into()), |path| {
                path == Path::new(MACOS_SELECTED_GIT)
                    || path == git
                    || path == relative.join("usr/bin/git")
                    || path == Path::new("usr/bin/git")
            });
            let mut expected = vec![PathBuf::from(MACOS_SELECTED_GIT)];
            if first {
                expected.insert(0, git.clone());
            }
            expected.push(PathBuf::from(MACOS_SHIM_GIT));
            assert_eq!(paths[3..], expected, "{case:?}");
        }
    }

    /// A desktop launcher can start the app with no `PATH` at all; the
    /// distribution's git is still found where packages install it.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn without_a_path_the_distribution_git_is_still_found() {
        let found = discover_with(&DiscoverInputs {
            override_path: None,
            path_var: None,
            exe_name: "git",
            fallbacks: platform_fallbacks(),
            skip_paths: Vec::new(),
        })
        .expect("git in /usr/bin or /usr/local/bin");
        assert!(
            ["/usr/bin/git", "/usr/local/bin/git"]
                .iter()
                .any(|known| found.path == Path::new(known)),
            "{}",
            found.path.display()
        );
    }

    #[test]
    fn from_env_skips_usr_bin_git_only_on_macos() {
        let skips = path_skips_from_env();
        if cfg!(target_os = "macos") {
            assert_eq!(skips, [Path::new("/usr/bin/git")]);
        } else {
            assert!(skips.is_empty(), "{skips:?}");
        }
    }

    fn touch_executable(dir: &Path, name: &str) -> PathBuf {
        use std::fs;
        fs::create_dir_all(dir).expect("dir");
        let path = dir.join(name);
        fs::write(&path, b"").expect("write");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
        }
        path
    }

    #[test]
    fn skip_paths_drop_a_path_candidate_and_keep_fallbacks() {
        let tmp = TempDir::with_prefix("cthulhu-skip-").expect("temp dir");
        let shim_dir = tmp.path().join("usr").join("bin");
        let shim = touch_executable(&shim_dir, "git");
        let other_dir = tmp.path().join("usr").join("local").join("bin");
        let other = touch_executable(&other_dir, "git");
        let fallback_dir = tmp.path().join("opt").join("homebrew").join("bin");
        let fallback = touch_executable(&fallback_dir, "git");
        let bare_dir = tmp.path().join("bin");
        std::fs::create_dir_all(&bare_dir).expect("dir");

        // Only the skipped file drops out: another PATH entry is still a
        // candidate, and a folder without git is still named as searched.
        let mut skipped = inputs(&[&shim_dir, &bare_dir, &other_dir], vec![fallback.clone()]);
        skipped.skip_paths = vec![shim.clone()];
        let found = find_git_in(&skipped);
        assert_eq!(found.existing, vec![other.clone(), fallback.clone()]);
        assert_eq!(
            found.searched,
            vec![bare_dir.join("git"), other, fallback.clone()],
            "skipped PATH entry was still searched, or another was not"
        );

        let kept = DiscoverInputs {
            override_path: None,
            path_var: None,
            exe_name: "git",
            fallbacks: vec![shim.clone()],
            skip_paths: vec![shim.clone()],
        };
        assert_eq!(
            find_git_in(&kept).existing,
            vec![shim],
            "fallbacks must still be able to name the shim"
        );
    }

    #[cfg(unix)]
    #[test]
    fn skip_paths_match_a_symlink_to_the_canonical_file() {
        use std::os::unix::fs::symlink;

        let tmp = TempDir::with_prefix("cthulhu-skip-link-").expect("temp dir");
        let real_dir = tmp.path().join("real");
        let real = touch_executable(&real_dir, "git");
        let link_dir = tmp.path().join("link");
        std::fs::create_dir(&link_dir).expect("link dir");
        let link = link_dir.join("git");
        symlink(&real, &link).expect("symlink");

        let mut inputs = inputs(&[&link_dir], Vec::new());
        inputs.skip_paths = vec![real];
        let found = find_git_in(&inputs);
        assert!(
            found.existing.is_empty(),
            "symlink to a skipped git was a candidate: {:?}",
            found.existing
        );
        assert!(found.searched.is_empty(), "{:?}", found.searched);
    }

    #[test]
    fn windows_fallbacks_cover_every_installer_and_skip_a_relative_base() {
        let base = |name: &str| Path::new(if cfg!(windows) { r"C:\" } else { "/" }).join(name);
        let program_files =
            [r"Git\cmd\git.exe", r"Git\bin\git.exe"].map(|tail| base("ProgramFiles").join(tail));
        let others = [
            ("ProgramFiles(x86)", r"Git\cmd\git.exe"),
            ("LOCALAPPDATA", r"Programs\Git\cmd\git.exe"),
            ("USERPROFILE", r"scoop\shims\git.exe"),
            ("ProgramW6432", r"Git\cmd\git.exe"),
            ("ProgramData", r"chocolatey\bin\git.exe"),
        ]
        .map(|(key, tail)| base(key).join(tail));
        // (what ProgramFiles holds, the paths searched under it)
        let cases = [
            (Some(base("ProgramFiles")), &program_files[..]),
            (Some(PathBuf::from("not-absolute")), &[]),
            (None, &[]),
        ];
        for (value, under_it) in cases {
            let paths = windows_fallback_paths(|key| match key {
                "ProgramFiles" => value.clone().map(OsString::from),
                _ => Some(base(key).into()),
            });
            assert_eq!(paths, [under_it, &others].concat(), "{value:?}");
        }
    }
}
