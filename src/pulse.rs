//! Hand a blocking channel's waits to a thread of its own.
//!
//! GPUI's background executor runs one poll per worker thread, and a poll that
//! parks in a blocking read parks that worker for as long as the read waits. A
//! window owns eight such streams — the connection pulse, the signal of a
//! second launch and one per followed host — so reading them on the executor
//! takes every worker it has: the shell draws, but the markdown parser, the
//! cursor blink and every other background task queue behind an idle worker
//! forever (R2-2, 2026-12-02: all eight `Worker-*` threads sat inside
//! `pulses.recv()`, and a streamed answer only reached the screen when a
//! pulse freed a worker for a moment).
//!
//! So a `crossbeam` receiver is never awaited on the executor here: one
//! dedicated thread does the blocking read and hands each item over through a
//! futures channel, which a foreground task awaits like any other stream. The
//! thread ends when the sender drops (a closed window drops its connection and
//! hosts) or when the receiving side is gone.

use crossbeam_channel::Receiver;

/// Bridge `rx` into an async stream.
///
/// The returned receiver yields the channel's items in order and ends when the
/// channel's senders are gone. One thread is spent per stream, which is the
/// price of never parking an executor worker on a blocking read.
pub(crate) fn awaitable<T: Send + 'static>(
    rx: Receiver<T>,
) -> futures::channel::mpsc::UnboundedReceiver<T> {
    let (tx, out) = futures::channel::mpsc::unbounded();
    std::thread::Builder::new()
        .name("zenix-pulse".into())
        .spawn(move || {
            while let Ok(item) = rx.recv() {
                if tx.unbounded_send(item).is_err() {
                    break;
                }
            }
        })
        .expect("failed to spawn a pulse bridge thread");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bridged_channel_yields_every_item_in_order() {
        use futures::StreamExt as _;
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut stream = awaitable(rx);
        tx.send(1).unwrap();
        tx.send(2).unwrap();
        tx.send(3).unwrap();
        drop(tx);
        let got: Vec<i32> = futures::executor::block_on(async move {
            let mut got = Vec::new();
            while let Some(item) = stream.next().await {
                got.push(item);
            }
            got
        });
        assert_eq!(got, vec![1, 2, 3]);
    }
}
