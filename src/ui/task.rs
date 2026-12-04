//! One result computed off the UI thread.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use eframe::egui::Context;

/// Work running on its own thread. Dropping the task drops its result, so
/// whoever owns the task decides where a late answer may land.
pub struct Task<T> {
    receiver: Receiver<T>,
}

/// The worker ended without an answer: it panicked, or its thread could not
/// start.
#[derive(Debug)]
pub struct Stopped;

/// The worker's end of the channel. Dropping it lets the sender go, then asks
/// for a repaint, so the frame it wakes finds the answer or [`Stopped`], also
/// after a panic. The order matters: a repaint first could find the channel
/// still open and empty, and nothing would wake the window again.
struct Wake<T> {
    sender: Option<mpsc::Sender<T>>,
    ctx: Context,
}

impl<T> Wake<T> {
    fn send(&self, value: T) {
        if let Some(sender) = &self.sender {
            // Fails only when the task was dropped: nobody waits for it.
            let _ = sender.send(value);
        }
    }
}

impl<T> Drop for Wake<T> {
    fn drop(&mut self) {
        self.sender = None;
        self.ctx.request_repaint();
    }
}

impl<T: Send + 'static> Task<T> {
    pub fn spawn(ctx: &Context, work: impl FnOnce() -> T + Send + 'static) -> Self {
        let (sender, receiver) = mpsc::channel();
        let wake = Wake {
            sender: Some(sender),
            ctx: ctx.clone(),
        };
        // A thread that cannot start drops `wake` here, and the task stops.
        let _ = thread::Builder::new()
            .name("task".to_owned())
            .spawn(move || wake.send(work()));
        Self { receiver }
    }
}

impl<T> Task<T> {
    /// `None` while the work runs. Drop the task once this returns `Some`.
    pub fn poll(&self) -> Option<Result<T, Stopped>> {
        match self.receiver.try_recv() {
            Ok(value) => Some(Ok(value)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Stopped)),
        }
    }
}

/// The job in `slot` and its answer, once the job's `task` has finished; the
/// slot is then empty. A job still running stays in its slot.
pub fn take_finished<J, T>(
    slot: &mut Option<J>,
    task: impl FnOnce(&J) -> &Task<T>,
) -> Option<(J, Result<T, Stopped>)> {
    let done = task(slot.as_ref()?).poll()?;
    slot.take().map(|job| (job, done))
}

/// Test constructors of the private receiver, compiled out of the app.
#[cfg(test)]
impl<T> Task<T> {
    /// A task whose worker answers through the sender: sending finishes it,
    /// dropping the sender stops it.
    pub fn pending() -> (Self, mpsc::Sender<T>) {
        let (sender, receiver) = mpsc::channel();
        (Self { receiver }, sender)
    }

    pub fn ready(value: T) -> Self {
        let (task, sender) = Self::pending();
        let _ = sender.send(value);
        task
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_worker_that_panics_stops_and_wakes_the_window() {
        let ctx = Context::default();
        let (woke, wakes) = mpsc::channel();
        ctx.set_request_repaint_callback(move |_| {
            let _ = woke.send(());
        });
        let task = Task::<()>::spawn(&ctx, || panic!("the work failed"));
        wakes
            .recv_timeout(Duration::from_secs(10))
            .expect("a repaint after the panic");
        assert!(matches!(task.poll(), Some(Err(Stopped))));
    }
}
