//! The pairing exchange (`POST /api/v1/desktop/pair`) and key verification
//! (`GET /v1/models`). The scoped key returned here is stored in the OS secret
//! store by the caller — never written to disk.

use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;

use crate::http;

/// How long the server may take to answer a pairing exchange or a key check.
/// The shared client only limits the connect; without this a server that
/// accepts the connection and then says nothing would hold the exchange, and
/// the browser tab that waits for it, for as long as it likes.
pub const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PairError {
    #[error("This code is wrong or has expired. Create a new one in Synaplan.")]
    InvalidCode,
    #[error("Desktop access is turned off on that Synaplan instance.")]
    FeatureDisabled,
    #[error("Too many attempts. Please wait a moment and try again.")]
    RateLimited,
    #[error("This computer was disconnected. Pair again.")]
    Unauthorized,
    #[error("This Synaplan account has no plan that includes Synaplan Desktop yet. Choose a plan in Synaplan, then connect again.")]
    PlanRequired,
    #[error(
        "Confirm your email address first: open the link Synaplan sent you, then connect again."
    )]
    EmailUnverified,
    #[error("Could not reach that Synaplan address. Check the address and your connection.")]
    Network,
    #[error("The server returned an unexpected response ({0}).")]
    Unexpected(String),
}

/// A machine-friendly error code the UI maps to a localized message.
impl PairError {
    pub fn code(&self) -> &'static str {
        match self {
            PairError::InvalidCode => "invalid_code",
            PairError::FeatureDisabled => "feature_disabled",
            PairError::RateLimited => "rate_limited",
            PairError::Unauthorized => "unauthorized",
            PairError::PlanRequired => "plan_required",
            PairError::EmailUnverified => "email_unverified",
            PairError::Network => "network",
            PairError::Unexpected(_) => "unexpected",
        }
    }
}

/// The result of a successful pairing (or pasted-key recovery).
#[derive(Debug, Clone)]
pub struct PairedDevice {
    pub device_id: Option<i64>,
    pub api_base_url: String,
    pub key: String,
    /// Email of the account that created the pairing code, when the server sends it.
    pub account: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PairResponse {
    #[serde(default)]
    success: bool,
    #[serde(rename = "deviceId")]
    device_id: Option<i64>,
    key: Option<String>,
    #[serde(rename = "apiBaseUrl")]
    api_base_url: Option<String>,
    /// Older servers omit this. Empty strings are treated as absent.
    #[serde(default)]
    account: Option<String>,
}

/// The body of a `403`: the server names why the account may not have a key.
#[derive(Debug, Deserialize)]
struct Refusal {
    #[serde(default)]
    code: Option<String>,
}

/// A server that sells plans gives a key only to an account with a paid plan
/// and a confirmed address. Neither is a broken pairing, so each gets its own
/// error and the key the app may already hold is kept.
fn refusal_error(body: &str) -> PairError {
    let code = serde_json::from_str::<Refusal>(body)
        .ok()
        .and_then(|refusal| refusal.code);
    match code.as_deref() {
        Some("API_PLAN_REQUIRED") => PairError::PlanRequired,
        Some("API_ADDRESS_UNVERIFIED") => PairError::EmailUnverified,
        _ => PairError::Unexpected("403".to_string()),
    }
}

/// Exchange a pairing code for a scoped API key + device id.
pub async fn pair(
    base_url: &str,
    code: &str,
    device_name: &str,
) -> Result<PairedDevice, PairError> {
    pair_within(base_url, code, device_name, ANSWER_TIMEOUT).await
}

async fn pair_within(
    base_url: &str,
    code: &str,
    device_name: &str,
    answer_timeout: Duration,
) -> Result<PairedDevice, PairError> {
    let client = http::client().map_err(|_| PairError::Network)?;
    let url = http::join(base_url, "/api/v1/desktop/pair");
    let body = serde_json::json!({
        "code": code,
        "deviceName": device_name,
        "capabilities": ["skill.run"],
    });

    let resp = client
        .post(url)
        .timeout(answer_timeout)
        .json(&body)
        .send()
        .await
        .map_err(|_| PairError::Network)?;

    match resp.status().as_u16() {
        200 | 201 => {
            let parsed: PairResponse = resp
                .json()
                .await
                .map_err(|e| PairError::Unexpected(e.to_string()))?;
            let key = parsed
                .key
                .filter(|k| !k.is_empty())
                .ok_or_else(|| PairError::Unexpected("no key in response".to_string()))?;
            if !parsed.success {
                return Err(PairError::Unexpected("server reported failure".to_string()));
            }
            let account = parsed.account.and_then(|raw| {
                let trimmed = raw.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            });
            Ok(PairedDevice {
                device_id: parsed.device_id,
                api_base_url: parsed.api_base_url.unwrap_or_else(|| base_url.to_string()),
                key,
                account,
            })
        }
        400 => Err(PairError::InvalidCode),
        401 => Err(PairError::Unauthorized),
        403 => Err(refusal_error(&resp.text().await.unwrap_or_default())),
        404 => Err(PairError::FeatureDisabled),
        429 => Err(PairError::RateLimited),
        other => Err(PairError::Unexpected(other.to_string())),
    }
}

/// Verify a scoped key works against an instance by listing models. Used by
/// the recovery "paste a key" path and to decide whether a stored key was
/// revoked. Only a `401` means the key is gone: a `403` is the server refusing
/// the account (for example a plan that ended), and the key works again once
/// that is settled.
pub async fn verify_key(base_url: &str, key: &str) -> Result<(), PairError> {
    let client = http::client().map_err(|_| PairError::Network)?;
    let url = http::join(base_url, "/v1/models");
    let resp = client
        .get(url)
        .timeout(ANSWER_TIMEOUT)
        .header("x-api-key", key)
        .send()
        .await
        .map_err(|_| PairError::Network)?;

    match resp.status().as_u16() {
        200 => Ok(()),
        401 => Err(PairError::Unauthorized),
        403 => Err(refusal_error(&resp.text().await.unwrap_or_default())),
        404 => Err(PairError::FeatureDisabled),
        other => Err(PairError::Unexpected(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    /// A stand-in server on loopback that answers one request with `status`
    /// and `body`, and hands back what it was sent.
    fn answer_once(
        status: &'static str,
        body: &'static str,
    ) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let served = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut seen = Vec::new();
            let mut chunk = [0u8; 2048];
            loop {
                let read = stream.read(&mut chunk).unwrap_or(0);
                seen.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&seen);
                let Some((head, rest)) = text.split_once("\r\n\r\n") else {
                    if read == 0 {
                        break;
                    }
                    continue;
                };
                let wanted = head
                    .lines()
                    .find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        name.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().ok())?
                    })
                    .unwrap_or(0);
                if rest.len() >= wanted || read == 0 {
                    break;
                }
            }
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(answer.as_bytes()).unwrap();
            String::from_utf8_lossy(&seen).into_owned()
        });
        (base, served)
    }

    #[tokio::test]
    async fn a_code_becomes_a_key_and_the_account() {
        let (base, served) = answer_once(
            "201 Created",
            r#"{"success":true,"deviceId":7,"key":"sk_test","apiBaseUrl":"https://api.example","account":" owner@example.com "}"#,
        );

        let device = pair(&base, "AB3K7Q2M", "Jan's laptop").await.unwrap();

        assert_eq!(device.device_id, Some(7));
        assert_eq!(device.key, "sk_test");
        assert_eq!(device.api_base_url, "https://api.example");
        assert_eq!(device.account.as_deref(), Some("owner@example.com"));
        let request = served.join().unwrap();
        assert!(
            request.starts_with("POST /api/v1/desktop/pair HTTP/1.1"),
            "{request}"
        );
        assert!(request.contains(r#""code":"AB3K7Q2M""#), "{request}");
        assert!(
            request.contains(r#""deviceName":"Jan's laptop""#),
            "{request}"
        );
    }

    #[tokio::test]
    async fn a_server_that_never_answers_does_not_hold_the_exchange() {
        // Accepts the connection and then says nothing.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let silent = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            thread::sleep(Duration::from_secs(3));
            drop(stream);
        });

        let started = std::time::Instant::now();
        let result = pair_within(&base, "AB3K7Q2M", "box", Duration::from_millis(300)).await;

        assert_eq!(result.unwrap_err(), PairError::Network);
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "the exchange waited for the silent server"
        );
        drop(silent);
    }

    #[tokio::test]
    async fn a_free_account_is_told_to_choose_a_plan() {
        let (base, _served) = answer_once(
            "403 Forbidden",
            r#"{"success":false,"error":"API keys are part of a paid plan.","code":"API_PLAN_REQUIRED","message":"API keys are part of a paid plan."}"#,
        );
        assert_eq!(
            pair(&base, "AB3K7Q2M", "box").await.unwrap_err(),
            PairError::PlanRequired
        );
    }

    #[tokio::test]
    async fn an_unconfirmed_address_is_told_to_confirm_it() {
        let (base, _served) = answer_once(
            "403 Forbidden",
            r#"{"success":false,"code":"API_ADDRESS_UNVERIFIED"}"#,
        );
        assert_eq!(
            pair(&base, "AB3K7Q2M", "box").await.unwrap_err(),
            PairError::EmailUnverified
        );
    }

    #[tokio::test]
    async fn a_wrong_code_and_an_unknown_refusal_keep_their_meaning() {
        let (base, _served) = answer_once("400 Bad Request", r#"{"success":false}"#);
        assert_eq!(
            pair(&base, "NOPE1234", "box").await.unwrap_err(),
            PairError::InvalidCode
        );
        let (base, _served) = answer_once("403 Forbidden", "not json");
        assert_eq!(
            pair(&base, "AB3K7Q2M", "box").await.unwrap_err(),
            PairError::Unexpected("403".into())
        );
    }

    #[tokio::test]
    async fn only_a_401_says_the_key_is_gone() {
        let (base, _served) = answer_once("401 Unauthorized", "{}");
        assert_eq!(
            verify_key(&base, "sk_test").await.unwrap_err(),
            PairError::Unauthorized
        );

        // A plan that ended: the key is still the right one.
        let (base, _served) = answer_once(
            "403 Forbidden",
            r#"{"success":false,"code":"API_PLAN_REQUIRED"}"#,
        );
        assert_eq!(
            verify_key(&base, "sk_test").await.unwrap_err(),
            PairError::PlanRequired
        );

        let (base, _served) = answer_once("403 Forbidden", "{}");
        assert_eq!(
            verify_key(&base, "sk_test").await.unwrap_err(),
            PairError::Unexpected("403".into())
        );

        let (base, served) = answer_once("200 OK", r#"{"data":[]}"#);
        assert_eq!(verify_key(&base, "sk_test").await, Ok(()));
        assert!(served.join().unwrap().contains("x-api-key: sk_test"));
    }
}
