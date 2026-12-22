//! The system folder dialog, through `rfd`: File Explorer on Windows, Finder
//! (`NSOpenPanel`) on macOS, and the desktop's own dialog through the XDG
//! Desktop Portal on Linux.

use std::path::{Path, PathBuf};

use eframe::egui;

use super::task::Task;

pub struct FolderPicker {
    choice: Task<Option<PathBuf>>,
}

impl FolderPicker {
    /// The dialog is created here, on the UI thread, and awaited on a worker
    /// thread, as rfd recommends: macOS needs the main thread to create it,
    /// and waiting on the UI thread would freeze the window.
    pub fn open(ctx: &egui::Context, parent: &eframe::Frame, start: Option<&Path>) -> Self {
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title("Open repository")
            .set_parent(parent);
        if let Some(start) = start.filter(|start| start.is_dir()) {
            dialog = dialog.set_directory(start);
        }
        Self::wait(ctx, dialog.pick_folder())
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
