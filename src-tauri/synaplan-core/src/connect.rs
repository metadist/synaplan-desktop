//! Connect from the browser.
//!
//! A fresh install has no key. Instead of asking the person to copy a pairing
//! code, the app opens the Synaplan web page. There they sign in — or create
//! an account and choose a plan — and press "Connect this computer". The page
//! then sends the browser to this computer's loopback address with a one-time
//! pairing code, and the app exchanges that code for its key the usual way
//! ([`crate::pairing::pair`]). The key itself never passes through the browser.
//!
//! What keeps a stranger out:
//!
//! - The listener binds `127.0.0.1` on a port the system picks, and answers
//!   only a peer on the loopback interface.
//! - A callback must carry the `state` this run made up. Another web page can
//!   reach a loopback port, but it cannot know that value, so it cannot hand
//!   the app a code for somebody else's account.
//! - The `Host` header must be the loopback address the app opened. That stops
//!   a foreign host name that was made to resolve to this computer.
//! - Nothing a request carries is copied into the answer page.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use url::Url;

use crate::url::UrlError;

/// The web page that asks the person to connect this computer.
pub const CONNECT_PAGE: &str = "/connect/desktop";
/// The path the web page sends the browser to on this computer.
pub const CALLBACK_PATH: &str = "/callback";

/// A request head longer than this is not a callback.
const MAX_HEAD_BYTES: usize = 8 * 1024;
/// How long one connection may take to send its request or take its answer.
const IO_TIMEOUT: Duration = Duration::from_secs(5);
/// How often the listener looks for a new connection and for its stop sign.
const ACCEPT_PAUSE: Duration = Duration::from_millis(40);
/// Browsers open spare connections that never send a byte. Each one gets its
/// own short-lived thread, so the real request is never stuck behind one.
const MAX_OPEN_CONNECTIONS: usize = 8;

const STATE_MIN_LEN: usize = 32;
const STATE_MAX_LEN: usize = 128;
const CODE_MIN_LEN: usize = 4;
const CODE_MAX_LEN: usize = 64;

/// The words on the page the browser shows after the hand-over. The interface
/// supplies them in its own language; they are escaped before use.
#[derive(Debug, Clone, Default)]
pub struct AnswerPages {
    /// Browser tab title and heading, e.g. the app name.
    pub title: String,
    /// Shown when this computer is connected.
    pub connected: String,
    /// Shown when the exchange was refused; the app window says why.
    pub failed: String,
}

/// What became of one pairing code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The key is stored. The listener stops.
    Connected,
    /// The exchange failed. The listener keeps waiting, so pressing the button
    /// on the web page again works.
    Failed,
}

/// True for a value this app accepts as its per-run `state`: long enough to be
/// unguessable and made only of URL-safe characters.
pub fn is_valid_state(state: &str) -> bool {
    (STATE_MIN_LEN..=STATE_MAX_LEN).contains(&state.len())
        && state
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The address to open in the browser: the connect page of `base_url` with the
/// loopback port, the `state` and this computer's name.
pub fn browser_url(
    base_url: &str,
    port: u16,
    state: &str,
    device_name: &str,
) -> Result<String, UrlError> {
    let mut url = Url::parse(base_url).map_err(|_| UrlError::Malformed)?;
    url.set_path(CONNECT_PAGE);
    url.query_pairs_mut()
        .clear()
        .append_pair("port", &port.to_string())
        .append_pair("state", state)
        .append_pair("name", device_name);
    Ok(url.into())
}

type OnCode = Box<dyn FnMut(&str) -> Outcome + Send>;

struct Shared {
    port: u16,
    state: String,
    pages: AnswerPages,
    stop: AtomicBool,
    /// Set once an exchange kept its key. `stop` alone does not say that: a
    /// cancel and a newer attempt stop a listener too.
    connected: AtomicBool,
    open: AtomicUsize,
    on_code: Mutex<OnCode>,
}

/// The loopback listener of one connect attempt. Dropping it stops it.
pub struct Listener {
    shared: Arc<Shared>,
}

impl Listener {
    /// Bind a free loopback port and answer callbacks until [`Listener::stop`],
    /// or until `on_code` reports [`Outcome::Connected`].
    ///
    /// `on_code` receives each pairing code that arrived with the right
    /// `state`. It runs on a listener thread and may block while it talks to
    /// the server; the browser waits for its verdict.
    pub fn start<F>(state: String, pages: AnswerPages, on_code: F) -> io::Result<Self>
    where
        F: FnMut(&str) -> Outcome + Send + 'static,
    {
        if !is_valid_state(&state) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "connect state is too short or has other characters",
            ));
        }
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
        listener.set_nonblocking(true)?;
        let shared = Arc::new(Shared {
            port: listener.local_addr()?.port(),
            state,
            pages,
            stop: AtomicBool::new(false),
            connected: AtomicBool::new(false),
            open: AtomicUsize::new(0),
            on_code: Mutex::new(Box::new(on_code)),
        });

        let for_thread = Arc::clone(&shared);
        thread::Builder::new()
            .name("connect-listener".into())
            .spawn(move || accept_loop(&listener, &for_thread))?;

        Ok(Self { shared })
    }

    /// The loopback port the browser must come back to.
    pub fn port(&self) -> u16 {
        self.shared.port
    }

    /// Stop answering. Safe to call more than once.
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
    }

    /// True once the listener stopped, by [`Listener::stop`] or by a
    /// connection that succeeded.
    pub fn is_stopped(&self) -> bool {
        self.shared.stop.load(Ordering::SeqCst)
    }

    /// How many connections are being served right now.
    #[cfg(test)]
    fn open_connections(&self) -> usize {
        self.shared.open.load(Ordering::SeqCst)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The way in that may keep a key, if any.
///
/// There are three ways in: the browser, a typed pairing code and a pasted
/// key. Only the one that was asked for last may keep a key. Starting a way
/// in, a cancel, and the moment a key is kept all go through here. A result
/// that arrives for a way in that was cancelled or replaced in the meantime
/// is therefore never kept, and never stops the one that replaced it.
#[derive(Default)]
pub struct Attempts {
    inner: Mutex<Wanted>,
}

#[derive(Default)]
struct Wanted {
    /// The way in the person asked for last. A browser attempt is named here
    /// before its listener exists, so a start that is slow to get going
    /// cannot take the place of one that was asked for after it, or come back
    /// from a cancel.
    wanted: Option<String>,
    /// The browser attempt once it is listening.
    current: Option<Attempt>,
    /// How many ways in without a listener there were, to name each of them.
    direct: u64,
}

struct Attempt {
    state: String,
    _listener: Listener,
}

/// A way in that needs no listener: a typed pairing code or a pasted key.
/// Only [`Attempts::begin_direct`] makes one.
#[derive(Debug)]
pub struct Direct(String);

impl Attempts {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Wanted> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Name the attempt that is wanted from now on. Call this first, before
    /// anything that can take time. The attempt before it stops at once.
    pub fn reserve(&self, state: &str) {
        let mut inner = self.lock();
        inner.wanted = Some(state.to_string());
        inner.current = None;
    }

    /// Let the reserved attempt listen. `false`, and the listener is dropped,
    /// when the attempt was cancelled or another one was asked for meanwhile.
    pub fn begin(&self, state: &str, listener: Listener) -> bool {
        let mut inner = self.lock();
        if inner.wanted.as_deref() != Some(state) {
            return false;
        }
        inner.current = Some(Attempt {
            state: state.to_string(),
            _listener: listener,
        });
        true
    }

    /// Stop waiting. With a `state` only that attempt is stopped, so a cancel
    /// that arrives late for an older attempt leaves the current one alone.
    /// An attempt that is reserved but not listening yet is cancelled too.
    pub fn cancel(&self, state: Option<&str>) {
        let mut inner = self.lock();
        if state.is_none() || inner.wanted.as_deref() == state {
            inner.wanted = None;
            inner.current = None;
        }
    }

    /// True while `state` names the attempt that is listening.
    pub fn is_current(&self, state: &str) -> bool {
        self.lock()
            .current
            .as_ref()
            .is_some_and(|a| a.state == state)
    }

    /// Run `commit` if, and only if, `state` still names the current attempt.
    /// Cancel and a newer attempt wait until `commit` returned, so they
    /// cannot slip in between the check and what `commit` keeps. A `commit`
    /// that succeeds ends the attempt; one that fails leaves it waiting.
    /// `None` when the attempt is no longer the current one.
    pub fn finish<T, E>(
        &self,
        state: &str,
        commit: impl FnOnce() -> Result<T, E>,
    ) -> Option<Result<T, E>> {
        let mut inner = self.lock();
        if !inner.current.as_ref().is_some_and(|a| a.state == state) {
            return None;
        }
        let result = commit();
        if result.is_ok() {
            inner.wanted = None;
            inner.current = None;
        }
        Some(result)
    }

    /// A typed code or a pasted key is the way in that is wanted from now on.
    /// Call this before the server is asked. A browser attempt that still
    /// waits stops at once, so its exchange cannot keep a key next to this
    /// one.
    pub fn begin_direct(&self) -> Direct {
        let mut inner = self.lock();
        inner.direct += 1;
        // A browser state has no ':', so the two never share a name.
        let name = format!("direct:{}", inner.direct);
        inner.wanted = Some(name.clone());
        inner.current = None;
        Direct(name)
    }

    /// Run `commit` if, and only if, `way_in` is still the one that is
    /// wanted. It is over afterwards, whatever `commit` answered: a code is
    /// spent, and trying again is a new way in. `None` when another way in
    /// was asked for, or everything was cancelled, in the meantime.
    pub fn finish_direct<T, E>(
        &self,
        way_in: &Direct,
        commit: impl FnOnce() -> Result<T, E>,
    ) -> Option<Result<T, E>> {
        let mut inner = self.lock();
        if inner.wanted.as_deref() != Some(way_in.0.as_str()) {
            return None;
        }
        let result = commit();
        inner.wanted = None;
        Some(result)
    }
}

fn accept_loop(listener: &TcpListener, shared: &Arc<Shared>) {
    while !shared.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, peer)) => {
                if !peer.ip().is_loopback() {
                    continue;
                }
                if shared.open.fetch_add(1, Ordering::SeqCst) >= MAX_OPEN_CONNECTIONS {
                    shared.open.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                let for_thread = Arc::clone(shared);
                let spawned = thread::Builder::new()
                    .name("connect-callback".into())
                    .spawn(move || {
                        serve(stream, &for_thread);
                        for_thread.open.fetch_sub(1, Ordering::SeqCst);
                    });
                if spawned.is_err() {
                    shared.open.fetch_sub(1, Ordering::SeqCst);
                }
            }
            Err(_) => thread::sleep(ACCEPT_PAUSE),
        }
    }
}

fn serve(mut stream: TcpStream, shared: &Shared) {
    // An accepted socket inherits the listener's non-blocking mode on some
    // systems; the request is read with a plain timeout instead.
    if stream.set_nonblocking(false).is_err()
        || stream.set_read_timeout(Some(IO_TIMEOUT)).is_err()
        || stream.set_write_timeout(Some(IO_TIMEOUT)).is_err()
    {
        return;
    }
    let Some(head) = read_head(&mut stream) else {
        return;
    };

    match judge(&head, shared.port, &shared.state) {
        Verdict::Code(code) => {
            // One exchange at a time; a second tab waits for the first.
            let outcome = match shared.on_code.lock() {
                Ok(mut on_code) => {
                    if shared.connected.load(Ordering::SeqCst) {
                        // A second tab after the first one connected.
                        Outcome::Connected
                    } else if shared.stop.load(Ordering::SeqCst) {
                        // Cancelled or replaced while this request was on its
                        // way: the code is not spent and nothing is claimed.
                        Outcome::Failed
                    } else {
                        let outcome = on_code(&code);
                        if outcome == Outcome::Connected {
                            // Said before the lock is let go: the next
                            // callback in line must find the success, not
                            // just a listener that stopped.
                            shared.connected.store(true, Ordering::SeqCst);
                            shared.stop.store(true, Ordering::SeqCst);
                        }
                        outcome
                    }
                }
                Err(_) => Outcome::Failed,
            };
            match outcome {
                Outcome::Connected => {
                    let body = answer_page(&shared.pages.title, &shared.pages.connected, true);
                    respond(&mut stream, "200 OK", &body);
                }
                Outcome::Failed => {
                    let body = answer_page(&shared.pages.title, &shared.pages.failed, false);
                    respond(&mut stream, "200 OK", &body);
                }
            }
        }
        Verdict::NotFound => respond(&mut stream, "404 Not Found", ""),
        Verdict::WrongMethod => respond(&mut stream, "405 Method Not Allowed", ""),
        Verdict::Refused => respond(&mut stream, "400 Bad Request", ""),
    }
}

/// Read up to the blank line that ends the request head. `None` when the peer
/// sent nothing useful in time or more than a callback would ever need.
fn read_head(stream: &mut TcpStream) -> Option<String> {
    let mut head = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        head.extend_from_slice(&chunk[..read]);
        if let Some(end) = find_head_end(&head) {
            head.truncate(end);
            return String::from_utf8(head).ok();
        }
        if head.len() > MAX_HEAD_BYTES {
            return None;
        }
    }
}

fn find_head_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|w| w == b"\r\n\r\n")
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// A callback with the right `state`; this is its pairing code.
    Code(String),
    NotFound,
    WrongMethod,
    Refused,
}

/// Decide what one request head is. Only `GET /callback?code=…&state=…` sent
/// to this computer's own loopback address, with this run's `state`, is a
/// callback.
fn judge(head: &str, port: u16, state: &str) -> Verdict {
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next().unwrap_or("").split(' ');
    let (Some(method), Some(target), Some(version), None) = (
        request_line.next(),
        request_line.next(),
        request_line.next(),
        request_line.next(),
    ) else {
        return Verdict::Refused;
    };
    if !version.starts_with("HTTP/1.") {
        return Verdict::Refused;
    }
    if method != "GET" {
        return Verdict::WrongMethod;
    }

    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path != CALLBACK_PATH {
        return Verdict::NotFound;
    }

    let mut hosts = lines.filter_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("host")
            .then(|| value.trim())
    });
    let own_host = format!("{}:{port}", Ipv4Addr::LOCALHOST);
    if hosts.next() != Some(own_host.as_str()) || hosts.next().is_some() {
        return Verdict::Refused;
    }

    let mut code = None;
    let mut sent_state = None;
    for (name, value) in url::form_urlencoded::parse(query.as_bytes()) {
        let slot = match name.as_ref() {
            "code" => &mut code,
            "state" => &mut sent_state,
            _ => continue,
        };
        if slot.is_some() {
            return Verdict::Refused;
        }
        *slot = Some(value.into_owned());
    }
    let (Some(code), Some(sent_state)) = (code, sent_state) else {
        return Verdict::Refused;
    };
    if !same(&sent_state, state) {
        return Verdict::Refused;
    }
    if !(CODE_MIN_LEN..=CODE_MAX_LEN).contains(&code.len())
        || !code.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Verdict::Refused;
    }
    Verdict::Code(code)
}

/// Compare without stopping at the first difference.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |diff, (x, y)| diff | (x ^ y))
            == 0
}

fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Write);
}

fn answer_page(title: &str, message: &str, connected: bool) -> String {
    let (mark, tone) = if connected {
        ("&#10003;", "ok")
    } else {
        ("!", "no")
    };
    format!(
        "<!doctype html>\
<html><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
<title>{title}</title>\
<style>\
:root{{color-scheme:light dark;--bg:#f5f7fa;--card:#fff;--txt:#131720;--muted:#5c6675;--ok:#227a4b;--no:#c23b3b}}\
@media (prefers-color-scheme:dark){{:root{{--bg:#0f1319;--card:#1a212c;--txt:#e8ecf2;--muted:#9aa4b2;--ok:#6cc999;--no:#f2807a}}}}\
body{{margin:0;min-height:100vh;display:grid;place-items:center;background:var(--bg);color:var(--txt);\
font:16px/1.5 system-ui,-apple-system,'Segoe UI',Roboto,sans-serif}}\
main{{max-width:26rem;margin:1.5rem;padding:2rem;border-radius:14px;background:var(--card);text-align:center;\
box-shadow:0 10px 30px rgba(15,23,42,.12)}}\
.mark{{width:3.5rem;height:3.5rem;margin:0 auto 1rem;border-radius:50%;display:grid;place-items:center;\
font-size:1.8rem;font-weight:700;color:#fff}}\
.ok{{background:var(--ok)}}.no{{background:var(--no)}}\
h1{{margin:0 0 .5rem;font-size:1.05rem;color:var(--muted);font-weight:600}}\
p{{margin:0;font-size:1.1rem}}\
</style></head>\
<body><main><div class=\"mark {tone}\" aria-hidden=\"true\">{mark}</div>\
<h1>{title}</h1><p>{message}</p></main></body></html>",
        title = escape_html(title),
        message = escape_html(message),
    )
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Instant;

    const STATE: &str = "kJ2n8Qw4Zr6Tt1Yx9Lp3Vb7Mc5Dh0Sg-_AbCdEfGh";

    fn pages() -> AnswerPages {
        AnswerPages {
            title: "Synaplan Desktop".into(),
            connected: "This computer is connected.".into(),
            failed: "That did not work.".into(),
        }
    }

    fn head(port: u16, target: &str) -> String {
        format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: text/html")
    }

    /// Send one request over a real socket and return the whole answer.
    fn ask(port: u16, request: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    }

    fn callback(port: u16, code: &str, state: &str) -> String {
        ask(
            port,
            &format!(
                "GET /callback?code={code}&state={state} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
            ),
        )
    }

    /// Wait until the listener serves `count` connections, so a test can act
    /// on a connection that is known to be accepted.
    fn wait_for_connections(listener: &Listener, count: usize) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while listener.open_connections() < count {
            assert!(Instant::now() < deadline, "the connection was not accepted");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn wait_until_stopped(listener: &Listener) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !listener.is_stopped() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_state_must_be_long_and_url_safe() {
        assert!(is_valid_state(STATE));
        assert!(is_valid_state(&"a".repeat(32)));
        assert!(!is_valid_state(&"a".repeat(31)));
        assert!(!is_valid_state(&"a".repeat(129)));
        assert!(!is_valid_state(&format!("{}&x=1", "a".repeat(32))));
        assert!(!is_valid_state(&format!("{} ", "a".repeat(32))));
    }

    #[test]
    fn the_browser_address_names_port_state_and_computer() {
        let url = browser_url(
            "https://web.synaplan.com",
            49152,
            STATE,
            "Jan's laptop & more",
        )
        .unwrap();
        let parsed = Url::parse(&url).unwrap();
        assert_eq!(
            parsed.origin().ascii_serialization(),
            "https://web.synaplan.com"
        );
        assert_eq!(parsed.path(), "/connect/desktop");
        let pairs: Vec<(String, String)> = parsed.query_pairs().into_owned().collect();
        assert_eq!(
            pairs,
            vec![
                ("port".to_string(), "49152".to_string()),
                ("state".to_string(), STATE.to_string()),
                ("name".to_string(), "Jan's laptop & more".to_string()),
            ]
        );
        assert!(!url.contains(' '));
    }

    #[test]
    fn the_browser_address_keeps_a_local_port() {
        let url = browser_url("http://localhost:5173", 50000, STATE, "box").unwrap();
        assert!(url.starts_with("http://localhost:5173/connect/desktop?port=50000&state="));
    }

    #[test]
    fn a_callback_with_this_runs_state_yields_its_code() {
        let target = format!("/callback?code=AB3K7Q2M&state={STATE}");
        assert_eq!(
            judge(&head(40000, &target), 40000, STATE),
            Verdict::Code("AB3K7Q2M".into())
        );
    }

    #[test]
    fn another_state_is_refused() {
        let other = "x".repeat(STATE.len());
        let target = format!("/callback?code=AB3K7Q2M&state={other}");
        assert_eq!(judge(&head(40000, &target), 40000, STATE), Verdict::Refused);
        let target = "/callback?code=AB3K7Q2M";
        assert_eq!(judge(&head(40000, target), 40000, STATE), Verdict::Refused);
    }

    #[test]
    fn only_this_computers_loopback_address_is_a_valid_host() {
        let target = format!("/callback?code=AB3K7Q2M&state={STATE}");
        for host in [
            "localhost:40000",
            "127.0.0.1",
            "127.0.0.1:40001",
            "evil.example:40000",
            "[::1]:40000",
        ] {
            let request = format!("GET {target} HTTP/1.1\r\nHost: {host}");
            assert_eq!(judge(&request, 40000, STATE), Verdict::Refused, "{host}");
        }
        let none = format!("GET {target} HTTP/1.1\r\nAccept: */*");
        assert_eq!(judge(&none, 40000, STATE), Verdict::Refused);
        let twice =
            format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:40000\r\nhost: evil.example:40000");
        assert_eq!(judge(&twice, 40000, STATE), Verdict::Refused);
    }

    #[test]
    fn other_paths_and_methods_are_not_callbacks() {
        assert_eq!(
            judge(&head(40000, "/favicon.ico"), 40000, STATE),
            Verdict::NotFound
        );
        assert_eq!(
            judge(&head(40000, "/callback/extra?code=AB3K7Q2M"), 40000, STATE),
            Verdict::NotFound
        );
        let post =
            format!("POST /callback?code=AB3K7Q2M&state={STATE} HTTP/1.1\r\nHost: 127.0.0.1:40000");
        assert_eq!(judge(&post, 40000, STATE), Verdict::WrongMethod);
        assert_eq!(judge("nonsense", 40000, STATE), Verdict::Refused);
        assert_eq!(judge("", 40000, STATE), Verdict::Refused);
    }

    #[test]
    fn a_code_must_look_like_a_code() {
        for code in ["", "AB", "AB3K-7Q2M", "AB3K%207Q2M", &"A".repeat(65)] {
            let target = format!("/callback?code={code}&state={STATE}");
            assert_eq!(
                judge(&head(40000, &target), 40000, STATE),
                Verdict::Refused,
                "{code}"
            );
        }
        let twice = format!("/callback?code=AB3K7Q2M&code=ZZZZ9999&state={STATE}");
        assert_eq!(judge(&head(40000, &twice), 40000, STATE), Verdict::Refused);
        let two_states = format!("/callback?code=AB3K7Q2M&state={STATE}&state={STATE}");
        assert_eq!(
            judge(&head(40000, &two_states), 40000, STATE),
            Verdict::Refused
        );
    }

    #[test]
    fn the_answer_page_escapes_its_words() {
        let page = answer_page("<Synaplan>", "It's \"done\" & <b>ok</b>", true);
        assert!(page.contains("&lt;Synaplan&gt;"));
        assert!(page.contains("It&#39;s &quot;done&quot; &amp; &lt;b&gt;ok&lt;/b&gt;"));
        assert!(!page.contains("<b>ok</b>"));
        assert!(!page.contains("<script"));
    }

    #[test]
    fn a_listener_needs_a_proper_state() {
        assert!(Listener::start("short".into(), pages(), |_| Outcome::Connected).is_err());
    }

    #[test]
    fn a_good_callback_hands_over_the_code_and_ends_the_listener() {
        let (tx, rx) = mpsc::channel();
        let listener = Listener::start(STATE.into(), pages(), move |code| {
            tx.send(code.to_string()).unwrap();
            Outcome::Connected
        })
        .unwrap();
        let port = listener.port();

        let answer = callback(port, "AB3K7Q2M", STATE);

        assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
        assert!(answer.contains("This computer is connected."));
        assert!(answer.contains("Cache-Control: no-store"));
        assert!(answer.contains("default-src 'none'"));
        assert!(!answer.contains("AB3K7Q2M"));
        assert!(!answer.contains(STATE));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "AB3K7Q2M");
        wait_until_stopped(&listener);
        assert!(listener.is_stopped());
    }

    #[test]
    fn a_failed_exchange_keeps_waiting_for_the_next_code() {
        let (tx, rx) = mpsc::channel();
        let listener = Listener::start(STATE.into(), pages(), move |code| {
            tx.send(code.to_string()).unwrap();
            if code == "GOOD2345" {
                Outcome::Connected
            } else {
                Outcome::Failed
            }
        })
        .unwrap();
        let port = listener.port();

        let first = callback(port, "BAD23456", STATE);
        assert!(first.contains("That did not work."));
        assert!(!listener.is_stopped());

        let second = callback(port, "GOOD2345", STATE);
        assert!(second.contains("This computer is connected."));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "BAD23456");
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "GOOD2345");
    }

    #[test]
    fn a_foreign_request_never_reaches_the_exchange() {
        let (tx, rx) = mpsc::channel::<String>();
        let listener = Listener::start(STATE.into(), pages(), move |code| {
            tx.send(code.to_string()).unwrap();
            Outcome::Connected
        })
        .unwrap();
        let port = listener.port();

        let wrong_state = callback(port, "AB3K7Q2M", &"z".repeat(STATE.len()));
        assert!(wrong_state.starts_with("HTTP/1.1 400 "), "{wrong_state}");
        let wrong_host = ask(
            port,
            &format!(
                "GET /callback?code=AB3K7Q2M&state={STATE} HTTP/1.1\r\nHost: evil.example:{port}\r\n\r\n"
            ),
        );
        assert!(wrong_host.starts_with("HTTP/1.1 400 "), "{wrong_host}");
        let other_path = ask(
            port,
            &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
        );
        assert!(other_path.starts_with("HTTP/1.1 404 "), "{other_path}");

        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
        assert!(!listener.is_stopped());
    }

    #[test]
    fn a_callback_that_arrives_after_a_cancel_is_not_told_it_connected() {
        let (tx, rx) = mpsc::channel::<String>();
        let listener = Listener::start(STATE.into(), pages(), move |code| {
            tx.send(code.to_string()).unwrap();
            Outcome::Connected
        })
        .unwrap();
        let port = listener.port();

        // The connection is accepted, then the attempt is cancelled, and only
        // then does the request arrive on it.
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        wait_for_connections(&listener, 1);
        listener.stop();
        stream
            .write_all(
                format!(
                    "GET /callback?code=AB3K7Q2M&state={STATE} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
                )
                .as_bytes(),
            )
            .unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);

        assert!(answer.contains("That did not work."), "{answer}");
        assert!(!answer.contains("This computer is connected."));
        assert!(
            rx.recv_timeout(Duration::from_millis(200)).is_err(),
            "the code of a cancelled attempt was spent"
        );
    }

    #[test]
    fn a_second_tab_after_the_first_connected_is_told_so() {
        let listener = Listener::start(STATE.into(), pages(), |_| Outcome::Connected).unwrap();
        let port = listener.port();

        // Both tabs are connected before either sends its request.
        let mut second = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        second
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        wait_for_connections(&listener, 1);
        let first = callback(port, "AB3K7Q2M", STATE);
        assert!(first.contains("This computer is connected."));

        second
            .write_all(
                format!(
                    "GET /callback?code=ZZ3K7Q2M&state={STATE} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
                )
                .as_bytes(),
            )
            .unwrap();
        let mut answer = String::new();
        let _ = second.read_to_string(&mut answer);
        assert!(answer.contains("This computer is connected."), "{answer}");
    }

    #[test]
    fn a_silent_connection_does_not_hold_up_the_callback() {
        let listener = Listener::start(STATE.into(), pages(), |_| Outcome::Connected).unwrap();
        let port = listener.port();

        // What a browser's spare connection looks like: open, and no byte sent.
        let _spare = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        let started = Instant::now();
        let answer = callback(port, "AB3K7Q2M", STATE);

        assert!(answer.contains("This computer is connected."));
        assert!(
            started.elapsed() < IO_TIMEOUT,
            "the callback waited for the silent connection"
        );
    }

    fn waiting(state: &str) -> Listener {
        Listener::start(state.into(), pages(), |_| Outcome::Failed).unwrap()
    }

    const OTHER: &str = "zY9x8Ww7Vv6Uu5Tt4Ss3Rr2Qq1Pp0Oo-_ZzYyXxWw";

    /// What a start does: name the attempt, then let it listen.
    fn start(attempts: &Attempts, state: &str) {
        attempts.reserve(state);
        assert!(attempts.begin(state, waiting(state)));
    }

    #[test]
    fn a_slow_start_does_not_take_the_place_of_the_attempt_asked_for_after_it() {
        let attempts = Attempts::new();
        // A is asked for and is slow; B is asked for and listens; then A is ready.
        attempts.reserve(STATE);
        start(&attempts, OTHER);
        let late = waiting(STATE);
        let late_port = late.port();

        assert!(!attempts.begin(STATE, late));

        assert!(attempts.is_current(OTHER));
        assert!(!attempts.is_current(STATE));
        // A's listener was dropped, not left waiting.
        let deadline = Instant::now() + Duration::from_secs(5);
        while TcpStream::connect((Ipv4Addr::LOCALHOST, late_port)).is_ok() {
            assert!(Instant::now() < deadline, "the late listener kept its port");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_start_that_was_cancelled_before_it_listened_does_not_begin() {
        let attempts = Attempts::new();
        attempts.reserve(STATE);
        attempts.cancel(Some(STATE));

        assert!(!attempts.begin(STATE, waiting(STATE)));
        assert!(!attempts.is_current(STATE));
    }

    #[test]
    fn asking_again_stops_the_attempt_before_at_once() {
        let attempts = Attempts::new();
        start(&attempts, STATE);

        attempts.reserve(OTHER);

        assert!(!attempts.is_current(STATE));
        let mut committed = false;
        assert_eq!(
            attempts.finish(STATE, || {
                committed = true;
                Ok::<_, ()>(())
            }),
            None
        );
        assert!(!committed);
    }

    #[test]
    fn two_callbacks_in_line_both_learn_that_the_first_connected() {
        // The exchange of the first callback waits until the second one is
        // being served too, then stops the listener the way the attempt
        // registry does when it drops it, and reports success.
        let (go, wait_for_go) = mpsc::channel::<Arc<Shared>>();
        let listener = Listener::start(STATE.into(), pages(), move |_| {
            let shared = wait_for_go.recv().unwrap();
            shared.stop.store(true, Ordering::SeqCst);
            Outcome::Connected
        })
        .unwrap();
        let port = listener.port();

        let first = thread::spawn(move || callback(port, "AB3K7Q2M", STATE));
        wait_for_connections(&listener, 1);
        let second = thread::spawn(move || callback(port, "ZZ3K7Q2M", STATE));
        wait_for_connections(&listener, 2);
        go.send(Arc::clone(&listener.shared)).unwrap();

        assert!(first
            .join()
            .unwrap()
            .contains("This computer is connected."));
        let second = second.join().unwrap();
        assert!(
            second.contains("This computer is connected."),
            "the second callback was told it failed: {second}"
        );
    }

    #[test]
    fn the_current_attempt_commits_and_is_done() {
        let attempts = Attempts::new();
        start(&attempts, STATE);
        assert!(attempts.is_current(STATE));

        let kept = attempts.finish(STATE, || Ok::<_, ()>("key kept"));

        assert_eq!(kept, Some(Ok("key kept")));
        assert!(!attempts.is_current(STATE));
    }

    #[test]
    fn a_cancelled_attempt_keeps_nothing() {
        let attempts = Attempts::new();
        start(&attempts, STATE);
        attempts.cancel(Some(STATE));

        let mut committed = false;
        let kept = attempts.finish(STATE, || {
            committed = true;
            Ok::<_, ()>(())
        });

        assert_eq!(kept, None);
        assert!(!committed, "a cancelled attempt stored its result");
    }

    #[test]
    fn an_attempt_that_was_replaced_keeps_nothing_and_leaves_the_new_one_waiting() {
        let attempts = Attempts::new();
        start(&attempts, STATE);
        let newer = waiting(OTHER);
        let newer_port = newer.port();
        attempts.reserve(OTHER);
        assert!(attempts.begin(OTHER, newer));

        let mut committed = false;
        let kept = attempts.finish(STATE, || {
            committed = true;
            Ok::<_, ()>(())
        });

        assert_eq!(kept, None);
        assert!(!committed);
        assert!(attempts.is_current(OTHER));
        // The newer attempt's listener is still answering.
        let answer = ask(
            newer_port,
            &format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{newer_port}\r\n\r\n"),
        );
        assert!(answer.starts_with("HTTP/1.1 404 "), "{answer}");
    }

    #[test]
    fn a_late_cancel_for_an_older_attempt_leaves_the_current_one_alone() {
        let attempts = Attempts::new();
        start(&attempts, STATE);
        start(&attempts, OTHER);

        attempts.cancel(Some(STATE));
        assert!(attempts.is_current(OTHER));

        attempts.cancel(None);
        assert!(!attempts.is_current(OTHER));
    }

    #[test]
    fn a_refused_exchange_leaves_the_attempt_waiting() {
        let attempts = Attempts::new();
        start(&attempts, STATE);

        let kept = attempts.finish(STATE, || Err::<(), _>("plan required"));

        assert_eq!(kept, Some(Err("plan required")));
        assert!(attempts.is_current(STATE));
    }

    #[test]
    fn a_typed_code_ends_the_browser_attempt_that_waits() {
        let attempts = Attempts::new();
        let browser = waiting(STATE);
        let port = browser.port();
        attempts.reserve(STATE);
        assert!(attempts.begin(STATE, browser));

        let code = attempts.begin_direct();

        assert!(!attempts.is_current(STATE));
        let mut committed = false;
        let kept = attempts.finish(STATE, || {
            committed = true;
            Ok::<_, ()>(())
        });
        assert_eq!(kept, None);
        assert!(
            !committed,
            "the browser attempt kept a key next to the code"
        );
        // Its listener is gone, not left waiting for a callback.
        let deadline = Instant::now() + Duration::from_secs(5);
        while TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok() {
            assert!(Instant::now() < deadline, "the listener kept its port");
            thread::sleep(Duration::from_millis(20));
        }
        // The code is the one that keeps its key.
        assert_eq!(
            attempts.finish_direct(&code, || Ok::<_, ()>("key kept")),
            Some(Ok("key kept"))
        );
    }

    #[test]
    fn a_browser_attempt_asked_for_later_ends_the_typed_code() {
        let attempts = Attempts::new();
        let code = attempts.begin_direct();

        start(&attempts, STATE);

        let mut committed = false;
        let kept = attempts.finish_direct(&code, || {
            committed = true;
            Ok::<_, ()>(())
        });
        assert_eq!(kept, None);
        assert!(
            !committed,
            "the code kept a key next to the browser attempt"
        );
        assert!(attempts.is_current(STATE));
    }

    #[test]
    fn a_second_typed_code_ends_the_first() {
        let attempts = Attempts::new();
        let first = attempts.begin_direct();
        let second = attempts.begin_direct();

        assert_eq!(attempts.finish_direct(&first, || Ok::<_, ()>(())), None);
        assert_eq!(
            attempts.finish_direct(&second, || Ok::<_, ()>(())),
            Some(Ok(()))
        );
    }

    #[test]
    fn a_typed_code_is_over_once_it_was_answered() {
        let attempts = Attempts::new();
        let code = attempts.begin_direct();

        let refused = attempts.finish_direct(&code, || Err::<(), _>("wrong code"));
        assert_eq!(refused, Some(Err("wrong code")));

        let mut committed = false;
        let again = attempts.finish_direct(&code, || {
            committed = true;
            Ok::<_, ()>(())
        });
        assert_eq!(again, None);
        assert!(!committed);
    }

    #[test]
    fn a_cancel_of_everything_ends_a_typed_code() {
        let attempts = Attempts::new();
        let code = attempts.begin_direct();

        attempts.cancel(None);

        assert_eq!(attempts.finish_direct(&code, || Ok::<_, ()>(())), None);
    }

    #[test]
    fn a_late_cancel_for_a_browser_attempt_leaves_a_typed_code_alone() {
        let attempts = Attempts::new();
        start(&attempts, STATE);
        let code = attempts.begin_direct();

        attempts.cancel(Some(STATE));

        assert_eq!(
            attempts.finish_direct(&code, || Ok::<_, ()>(())),
            Some(Ok(()))
        );
    }

    #[test]
    fn a_typed_code_never_shares_its_name_with_a_browser_attempt() {
        let attempts = Attempts::new();
        for _ in 0..3 {
            let code = attempts.begin_direct();
            assert!(
                !is_valid_state(&code.0),
                "{code:?} could name a browser attempt"
            );
        }
    }

    #[test]
    fn replacing_an_attempt_stops_its_listener() {
        let attempts = Attempts::new();
        let first = waiting(STATE);
        let first_port = first.port();
        attempts.reserve(STATE);
        assert!(attempts.begin(STATE, first));
        start(&attempts, OTHER);

        let deadline = Instant::now() + Duration::from_secs(5);
        while TcpStream::connect((Ipv4Addr::LOCALHOST, first_port)).is_ok() {
            assert!(
                Instant::now() < deadline,
                "the replaced listener kept its port"
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_stopped_listener_gives_the_port_back() {
        let listener = Listener::start(STATE.into(), pages(), |_| Outcome::Connected).unwrap();
        let port = listener.port();
        drop(listener);

        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err() {
                break;
            }
            assert!(Instant::now() < deadline, "the port stayed open");
            thread::sleep(Duration::from_millis(20));
        }
    }
}
