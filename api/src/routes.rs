use std::{net::SocketAddr, sync::Arc};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, Path, State, rejection::BytesRejection},
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, USER_AGENT, WWW_AUTHENTICATE},
    },
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Serialize;

use crate::{
    auth::Owner,
    clicks::{ClickRequest, UtmTooLong},
    profile::{self, Profile},
    store::{Click, Store, StoreError},
    visitor::{Clock, Hasher, Limiter, client_ip, since_epoch},
};

const MAX_CLICK_BYTES: usize = 4 * 1024;

#[derive(Clone)]
pub struct AppState(Arc<Shared>);

struct Shared {
    store: Store,
    owner: Owner,
    clock: Clock,
    hasher: Hasher,
    limiter: Limiter,
}

impl AppState {
    pub fn new(store: Store, owner: Owner, clock: Clock) -> Self {
        Self(Arc::new(Shared {
            store,
            owner,
            clock,
            hasher: Hasher::default(),
            limiter: Limiter::default(),
        }))
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/profiles/{username}", get(get_profile))
        .route(
            "/api/click",
            post(post_click).layer(DefaultBodyLimit::max(MAX_CLICK_BYTES)),
        )
        .route("/api/analytics", get(get_analytics))
        .with_state(state)
}

async fn get_profile(Path(username): Path<String>) -> Result<Json<&'static Profile>, ApiError> {
    profile::find(&username)
        .map(Json)
        .ok_or(ApiError::ProfileNotFound)
}

async fn post_click(
    State(AppState(state)): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<StatusCode, ApiError> {
    let request = parse_click(&headers, body)?;
    let link = profile::links()
        .find(|link| link.id == request.link_id)
        .ok_or(ApiError::LinkNotFound)?;
    let origin = request.origin()?;

    let user_agent = headers.get(USER_AGENT).map_or(&[][..], |ua| ua.as_bytes());
    let visitor = state
        .hasher
        .hash(&state.clock, client_ip(peer, &headers), user_agent)
        .map_err(|error| ApiError::Internal(error.into()))?;
    let at = since_epoch(&state.clock);
    if !state.limiter.allow(visitor, at) {
        return Err(ApiError::TooManyClicks);
    }
    let click = Click {
        link_id: link.id,
        at,
        origin,
        visitor,
    };
    state.store.insert(click).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Requires `application/json`, which another site's page cannot send without
/// a CORS preflight that this API never approves.
fn parse_click(
    headers: &HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<ClickRequest, ApiError> {
    let is_json = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok()?.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"));
    if !is_json {
        return Err(ApiError::UnsupportedMediaType);
    }
    let body = body.map_err(|rejection| match rejection.status() {
        StatusCode::PAYLOAD_TOO_LARGE => ApiError::PayloadTooLarge,
        _ => ApiError::InvalidRequest,
    })?;
    let Json(request) = Json::from_bytes(&body).map_err(|_| ApiError::InvalidRequest)?;
    Ok(request)
}

async fn get_analytics(
    State(AppState(state)): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if !state.owner.allows(&headers) {
        return Err(ApiError::Unauthorized);
    }
    let analytics = state.store.analytics(since_epoch(&state.clock)).await?;
    Ok(([(CACHE_CONTROL, "no-store")], Json(analytics)).into_response())
}

#[derive(Debug)]
enum ApiError {
    ProfileNotFound,
    LinkNotFound,
    InvalidRequest,
    UnsupportedMediaType,
    PayloadTooLarge,
    TooManyClicks,
    Unauthorized,
    Internal(StoreError),
}

impl From<UtmTooLong> for ApiError {
    fn from(_: UtmTooLong) -> Self {
        Self::InvalidRequest
    }
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> Self {
        Self::Internal(error)
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error) = match &self {
            Self::ProfileNotFound => (StatusCode::NOT_FOUND, "profile_not_found"),
            Self::LinkNotFound => (StatusCode::NOT_FOUND, "link_not_found"),
            Self::InvalidRequest => (StatusCode::BAD_REQUEST, "invalid_request"),
            Self::UnsupportedMediaType => {
                (StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type")
            }
            Self::PayloadTooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large"),
            Self::TooManyClicks => (StatusCode::TOO_MANY_REQUESTS, "too_many_clicks"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::Internal(error) => {
                eprintln!("internal error: {error}");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            }
        };
        let mut response = (status, Json(ErrorBody { error })).into_response();
        if matches!(self, Self::Unauthorized) {
            response.headers_mut().insert(
                WWW_AUTHENTICATE,
                HeaderValue::from_static(r#"Basic realm="stats", charset="UTF-8""#),
            );
        }
        response
    }
}

#[cfg(test)]
mod click_tests;

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use axum::{
        body::{Body, to_bytes},
        http::{Request, Uri},
    };
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::{click_tests::Api, *};

    async fn get_json(path: &str) -> (StatusCode, Value) {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = Api::new().router().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    async fn groups() -> Vec<Value> {
        let (_, profile) = get_json("/api/profiles/learnwithparam").await;
        profile["groups"].as_array().unwrap().clone()
    }

    fn links(group: &Value) -> &Vec<Value> {
        group["links"].as_array().unwrap()
    }

    #[tokio::test]
    async fn a1_profile_matches_fixture() {
        let fixture: Value =
            serde_json::from_str(include_str!("../tests/fixtures/profile.json")).unwrap();
        let (status, profile) = get_json("/api/profiles/learnwithparam").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(profile, fixture);
    }

    #[tokio::test]
    async fn a2_groups_are_in_order_with_expected_link_counts() {
        let groups = groups().await;
        let summary: Vec<_> = groups
            .iter()
            .map(|group| (group["id"].as_str().unwrap(), links(group).len()))
            .collect();
        assert_eq!(summary, [("buildcamp", 1), ("workshops", 3), ("social", 5)]);
    }

    #[tokio::test]
    async fn a3_link_ids_and_urls_are_unique_and_https() {
        let groups = groups().await;
        let (mut ids, mut urls) = (HashSet::new(), HashSet::new());
        for link in groups.iter().flat_map(links) {
            let url = link["url"].as_str().unwrap();
            assert!(ids.insert(link["id"].as_str().unwrap()), "{link}");
            assert!(urls.insert(url), "{link}");
            let uri: Uri = url.parse().unwrap();
            assert_eq!(uri.scheme_str(), Some("https"), "{link}");
            assert!(uri.host().is_some(), "{link}");
        }
    }

    #[tokio::test]
    async fn a4_only_offers_have_a_description_and_price() {
        for group in groups().await {
            for link in links(&group) {
                let is_offer = group["id"] != "social" && link["embed_url"].is_null();
                assert_eq!(link["description"].is_string(), is_offer, "{link}");
                assert_eq!(link["price_usd"].is_u64(), is_offer, "{link}");
                assert_eq!(link["description"].is_null(), !is_offer, "{link}");
                assert_eq!(link["price_usd"].is_null(), !is_offer, "{link}");
            }
        }
    }

    /// The forms that `web/src/lib/embed.ts` accepts at run time.
    fn is_allowed_embed(url: &str) -> bool {
        let Some((host, path)) = url
            .strip_prefix("https://")
            .and_then(|rest| rest.split_once('/'))
        else {
            return false;
        };
        let is_slug = |part: &str| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        };
        let parts: Vec<_> = path.split('/').collect();
        match (host, parts.as_slice()) {
            ("www.youtube-nocookie.com", ["embed", id]) => is_slug(id),
            ("calendly.com", [user]) => is_slug(user),
            ("calendly.com", [user, event]) => is_slug(user) && is_slug(event),
            (_, ["embed"]) => host
                .strip_suffix(".substack.com")
                .is_some_and(|name| name.chars().all(|c| c != '_') && is_slug(name)),
            _ => false,
        }
    }

    #[test]
    fn embed_allowlist_accepts_only_the_three_providers() {
        for url in [
            "https://www.youtube-nocookie.com/embed/aqz-KE-bpKQ",
            "https://example.substack.com/embed",
            "https://calendly.com/example",
            "https://calendly.com/example/30min",
        ] {
            assert!(is_allowed_embed(url), "{url}");
        }
        for url in [
            "http://calendly.com/x",
            "https://evil.example/embed/x",
            "https://calendly.com.evil.example/x",
            "https://evilsubstack.com/embed",
            "https://user@calendly.com/x",
            "https://calendly.com:8443/x",
            "https://calendly.com/",
        ] {
            assert!(!is_allowed_embed(url), "{url}");
        }
    }

    #[tokio::test]
    async fn embeds_are_allowlisted_and_only_in_cards_groups() {
        for group in groups().await {
            for link in links(&group) {
                let embed_url = link.get("embed_url").expect("every link has embed_url");
                if !embed_url.is_null() {
                    assert!(is_allowed_embed(embed_url.as_str().unwrap()), "{link}");
                    assert_eq!(group["layout"], "cards", "{link}");
                }
            }
        }
    }

    #[tokio::test]
    async fn a5_unknown_username_is_not_found() {
        let (status, body) = get_json("/api/profiles/nobody").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body, json!({ "error": "profile_not_found" }));
    }

    #[tokio::test]
    async fn stats_is_reserved_for_the_web_page() {
        let (status, _) = get_json("/api/profiles/stats").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
