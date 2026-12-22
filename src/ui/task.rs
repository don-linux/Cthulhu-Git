//! One result computed off the UI thread.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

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
/// for a repaint, so the frame it wakes finds the answer or [`Stopped`].
struct Wake<T> {
    sender: Option<mpsc::Sender<T>>,
    ctx: Context,
}

impl<T> Wake<T> {
    fn send(&self, value: T) {
        if let Some(sender) = &self.sender {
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
        let _ = thread::Builder::new()
            .name("task".to_owned())
            .spawn(move || wake.send(work()));
        Self::from_receiver(receiver)
    }
}

impl<T> Task<T> {
    /// Finishes with the value sent on `receiver`, and stops when every sender
    /// is dropped without sending one.
    pub fn from_receiver(receiver: Receiver<T>) -> Self {
        Self { receiver }
    }

    /// `None` while the work runs. Drop the task once this returns `Some`.
    pub fn poll(&self) -> Option<Result<T, Stopped>> {
        self.wait(Duration::ZERO)
    }

    /// Like [`poll`](Self::poll), after giving the work up to `limit` to end.
    pub fn wait(&self, limit: Duration) -> Option<Result<T, Stopped>> {
        match self.receiver.recv_timeout(limit) {
            Ok(value) => Some(Ok(value)),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err(Stopped)),
        }
    }
}

#[cfg(test)]
mod tests {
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
