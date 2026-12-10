//! Shared HTTP client construction. The Synaplan address is *pinned*: the client
//! never follows a redirect (a redirect to another host is treated as an error),
//! so pairing and chat cannot be silently bounced to a different server.

use std::future::Future;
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

/// What `future` resolves to, or `None` once `cancel` is set.
///
/// A request is out of reach of Stop until the server has answered with its
/// headers: a server that takes the connection and then says nothing would
/// hold the turn for as long as it likes. The flag is looked at before the
/// future is polled for the first time, so a turn that was stopped while it
/// was prepared sends nothing. Dropping the future ends the request.
pub(crate) async fn unless_cancelled<F>(future: F, cancel: &AtomicBool) -> Option<F::Output>
where
    F: Future,
{
    tokio::pin!(future);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        if let Ok(output) = tokio::time::timeout(CANCEL_POLL, &mut future).await {
            return Some(output);
        }
    }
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

/// A stand-in server on loopback that takes a connection and never answers
/// it. The connection stays open until the sender is dropped.
#[cfg(test)]
pub(crate) fn silent_server() -> (String, std::sync::mpsc::Sender<()>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (over, wait) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let held = listener.accept();
        let _ = wait.recv();
        drop(held);
    });
    (base, over)
}

/// A stand-in server on loopback that answers each request with the next of
/// `replies`, a status and a body, and keeps the bodies it was sent. A `200`
/// is an event stream; anything else is the JSON of a refusal.
#[cfg(test)]
pub(crate) fn scripted_replies(
    replies: Vec<(u16, String)>,
) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = sent.clone();
    std::thread::spawn(move || {
        for (status, answer) in replies {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut data = Vec::new();
            let mut chunk = [0u8; 8192];
            let mut body_start = None;
            while body_start.is_none() {
                let read = stream.read(&mut chunk).unwrap_or(0);
                if read == 0 {
                    break;
                }
                data.extend_from_slice(&chunk[..read]);
                body_start = data
                    .windows(4)
                    .position(|window| window == b"\r\n\r\n")
                    .map(|at| at + 4);
            }
            let Some(body_start) = body_start else {
                continue;
            };
            let head = String::from_utf8_lossy(&data[..body_start]).to_ascii_lowercase();
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .and_then(|value| value.trim().parse::<usize>().ok())
                .unwrap_or(0);
            while data.len() < body_start + length {
                let read = stream.read(&mut chunk).unwrap_or(0);
                if read == 0 {
                    break;
                }
                data.extend_from_slice(&chunk[..read]);
            }
            kept.lock()
                .unwrap()
                .push(String::from_utf8_lossy(&data[body_start..]).into_owned());
            let kind = if status == 200 {
                "text/event-stream"
            } else {
                "application/json"
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} Scripted\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                answer.len(),
                answer
            );
            let _ = stream.flush();
        }
    });
    (base, sent)
}

/// [`scripted_replies`] for a workspace that answers every request: each of
/// `answers` is the event stream of one request.
#[cfg(test)]
pub(crate) fn scripted_server(
    answers: Vec<String>,
) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    scripted_replies(answers.into_iter().map(|answer| (200, answer)).collect())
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
    async fn a_wait_for_an_answer_ends_when_stop_is_pressed() {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(40)).await;
            flag.store(true, Ordering::Relaxed);
        });

        // A request no server ever answers: only Stop can end the wait.
        let waited = tokio::time::timeout(
            Duration::from_secs(5),
            unless_cancelled(std::future::pending::<u8>(), &cancel),
        )
        .await;

        assert_eq!(waited, Ok(None));
    }

    #[tokio::test]
    async fn nothing_is_started_once_stop_is_set() {
        let cancel = AtomicBool::new(true);
        let started = AtomicBool::new(false);

        let answer = unless_cancelled(
            async {
                started.store(true, Ordering::Relaxed);
                7u8
            },
            &cancel,
        )
        .await;

        assert_eq!(answer, None);
        assert!(!started.load(Ordering::Relaxed));
    }

    #[tokio::test]
    async fn a_slow_answer_is_not_lost_while_the_wait_looks_at_the_flag() {
        let cancel = AtomicBool::new(false);

        let answer = unless_cancelled(
            async {
                tokio::time::sleep(CANCEL_POLL * 3).await;
                7u8
            },
            &cancel,
        )
        .await;

        assert_eq!(answer, Some(7));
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
