//! The notifications of the app: passed on to Firebase Cloud Messaging (HTTP v1), which
//! delivers to Android itself and to iOS through Apple. The content is ciphertext for the app
//! (`protocol::push_key`); the push services learn the device and the time, no more.
//!
//! The access is a service account of the Firebase project (its JSON file, `[push]`
//! `service_account`): a JWT signed with its key (RS256) is exchanged for a token of an hour.
//! Nothing is kept: a notification that fails twice is lost, a device the service no longer
//! knows is told to its core. The requests block, each in a thread of tokio's blocking pool.

use std::sync::{Arc, Mutex, Once, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use data_encoding::{BASE64, BASE64URL_NOPAD};
use log::warn;
use ring::rand::SystemRandom;
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Semaphore;

/// `[push]` of the relay's settings.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PushSettings {
    /// The JSON file of the Firebase service account; empty: no notifications.
    pub service_account: String,
    /// Where Firebase Cloud Messaging is (another one for tests).
    pub endpoint: String,
}

impl Default for PushSettings {
    fn default() -> PushSettings {
        PushSettings {
            service_account: String::new(),
            endpoint: "https://fcm.googleapis.com".into(),
        }
    }
}

/// A notification on its way.
pub struct Notification {
    pub platform: String,
    pub token: String,
    pub payload: Vec<u8>,
}

/// The longest device token taken.
const MAX_TOKEN: usize = 1024;

impl Notification {
    /// A platform there is, a token that can be one.
    pub fn fits(&self) -> bool {
        matches!(self.platform.as_str(), "android" | "ios")
            && !self.token.is_empty()
            && self.token.len() <= MAX_TOKEN
            && self.token.bytes().all(|b| b.is_ascii_graphic())
    }

    /// The message as Firebase takes it. Android: data only, the app's service decrypts and
    /// shows it, also while the phone sleeps (high priority). iOS shows a text of its own
    /// unless the app's extension replaces it in time (`mutable-content`).
    fn message(&self) -> Value {
        let data = json!({ "p": BASE64.encode(&self.payload) });
        let mut m = json!({ "token": self.token, "data": data });
        if self.platform == "ios" {
            m["apns"] = json!({
                "headers": { "apns-push-type": "alert", "apns-priority": "10" },
                "payload": { "aps": {
                    "alert": { "title": "Paxon", "body": "Neues in Paxon NT" },
                    "sound": "default",
                    "mutable-content": 1,
                } },
            });
        } else {
            m["android"] = json!({ "priority": "HIGH", "ttl": "86400s" });
        }
        json!({ "message": m })
    }
}

/// What of the service account's file is used.
#[derive(Deserialize)]
struct Account {
    project_id: String,
    client_email: String,
    private_key: String,
    token_uri: String,
}

/// The access token and until when it is used.
struct Token {
    text: String,
    until: SystemTime,
}

/// Why a notification did not go.
enum Failure {
    /// The device is not known any more.
    Gone,
    /// The access token was not taken: made anew.
    Access,
    /// Perhaps later.
    Later(String),
    /// Not ever.
    Never(String),
}

struct Inner {
    account: Account,
    key: RsaKeyPair,
    url: String,
    agent: ureq::Agent,
    token: Mutex<Option<Token>>,
    /// The requests at once.
    permits: Arc<Semaphore>,
}

/// Passes notifications on.
pub struct Pusher(Arc<Inner>);

/// Notifications waiting or under way at once; more are dropped.
const AT_ONCE: usize = 64;
/// ... and of one core, which would else take the places of all others with a burst (an event
/// is a notification for each device of the user).
pub const PER_CORE: usize = 16;
/// The pause before the second try.
const AGAIN: Duration = Duration::from_secs(5);

impl Pusher {
    /// With the service account of `settings`; None without one. Err: the file does not serve.
    pub fn new(settings: &PushSettings) -> Result<Option<Pusher>, String> {
        let path = &settings.service_account;
        if path.is_empty() {
            return Ok(None);
        }
        let fail = |e: &dyn std::fmt::Display| format!("{path}: {e}");
        let text = std::fs::read_to_string(path).map_err(|e| fail(&e))?;
        let account: Account = serde_json::from_str(&text).map_err(|e| fail(&e))?;
        let key = pkcs8(&account.private_key)
            .and_then(|der| RsaKeyPair::from_pkcs8(&der).ok())
            .ok_or_else(|| fail(&"private_key: not an RSA key"))?;
        let url = format!(
            "{}/v1/projects/{}/messages:send",
            settings.endpoint.trim_end_matches('/'),
            account.project_id
        );
        Ok(Some(Pusher(Arc::new(Inner {
            account,
            key,
            url,
            agent: agent(),
            token: Mutex::default(),
            permits: Arc::new(Semaphore::new(AT_ONCE)),
        }))))
    }

    /// Passes `n` on, tried twice, if there is room for it, also in `of_core`; `gone` hears of
    /// a device that is not known any more.
    pub fn send(
        &self,
        n: Notification,
        of_core: Arc<Semaphore>,
        gone: impl FnOnce(String) + Send + 'static,
    ) {
        let permits = of_core
            .try_acquire_owned()
            .and_then(|own| self.0.permits.clone().try_acquire_owned().map(|permit| (own, permit)));
        let Ok(permits) = permits else {
            warn!("notification dropped: too many at once");
            return;
        };
        let inner = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let _permits = permits;
            let message = n.message().to_string();
            let mut result = inner.post(&message);
            if let Err(Failure::Access | Failure::Later(_)) = result {
                if matches!(result, Err(Failure::Later(_))) {
                    std::thread::sleep(AGAIN);
                }
                result = inner.post(&message);
            }
            match result {
                Ok(()) => {}
                Err(Failure::Gone) => gone(n.token),
                Err(Failure::Access) => warn!("notification lost: access refused"),
                Err(Failure::Later(e) | Failure::Never(e)) => warn!("notification lost: {e}"),
            }
        });
    }
}

impl Inner {
    fn post(&self, message: &str) -> Result<(), Failure> {
        let access = self.access().map_err(Failure::Later)?;
        let mut answer = self
            .agent
            .post(&self.url)
            .header("Authorization", format!("Bearer {access}"))
            .header("Content-Type", "application/json")
            .send(message)
            .map_err(|e| Failure::Later(e.to_string()))?;
        let status = answer.status().as_u16();
        if status == 200 {
            return Ok(());
        }
        let body = answer.body_mut().read_to_string().unwrap_or_default();
        if status == 401 {
            *self.token.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        Err(failure(status, &body))
    }

    /// The access token, made anew shortly before it ends.
    fn access(&self) -> Result<String, String> {
        // (held during the request: one is made, the others wait for it)
        let mut token = self.token.lock().unwrap_or_else(PoisonError::into_inner);
        let now = SystemTime::now();
        if let Some(t) = token.as_ref().filter(|t| t.until > now) {
            return Ok(t.text.clone());
        }
        let form = [
            ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
            ("assertion", &self.assertion(now)?),
        ];
        let mut answer = self
            .agent
            .post(&self.account.token_uri)
            .send_form(form)
            .map_err(|e| format!("access: {e}"))?;
        let status = answer.status().as_u16();
        let body = answer.body_mut().read_to_string().map_err(|e| format!("access: {e}"))?;
        #[derive(Deserialize)]
        struct Access {
            access_token: String,
            expires_in: u64,
        }
        let a: Access = serde_json::from_str(&body)
            .map_err(|_| format!("access: no token (status {status})"))?;
        let lives = Duration::from_secs(a.expires_in.saturating_sub(60));
        *token = Some(Token { text: a.access_token.clone(), until: now + lives });
        Ok(a.access_token)
    }

    /// The signed JWT that asks for an access token.
    fn assertion(&self, now: SystemTime) -> Result<String, String> {
        let iat = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let part = |v: Value| BASE64URL_NOPAD.encode(v.to_string().as_bytes());
        let head = part(json!({ "alg": "RS256", "typ": "JWT" }));
        let claims = part(json!({
            "iss": self.account.client_email,
            "scope": "https://www.googleapis.com/auth/firebase.messaging",
            "aud": self.account.token_uri,
            "iat": iat,
            "exp": iat + 3600,
        }));
        let text = format!("{head}.{claims}");
        let mut signature = vec![0; self.key.public().modulus_len()];
        self.key
            .sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), text.as_bytes(), &mut signature)
            .map_err(|_| "access: not signed".to_string())?;
        Ok(format!("{text}.{}", BASE64URL_NOPAD.encode(&signature)))
    }
}

/// What Firebase's refusal means. The token is never in the text (it goes to the log).
fn failure(status: u16, body: &str) -> Failure {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    let details = v["error"]["details"].as_array().cloned().unwrap_or_default();
    let code = details
        .iter()
        .find_map(|d| d["errorCode"].as_str())
        .or_else(|| v["error"]["status"].as_str())
        .unwrap_or_default();
    // INVALID_ARGUMENT is also a message of ours that is wrong: only when it names the token
    let bad_token = details.iter().any(|d| {
        d["fieldViolations"]
            .as_array()
            .is_some_and(|f| f.iter().any(|f| f["field"] == "message.token"))
    });
    match (status, code) {
        (_, "UNREGISTERED" | "SENDER_ID_MISMATCH") => Failure::Gone,
        (400, _) if bad_token => Failure::Gone,
        (401, _) => Failure::Access,
        (429 | 500..=599, _) => Failure::Later(format!("status {status} {code}")),
        _ => Failure::Never(format!("status {status} {code}")),
    }
}

/// The DER bytes of a PEM private key.
fn pkcs8(pem: &str) -> Option<Vec<u8>> {
    let body = pem.split("-----BEGIN PRIVATE KEY-----").nth(1)?;
    let body = body.split("-----END PRIVATE KEY-----").next()?;
    let text: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    BASE64.decode(text.as_bytes()).ok()
}

/// An HTTPS client that gives up after 15 seconds and tells every status (as the update
/// check's, `crates/update`).
fn agent() -> ureq::Agent {
    static PROVIDER: Once = Once::new();
    PROVIDER.call_once(|| {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .tls_config(tls)
        .build()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(platform: &str, token: &str) -> Notification {
        Notification { platform: platform.into(), token: token.into(), payload: vec![1, 2] }
    }

    #[test]
    fn only_devices_that_can_be_ones() {
        assert!(n("android", "abc:DEF_1-2").fits());
        assert!(n("ios", "abc").fits());
        assert!(!n("windows", "abc").fits());
        assert!(!n("ios", "").fits());
        assert!(!n("ios", "a b").fits());
        assert!(!n("ios", &"a".repeat(MAX_TOKEN + 1)).fits());
    }

    #[test]
    fn the_message_of_each_platform() {
        let a = n("android", "t").message();
        assert_eq!(a["message"]["data"]["p"], "AQI=");
        assert_eq!(a["message"]["android"]["priority"], "HIGH");
        // data only: with a `notification` Android would show it without the app
        assert!(a["message"].get("notification").is_none() && a["message"].get("apns").is_none());
        let i = n("ios", "t").message();
        assert_eq!(i["message"]["apns"]["payload"]["aps"]["mutable-content"], 1);
        assert!(i["message"].get("android").is_none());
    }

    #[test]
    fn refusals() {
        let unregistered = r#"{"error":{"code":404,"status":"NOT_FOUND","details":[
            {"@type":"type.googleapis.com/google.firebase.fcm.v1.FcmError",
             "errorCode":"UNREGISTERED"}]}}"#;
        assert!(matches!(failure(404, unregistered), Failure::Gone));
        let bad = r#"{"error":{"status":"INVALID_ARGUMENT","details":[
            {"errorCode":"INVALID_ARGUMENT"},
            {"fieldViolations":[{"field":"message.token"}]}]}}"#;
        assert!(matches!(failure(400, bad), Failure::Gone));
        // our own mistake does not cost the device
        let ours = r#"{"error":{"status":"INVALID_ARGUMENT","details":[]}}"#;
        assert!(matches!(failure(400, ours), Failure::Never(_)));
        // a project that is not found neither
        assert!(matches!(failure(404, "<html>"), Failure::Never(_)));
        assert!(matches!(failure(401, ""), Failure::Access));
        assert!(matches!(failure(503, ""), Failure::Later(_)));
    }
}
