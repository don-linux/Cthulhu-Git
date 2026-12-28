//! Work done off the UI thread: one result, or one that comes in parts.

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
/// start. A [`Task::stream`] also ends like this after its last part.
#[derive(Debug)]
pub struct Stopped;

/// The worker's end of the channel. Dropping it lets the sender go, then asks
/// for a repaint, so the frame it wakes finds the answer or [`Stopped`].
pub struct Wake<T> {
    sender: Option<mpsc::Sender<T>>,
    ctx: Context,
}

impl<T> Wake<T> {
    /// Sends one part and asks for the frame that shows it. `false` once the
    /// task was dropped: nobody waits for the rest, so the worker stops.
    pub fn part(&self, value: T) -> bool {
        let sent = self.send(value);
        if sent {
            self.ctx.request_repaint();
        }
        sent
    }

    fn send(&self, value: T) -> bool {
        self.sender
            .as_ref()
            .is_some_and(|sender| sender.send(value).is_ok())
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
        // Dropping the `Wake` asks for the repaint.
        Self::stream(ctx, move |wake| {
            wake.send(work());
        })
    }

    /// Work that answers with [`Wake::part`] as it goes. Dropping a task does
    /// not stop its thread: the work has to look at what `part` returns.
    pub fn stream(ctx: &Context, work: impl FnOnce(&Wake<T>) + Send + 'static) -> Self {
        let (sender, receiver) = mpsc::channel();
        let wake = Wake {
            sender: Some(sender),
            ctx: ctx.clone(),
        };
        let _ = thread::Builder::new()
            .name("task".to_owned())
            .spawn(move || work(&wake));
        Self::from_receiver(receiver)
    }
}

impl<T> Task<T> {
    /// Finishes with the value sent on `receiver`, and stops when every sender
    /// is dropped without sending one.
    pub fn from_receiver(receiver: Receiver<T>) -> Self {
        Self { receiver }
    }

    /// `None` while the work runs. Drop the task once this returns `Some`, or
    /// for a [`stream`](Self::stream), once it returns the last part.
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

    #[test]
    fn each_part_wakes_the_window_until_the_task_is_dropped() {
        const LIMIT: Duration = Duration::from_secs(10);
        let ctx = Context::default();
        let (woke, wakes) = mpsc::channel();
        ctx.set_request_repaint_callback(move |_| {
            let _ = woke.send(());
        });
        let (ask, asked) = mpsc::channel();
        let (said, waited_for) = mpsc::channel();
        let task = Task::stream(&ctx, move |wake| {
            while asked.recv().is_ok() {
                let _ = said.send(wake.part("part"));
            }
        });
        ask.send(()).expect("the worker runs");
        wakes.recv_timeout(LIMIT).expect("a repaint after the part");
        assert!(matches!(task.poll(), Some(Ok("part"))));
        assert_eq!(waited_for.recv_timeout(LIMIT), Ok(true));
        drop(task);
        ask.send(()).expect("the worker runs");
        assert_eq!(waited_for.recv_timeout(LIMIT), Ok(false), "nobody waits");
    }
}
