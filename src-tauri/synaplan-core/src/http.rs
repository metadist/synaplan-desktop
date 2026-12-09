//! Shared HTTP client construction. The Synaplan address is *pinned*: the client
//! never follows a redirect (a redirect to another host is treated as an error),
//! so pairing and chat cannot be silently bounced to a different server.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::{Stream, StreamExt};

/// How often a waiting stream read looks at the Stop flag.
const CANCEL_POLL: Duration = Duration::from_millis(150);

/// Build the shared reqwest client used for pairing and chat.
pub(crate) fn client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .user_agent(concat!("SynaplanDesktop/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// Join a validated base URL and an absolute path (`/api/...`).
pub(crate) fn join(base_url: &str, path: &str) -> String {
    format!("{}{}", base_url.trim_end_matches('/'), path)
}

/// The next item of a response stream, or `None` once `cancel` is set.
///
/// A model that thinks, or a workspace that searches, may send nothing for
/// many seconds. Stop must not wait for the next byte: the flag is looked at
/// while the read waits, not only when a chunk arrives.
pub(crate) async fn next_unless_cancelled<S>(stream: &mut S, cancel: &AtomicBool) -> Option<S::Item>
where
    S: Stream + Unpin,
{
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        // Dropping a `next()` that did not finish loses nothing: the stream
        // keeps what it has read so far.
        if let Ok(item) = tokio::time::timeout(CANCEL_POLL, stream.next()).await {
            return item;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[tokio::test]
    async fn a_waiting_read_ends_when_stop_is_pressed() {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(40)).await;
            flag.store(true, Ordering::Relaxed);
        });

        // A stream that never sends a thing: only Stop can end the wait.
        let mut silent = futures_util::stream::pending::<u8>();
        let waited = tokio::time::timeout(
            Duration::from_secs(5),
            next_unless_cancelled(&mut silent, &cancel),
        )
        .await;

        assert_eq!(waited, Ok(None));
    }

    #[tokio::test]
    async fn items_arrive_in_order_and_the_end_is_the_end() {
        let cancel = AtomicBool::new(false);
        let mut stream = futures_util::stream::iter([1u8, 2, 3]);

        assert_eq!(next_unless_cancelled(&mut stream, &cancel).await, Some(1));
        assert_eq!(next_unless_cancelled(&mut stream, &cancel).await, Some(2));
        assert_eq!(next_unless_cancelled(&mut stream, &cancel).await, Some(3));
        assert_eq!(next_unless_cancelled(&mut stream, &cancel).await, None);
    }

    #[tokio::test]
    async fn nothing_is_read_once_stop_is_set() {
        let cancel = AtomicBool::new(true);
        let mut stream = futures_util::stream::iter([1u8]);

        assert_eq!(next_unless_cancelled(&mut stream, &cancel).await, None);
    }

    #[tokio::test]
    async fn a_slow_item_is_not_lost_while_the_read_waits() {
        let cancel = AtomicBool::new(false);
        // Slower than several looks at the flag.
        let mut slow = Box::pin(futures_util::stream::once(async {
            tokio::time::sleep(CANCEL_POLL * 3).await;
            7u8
        }));

        assert_eq!(next_unless_cancelled(&mut slow, &cancel).await, Some(7));
        assert_eq!(next_unless_cancelled(&mut slow, &cancel).await, None);
    }
}
