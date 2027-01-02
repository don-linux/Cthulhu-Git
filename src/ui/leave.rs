//! The question before the user leaves a repository, or closes the window,
//! while something still runs there. What counts as running is answered
//! elsewhere, for each system: [`terminal::is_busy`]. A command of the window
//! counts only when quitting: Home and the folder button wait for it.

use std::path::PathBuf;

use eframe::egui::{self, Align, Label, Layout, RichText, Vec2, ViewportCommand};

use super::theme::{self, Palette};
use super::{CthulhuApp, Screen, SyncKind, terminal, widgets};

/// Where the user is going.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leave {
    Home,
    /// Another repository, chosen in the folder dialog.
    Open(PathBuf),
    Quit,
}

/// What leaving would stop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Running {
    terminal: bool,
    command: Option<SyncKind>,
}

impl Running {
    fn any(self) -> bool {
        self != Self::default()
    }
}

#[derive(Default)]
pub struct Leaving {
    asked: Option<Leave>,
    /// The user agreed to close the window, so the next request goes through.
    quitting: bool,
}

const ASK_SIZE: Vec2 = Vec2::new(440.0, 150.0);

/// The title, what would stop, and the words that stay and that leave.
fn words(leave: &Leave, running: Running) -> (&'static str, String, &'static str, &'static str) {
    let (title, mut stay, mut go) = match leave {
        Leave::Home | Leave::Open(_) => ("Leave this repository?", "Stay", "Leave anyway"),
        Leave::Quit => ("Quit Cthulhu Git?", "Stay", "Quit anyway"),
    };
    let mut said = Vec::new();
    if let Some(command) = running.command {
        let what = match command {
            SyncKind::Fetch => "A fetch",
            SyncKind::Pull => "A pull",
            SyncKind::Checkout => "A branch switch",
            SyncKind::DeleteBranch => "The deletion of a branch",
            SyncKind::Commit => "A commit",
            SyncKind::Restore => "Putting back the staged files",
        };
        said.push(format!(
            "{what} is still running. You can wait for it, or stop it and quit."
        ));
        (stay, go) = ("Wait", "Stop and quit");
    }
    if running.terminal {
        said.push(
            "A program is still running in the terminal. Leaving stops it, and unsaved work in it may be lost."
                .to_owned(),
        );
    }
    (title, said.join("\n"), stay, go)
}

/// `Some(true)` to leave, `Some(false)` to stay.
fn ask(ctx: &egui::Context, leave: &Leave, running: Running, palette: &Palette) -> Option<bool> {
    let (title, said, stay, go) = words(leave, running);
    let mut answer = None;
    let response = widgets::modal(ctx, "leave", palette, ASK_SIZE, |ui| {
        ui.add(Label::new(RichText::new(title).strong().size(18.0).color(palette.text)).truncate());
        ui.label(RichText::new(said).color(palette.text));
        ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
            ui.horizontal(|ui| {
                if ui.button(stay).clicked() {
                    answer = Some(false);
                }
                if ui.button(RichText::new(go).color(palette.error)).clicked() {
                    answer = Some(true);
                }
            });
        });
    });
    answer.or_else(|| response.should_close().then_some(false))
}

impl CthulhuApp {
    fn running(&self, leave: &Leave) -> Running {
        let Screen::Repo(repo) = &self.screen else {
            return Running::default();
        };
        Running {
            terminal: terminal::is_busy(repo.terminal.as_ref()),
            // Closing waits for what was staged to go back.
            command: self
                .sync_for_open_repo()
                .filter(|&kind| *leave == Leave::Quit && kind != SyncKind::Restore),
        }
    }

    /// Leaves now, or asks first when that would stop something.
    pub(super) fn leave(&mut self, ctx: &egui::Context, leave: Leave) {
        if self.running(&leave).any() {
            self.leaving.asked = Some(leave);
        } else {
            self.leave_now(ctx, leave);
        }
    }

    fn leave_now(&mut self, ctx: &egui::Context, leave: Leave) {
        match leave {
            Leave::Home => self.go_home(),
            Leave::Open(path) => self.open(ctx, path, false),
            Leave::Quit => {
                if let Some(job) = &self.sync_job {
                    job.cancel.cancel();
                }
                self.leaving.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    /// Holds back a request to close the window while there is something to
    /// ask about, and draws the question.
    pub(super) fn poll_leaving(&mut self, ctx: &egui::Context) {
        if !self.leaving.quitting
            && ctx.input(|input| input.viewport().close_requested())
            && self.running(&Leave::Quit).any()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.leaving.asked = Some(Leave::Quit);
        }
        let Some(leave) = self.leaving.asked.clone() else {
            return;
        };
        let running = self.running(&leave);
        // What ran has ended meanwhile. The window stays, so the user sees
        // how it ended: a commit may have failed.
        if !running.any() {
            self.leaving.asked = None;
            return;
        }
        if let Screen::Repo(repo) = &mut self.screen {
            terminal::surrender_focus(ctx, &mut repo.terminal, repo.view_id);
        }
        let palette = theme::current(ctx).palette;
        if let Some(go) = ask(ctx, &leave, running, &palette) {
            self.leaving.asked = None;
            if go {
                self.leave_now(ctx, leave);
            }
        }
    }
}
