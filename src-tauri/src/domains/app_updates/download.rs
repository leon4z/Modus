// Purpose: Keep a download from waiting forever, and let the user stop it.

use futures_util::future::{select, Either};
use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::watch;

/// A download has to bring this much in every window. There is no limit on the whole download, which
/// would stop a slow connection that still gets there. 5 KB a second takes 40 minutes for the package.
pub const WINDOW: Duration = Duration::from_secs(30);
pub const LEAST_IN_WINDOW: u64 = 150_000;

/// The user can stop an update until the package is there. Each one has a number, so that a request
/// that arrives before its update, or after it, never stops another.
#[derive(Default)]
pub struct Stop(watch::Sender<u64>);

impl Stop {
    pub fn ask(&self, attempt: u64) {
        self.0.send_replace(attempt);
    }

    /// `None` when the user stopped it first. The work is dropped then, which closes its connection.
    pub async fn or<T>(&self, attempt: u64, work: impl Future<Output = T>) -> Option<T> {
        let mut asked = self.0.subscribe();
        let stopped = async move {
            let _ = asked.wait_for(|stopped| *stopped == attempt).await;
        };
        match select(pin!(stopped), pin!(work)).await {
            Either::Left(_) => None,
            Either::Right((done, _)) => Some(done),
        }
    }
}

/// `None` when a whole window brought less than `least`.
pub async fn while_moving<T>(
    download: impl Future<Output = T>,
    received: &AtomicU64,
    window: Duration,
    least: u64,
) -> Option<T> {
    let mut download = pin!(download);
    let mut before = 0;
    loop {
        if let Ok(done) = tokio::time::timeout(window, download.as_mut()).await {
            return Some(done);
        }
        let now = received.load(Ordering::Relaxed);
        if now - before < least {
            return None;
        }
        before = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::pending;

    const TICK: Duration = Duration::from_millis(20);

    /// Brings `size` bytes every tick.
    async fn bring(received: &AtomicU64, size: u64, ticks: usize) -> &'static str {
        for _ in 0..ticks {
            tokio::time::sleep(TICK).await;
            received.fetch_add(size, Ordering::Relaxed);
        }
        "done"
    }

    #[test]
    fn only_a_download_that_hardly_moves_is_given_up() {
        tauri::async_runtime::block_on(async {
            let run = |size, ticks| async move {
                let received = AtomicU64::new(0);
                while_moving(bring(&received, size, ticks), &received, TICK * 5, 100).await
            };
            // Longer than several windows, and still fine.
            assert_eq!(run(1000, 20).await, Some("done"));
            assert_eq!(run(1, 1000).await, None);
            let silent = while_moving(pending::<()>(), &AtomicU64::new(0), TICK, 1).await;
            assert_eq!(silent, None);
            // It may also stop halfway.
            let received = AtomicU64::new(0);
            let halfway = async {
                bring(&received, 1000, 8).await;
                pending::<()>().await
            };
            assert_eq!(while_moving(halfway, &received, TICK * 5, 100).await, None);
        });
    }

    #[test]
    fn stopping_reaches_its_own_update_in_any_order() {
        tauri::async_runtime::block_on(async {
            let stop = Stop::default();
            // The click may arrive before the update does.
            stop.ask(1);
            assert_eq!(stop.or(1, pending::<()>()).await, None);
            assert_eq!(stop.or(2, async { "done" }).await, Some("done"));

            let click = async {
                tokio::time::sleep(TICK).await;
                stop.ask(3);
            };
            let (stopped, ()) = futures_util::future::join(stop.or(3, pending::<()>()), click).await;
            assert_eq!(stopped, None);
        });
    }
}
