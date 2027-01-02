//! The system folder dialog, through `rfd`: File Explorer on Windows, Finder
//! (`NSOpenPanel`) on macOS, and the desktop's own dialog through the XDG
//! Desktop Portal on Linux.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use eframe::egui;

use super::task::Task;

/// How long the dialog waits to learn whether the folder it would start in
/// is there. A local disk answers at once; a network share that is gone
/// takes many seconds, and the dialog then starts where the system chooses.
const START_WAIT: Duration = Duration::from_millis(500);

pub struct FolderPicker {
    choice: Task<Option<PathBuf>>,
}

impl FolderPicker {
    /// The dialog is created here, on the UI thread, and awaited on a worker
    /// thread, as rfd recommends: macOS needs the main thread to create it,
    /// and waiting on the UI thread would freeze the window.
    ///
    /// Elsewhere rfd shows it from a thread of its own anyway, so the worker
    /// also looks whether `start` is there.
    pub fn open(ctx: &egui::Context, parent: &eframe::Frame, start: Option<&Path>) -> Self {
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Open repository")
            .set_parent(parent);
        let from = move |start: Option<PathBuf>| match start {
            Some(start) => dialog.set_directory(start).pick_folder(),
            None => dialog.pick_folder(),
        };
        if cfg!(target_os = "macos") {
            let start = start.filter(|start| start.is_dir()).map(Path::to_path_buf);
            return Self::wait(ctx, from(start));
        }
        Self::open_beside(ctx, start, Path::is_dir, START_WAIT, from)
    }

    /// Asks `is_dir` about `start` on a worker, for up to `limit`, and then
    /// waits there for the dialog `show` opens.
    fn open_beside<F>(
        ctx: &egui::Context,
        start: Option<&Path>,
        is_dir: impl FnOnce(&Path) -> bool + Send + 'static,
        limit: Duration,
        show: impl FnOnce(Option<PathBuf>) -> F + Send + 'static,
    ) -> Self
    where
        F: Future<Output = Option<rfd::FileHandle>>,
    {
        let start = start.map(Path::to_path_buf);
        let choice = Task::spawn(ctx, move || {
            let start = start.and_then(|start| {
                let (answer, answered) = mpsc::channel();
                let asked = start.clone();
                // Left behind when it is late: nothing can call it off.
                thread::Builder::new()
                    .name("folder-start".to_owned())
                    .spawn(move || answer.send(is_dir(&asked)))
                    .ok()?;
                answered.recv_timeout(limit).ok()?.then_some(start)
            });
            pollster::block_on(show(start)).map(|handle| handle.path().to_path_buf())
        });
        Self { choice }
    }

    /// Waits for the dialog's answer on a worker thread, and repaints when it comes.
    pub fn wait(
        ctx: &egui::Context,
        choice: impl Future<Output = Option<rfd::FileHandle>> + Send + 'static,
    ) -> Self {
        let choice = Task::spawn(ctx, move || {
            pollster::block_on(choice).map(|handle| handle.path().to_path_buf())
        });
        Self { choice }
    }

    /// `None` while the dialog is open, then `Some(folder)`, or `Some(None)`
    /// when the user cancelled or the dialog's worker stopped.
    #[expect(
        clippy::option_option,
        reason = "still choosing, a chosen folder, and a cancelled dialog are three answers"
    )]
    pub fn poll(&self) -> Option<Option<PathBuf>> {
        self.choice.poll().map(|answer| answer.unwrap_or(None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATIENCE: Duration = Duration::from_secs(20);

    /// A share that does not answer holds up neither the window nor, for
    /// long, the dialog.
    #[test]
    fn the_start_folder_is_looked_for_off_the_window_and_not_for_long() {
        let ctx = egui::Context::default();
        let here = PathBuf::from("/repos");
        // (case, whether it is a folder or `None` for no answer, where the
        // dialog starts)
        let cases = [
            ("a folder", Some(true), Some(here.clone())),
            ("gone", Some(false), None),
            ("no answer", None, None),
        ];
        for case @ (_, there, expected) in &cases {
            let (release, held) = mpsc::channel::<()>();
            let (shown, started) = mpsc::channel();
            let there = *there;
            let window = thread::current().id();
            let limit = if there.is_some() {
                PATIENCE
            } else {
                Duration::from_millis(20)
            };
            let picker = FolderPicker::open_beside(
                &ctx,
                Some(&here),
                move |_| {
                    assert_ne!(thread::current().id(), window, "asked on the UI thread");
                    there.unwrap_or_else(|| held.recv().is_ok())
                },
                limit,
                move |start| {
                    let _ = shown.send(start);
                    std::future::ready(None)
                },
            );
            let started = started.recv_timeout(PATIENCE);
            drop(release);
            assert_eq!(started.as_ref(), Ok(expected), "{case:?}");
            assert!(
                matches!(picker.choice.wait(PATIENCE), Some(Ok(None))),
                "{case:?}"
            );
        }
    }
}
