//! The click and stats routes, through the router and a temporary database.

use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{
        HeaderMap, Request, StatusCode,
        header::{AUTHORIZATION, CONTENT_TYPE, USER_AGENT, WWW_AUTHENTICATE},
    },
};
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::Connection;
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{AppState, router};
use crate::{auth::Owner, store::Store};

const PASSWORD: &str = "correct:horse battery staple 0123456789";
const NOON: u64 = 1_800_014_400; // 2027-01-15T12:00:00Z
const DAY: u64 = 24 * 60 * 60;

#[derive(Debug, PartialEq)]
struct Row {
    link_id: String,
    clicked_at: u64,
    host: Option<String>,
    utm: [Option<String>; 5],
    visitor: Vec<u8>,
}

/// An API with its own database file and clock. Drop removes the file.
pub struct Api {
    path: PathBuf,
    now: Arc<AtomicU64>,
    state: AppState,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

impl Api {
    pub fn new() -> Self {
        Self::with_password(Some(PASSWORD))
    }

    fn with_password(password: Option<&str>) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("clicks-{}-{n}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let now = Arc::new(AtomicU64::new(NOON));
        let state = Self::state(&path, &now, password);
        Self { path, now, state }
    }

    fn state(path: &Path, now: &Arc<AtomicU64>, password: Option<&str>) -> AppState {
        let now = now.clone();
        AppState::new(
            Store::open(path).unwrap(),
            Owner::new(password),
            Arc::new(move || UNIX_EPOCH + Duration::from_secs(now.load(Ordering::Relaxed))),
        )
    }

    fn restart(&mut self) {
        self.state = Self::state(&self.path, &self.now, Some(PASSWORD));
    }

    pub fn router(&self) -> Router {
        router(self.state.clone())
    }

    fn set_time(&self, seconds: u64) {
        self.now.store(seconds, Ordering::Relaxed);
    }

    fn database(&self) -> Connection {
        Connection::open(&self.path).unwrap()
    }

    async fn send(&self, peer: &str, mut request: Request<Body>) -> Reply {
        let peer = SocketAddr::new(peer.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        assert!(
            !parts
                .headers
                .keys()
                .any(|name| name.as_str().starts_with("access-control-")),
            "C3: no CORS header"
        );
        let body = to_bytes(body, usize::MAX).await.unwrap();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8(body.to_vec()).unwrap(),
        }
    }

    async fn click(&self, peer: &str, user_agent: &str, body: &Value) -> Reply {
        let request = Request::post("/api/click")
            .header(CONTENT_TYPE, "application/json")
            .header(USER_AGENT, user_agent)
            .body(Body::from(body.to_string()))
            .unwrap();
        self.send(peer, request).await
    }

    async fn post(&self, content_type: Option<&str>, body: impl Into<Body>) -> Reply {
        let mut request = Request::post("/api/click");
        if let Some(content_type) = content_type {
            request = request.header(CONTENT_TYPE, content_type);
        }
        self.send("192.0.2.1", request.body(body.into()).unwrap())
            .await
    }

    /// The visitor hash stored for a click with these `X-Forwarded-For` headers.
    async fn forwarded(&self, peer: &str, forwarded: &[&str]) -> Vec<u8> {
        let mut request = Request::post("/api/click").header(CONTENT_TYPE, "application/json");
        for value in forwarded {
            request = request.header("x-forwarded-for", *value);
        }
        let body = Body::from(json!({ "link_id": "x" }).to_string());
        let reply = self.send(peer, request.body(body).unwrap()).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT);
        self.rows().pop().unwrap().visitor
    }

    async fn analytics(&self, authorization: Option<&str>) -> Reply {
        let mut request = Request::get("/api/analytics");
        if let Some(authorization) = authorization {
            request = request.header(AUTHORIZATION, authorization);
        }
        self.send("192.0.2.1", request.body(Body::empty()).unwrap())
            .await
    }

    async fn profile_status(&self) -> StatusCode {
        let request = Request::get("/api/profiles/learnwithparam");
        self.send("192.0.2.1", request.body(Body::empty()).unwrap())
            .await
            .status
    }

    fn rows(&self) -> Vec<Row> {
        self.database()
            .prepare(
                "SELECT link_id, clicked_at, referrer_host, visitor,
                        utm_source, utm_medium, utm_campaign, utm_term, utm_content
                 FROM clicks ORDER BY id",
            )
            .unwrap()
            .query_map([], |row| {
                Ok(Row {
                    link_id: row.get(0)?,
                    clicked_at: u64::try_from(row.get::<_, i64>(1)?).unwrap(),
                    host: row.get(2)?,
                    visitor: row.get(3)?,
                    utm: [4, 5, 6, 7, 8].map(|column| row.get(column).unwrap()),
                })
            })
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }
}

impl Drop for Api {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn basic(password: &str) -> String {
    format!("Basic {}", STANDARD.encode(format!("anyone:{password}")))
}

fn assert_error(reply: &Reply, status: StatusCode, error: &str) {
    assert_eq!(reply.status, status);
    assert_eq!(reply.json(), json!({ "error": error }));
}

#[tokio::test]
async fn c1_a_click_stores_one_row() {
    let api = Api::new();
    let mut body: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/click.json")).unwrap();
    let content = "é".repeat(100);
    body["utm_term"] = json!("ai");
    body["utm_content"] = json!(content);
    for field in ["timestamp", "clicked_at", "at"] {
        body[field] = json!(1);
    }
    let reply = api.click("192.0.2.1", "agent", &body).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(reply.body, "");

    let rows = api.rows();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.link_id, "ai-agent-governance");
    assert_eq!(row.clicked_at, NOON);
    assert_eq!(row.host.as_deref(), Some("www.linkedin.com"));
    assert_eq!(
        row.utm.each_ref().map(Option::as_deref),
        ["newsletter", "email", "launch", "ai", &content].map(Some)
    );
    assert_eq!(row.visitor.len(), 32);
}

#[tokio::test]
async fn c1_only_the_link_id_is_required_and_text_is_never_sql() {
    let api = Api::new();
    let attack = "'); DROP TABLE clicks; --";
    for body in [
        json!({ "link_id": "x" }),
        json!({ "link_id": "x", "utm_source": attack, "utm_medium": "" }),
    ] {
        let reply = api.click("192.0.2.1", "", &body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT);
    }
    let rows = api.rows();
    assert_eq!(rows[0].host, None);
    assert_eq!(rows[0].utm, [const { None }; 5]);
    assert_eq!(rows[1].utm[0].as_deref(), Some(attack));
    assert_eq!(rows[1].utm[1], None, "an empty value is stored as missing");
}

#[tokio::test]
async fn c2_bad_clicks_are_refused_and_not_stored() {
    let api = Api::new();
    let json = Some("application/json");
    let reply = api.post(json, r#"{"link_id":"nope"}"#).await;
    assert_error(&reply, StatusCode::NOT_FOUND, "link_not_found");

    let mut invalid = vec![
        "{".to_owned(),
        String::new(),
        "{}".to_owned(),
        r#"{"link_id":null}"#.to_owned(),
        r#"{"link_id":"x","referrer":1}"#.to_owned(),
    ];
    for field in ["source", "medium", "campaign", "term", "content"] {
        let long = "a".repeat(101);
        invalid.push(format!(r#"{{"link_id":"x","utm_{field}":"{long}"}}"#));
    }
    for body in invalid {
        let reply = api.post(json, body).await;
        assert_error(&reply, StatusCode::BAD_REQUEST, "invalid_request");
    }

    let padded = |length: usize| format!("{:<length$}", r#"{"link_id":"x"}"#);
    let reply = api.post(json, padded(4097)).await;
    assert_error(&reply, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large");
    assert_eq!(api.rows(), []);

    let reply = api.post(json, padded(4096)).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn c3_only_json_requests_are_accepted() {
    let api = Api::new();
    let body = r#"{"link_id":"x"}"#;
    for content_type in [
        None,
        Some("text/plain"),
        Some("application/x-www-form-urlencoded"),
        Some("text/plain; application/json"),
        Some("application/ld+json"),
    ] {
        let reply = api.post(content_type, body).await;
        assert_error(
            &reply,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
        );
    }
    assert_eq!(api.rows(), []);
    let with_charset = Some("application/json; charset=utf-8");
    let reply = api.post(with_charset, body).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);

    let preflight = Request::options("/api/click")
        .header("origin", "https://evil.example")
        .header("access-control-request-method", "POST")
        .body(Body::empty())
        .unwrap();
    let reply = api.send("192.0.2.1", preflight).await;
    assert_eq!(reply.status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn c4_only_the_referrer_host_is_stored() {
    let api = Api::new();
    for referrer in [
        "https://user:secret@example.com/private?token=1#part",
        "android-app://com.example/private",
    ] {
        let body = json!({ "link_id": "x", "referrer": referrer });
        let reply = api.click("192.0.2.1", "agent", &body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT);
    }
    let rows = api.rows();
    assert_eq!(rows[0].host.as_deref(), Some("example.com"));
    assert_eq!(rows[1].host, None);
    let file = std::fs::read(&api.path).unwrap();
    let file = String::from_utf8_lossy(&file);
    for part in ["secret", "private", "token"] {
        assert!(!file.contains(part), "{part}");
    }
}

#[tokio::test]
async fn c5_a_visitor_hash_lasts_one_utc_day() {
    let api = Api::new();
    let midnight = NOON + DAY / 2;
    for (at, ip, agent) in [
        (NOON, "192.0.2.1", "agent"),
        (midnight - 1, "192.0.2.1", "agent"),
        (midnight - 1, "192.0.2.2", "agent"),
        (midnight - 1, "192.0.2.1", "other"),
        (midnight, "192.0.2.1", "agent"),
    ] {
        api.set_time(at);
        let reply = api.click(ip, agent, &json!({ "link_id": "x" })).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT);
    }
    let rows = api.rows();
    assert_eq!(rows[0].visitor, rows[1].visitor);
    for other in &rows[2..] {
        assert_ne!(rows[0].visitor, other.visitor);
    }
}

#[tokio::test]
async fn c6_the_file_holds_no_ip_or_user_agent_and_the_salt_is_random() {
    let (first, second) = (Api::new(), Api::new());
    for api in [&first, &second] {
        let body = json!({ "link_id": "x" });
        let reply = api.click("203.0.113.77", "SecretAgent/7", &body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT);
        let file = std::fs::read(&api.path).unwrap();
        for secret in [&b"203.0.113.77"[..], b"SecretAgent", &[203, 0, 113, 77]] {
            assert!(!file.windows(secret.len()).any(|part| part == secret));
        }
    }
    assert_ne!(first.rows()[0].visitor, second.rows()[0].visitor);
}

#[tokio::test]
async fn c7_forwarded_addresses_count_only_from_loopback() {
    let api = Api::new();
    let direct = api.forwarded("198.51.100.9", &[]).await;
    let proxy = api.forwarded("127.0.0.1", &[]).await;
    assert_ne!(direct, proxy);

    for peer in ["127.0.0.1", "::ffff:127.0.0.1", "::1"] {
        for chain in [
            &["198.51.100.9"][..],
            &["192.0.2.5, 198.51.100.9"],
            &["192.0.2.5", "198.51.100.9"],
        ] {
            let visitor = api.forwarded(peer, chain).await;
            assert_eq!(visitor, direct, "{peer} {chain:?}");
        }
    }
    let junk = api.forwarded("127.0.0.1", &["198.51.100.9, junk"]).await;
    assert_eq!(junk, proxy, "only the last entry is considered");
    let spoofed = api.forwarded("198.51.100.9", &["192.0.2.5"]).await;
    assert_eq!(spoofed, direct, "another peer cannot choose its address");
}

#[tokio::test]
async fn c8_the_61st_click_in_a_minute_is_refused() {
    let api = Api::new();
    let body = json!({ "link_id": "x" });
    for _ in 0..60 {
        let reply = api.click("192.0.2.1", "agent", &body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT);
    }
    let reply = api.click("192.0.2.1", "agent", &body).await;
    assert_error(&reply, StatusCode::TOO_MANY_REQUESTS, "too_many_clicks");
    assert_eq!(api.rows().len(), 60);

    let reply = api.click("192.0.2.2", "agent", &body).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    api.set_time(NOON + 60);
    let reply = api.click("192.0.2.1", "agent", &body).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn c9_stats_need_the_password() {
    let api = Api::new();
    let bearer = basic(PASSWORD).replace("Basic", "Bearer");
    let wrong = basic("wrong");
    let prefix = basic(&PASSWORD[..32]);
    let no_colon = format!("Basic {}", STANDARD.encode(PASSWORD.replace(':', "")));
    for authorization in [
        None,
        Some(""),
        Some("Basic"),
        Some("Basic !!!"),
        Some(&bearer),
        Some(&wrong),
        Some(&prefix),
        Some(&no_colon),
    ] {
        let reply = api.analytics(authorization).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthorized");
        let challenge = reply.headers[WWW_AUTHENTICATE].to_str().unwrap();
        assert!(challenge.starts_with("Basic "), "{challenge}");
    }
    let reply = api.analytics(Some(&basic(PASSWORD))).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.headers["cache-control"], "no-store");
}

#[tokio::test]
async fn c10_a_missing_or_short_password_refuses_everyone() {
    let short = "a".repeat(31);
    for password in [None, Some(""), Some(short.as_str())] {
        let api = Api::with_password(password);
        let reply = api.analytics(Some(&basic(password.unwrap_or("")))).await;
        assert_error(&reply, StatusCode::UNAUTHORIZED, "unauthorized");
        assert_eq!(api.profile_status().await, StatusCode::OK);
    }
    let long_enough = "a".repeat(32);
    let api = Api::with_password(Some(&long_enough));
    let reply = api.analytics(Some(&basic(&long_enough))).await;
    assert_eq!(reply.status, StatusCode::OK);
}

/// Seeds the clicks that `analytics.json` counts, and one that is too old.
async fn seed(api: &Api) {
    const LINKEDIN: Option<&str> = Some("https://www.linkedin.com/feed/");
    const NEWS: Option<&str> = Some("https://news.example/item");
    const LAUNCH: [Option<&str>; 3] = [Some("newsletter"), Some("email"), Some("launch")];
    const FROM_X: [Option<&str>; 3] = [Some("x"), None, None];
    const NONE: [Option<&str>; 3] = [None; 3];

    for (at, link, visitor, referrer, [source, medium, campaign]) in [
        (NOON - 30 * DAY - 1, "website", 9, NEWS, LAUNCH),
        (NOON - 30 * DAY, "agentic-ai-buildcamp", 7, NEWS, NONE),
        (NOON, "github", 3, None, NONE),
        (NOON, "x", 2, LINKEDIN, NONE),
        (NOON, "maven", 1, LINKEDIN, LAUNCH),
        (NOON, "maven", 1, LINKEDIN, LAUNCH),
        (NOON, "maven", 2, LINKEDIN, LAUNCH),
        (NOON, "maven", 3, LINKEDIN, FROM_X),
        (NOON, "maven", 4, None, NONE),
        (NOON, "ai-agent-governance", 1, LINKEDIN, NONE),
        (NOON, "ai-agent-governance", 5, LINKEDIN, FROM_X),
        (NOON, "ai-agent-governance", 5, None, NONE),
        (NOON, "ai-agent-governance", 6, LINKEDIN, NONE),
    ] {
        api.set_time(at);
        let body = json!({
            "link_id": link,
            "referrer": referrer,
            "utm_source": source,
            "utm_medium": medium,
            "utm_campaign": campaign,
            // Not enough on its own to appear in campaigns.
            "utm_term": "ai",
        });
        let peer = format!("192.0.2.{visitor}");
        let reply = api.click(&peer, "agent", &body).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT);
    }
}

#[tokio::test]
async fn c11_c12_totals_match_the_fixture_and_survive_a_restart() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/analytics.json")).unwrap();
    let mut api = Api::new();
    seed(&api).await;
    let password = basic(PASSWORD);
    assert_eq!(api.analytics(Some(&password)).await.json(), fixture);

    api.restart();
    assert_eq!(api.rows().len(), 13);
    assert_eq!(api.analytics(Some(&password)).await.json(), fixture);
}

#[tokio::test]
async fn c11_referrers_and_campaigns_stop_at_ten() {
    let api = Api::new();
    for n in 0..12 {
        let body = json!({
            "link_id": "x",
            "referrer": format!("https://{n}.example/"),
            "utm_source": format!("source-{n}"),
        });
        api.click("192.0.2.1", "agent", &body).await;
    }
    let totals = api.analytics(Some(&basic(PASSWORD))).await.json();
    assert_eq!(totals["clicks"], 12);
    for list in ["referrers", "campaigns"] {
        assert_eq!(totals[list].as_array().unwrap().len(), 10, "{list}");
    }
}

#[tokio::test]
async fn c13_a_database_failure_stays_private_and_contained() {
    let api = Api::new();
    api.database().execute_batch("DROP TABLE clicks").unwrap();
    let body = json!({ "link_id": "x" });
    let click = api.click("192.0.2.1", "agent", &body).await;
    let analytics = api.analytics(Some(&basic(PASSWORD))).await;
    for reply in [click, analytics] {
        assert_error(&reply, StatusCode::INTERNAL_SERVER_ERROR, "internal_error");
    }
    assert_eq!(api.profile_status().await, StatusCode::OK);
}
