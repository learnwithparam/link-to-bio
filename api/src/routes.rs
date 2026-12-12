use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Serialize;

use crate::profile::{self, Profile};

pub fn router() -> Router {
    Router::new().route("/api/profiles/{username}", get(get_profile))
}

async fn get_profile(Path(username): Path<String>) -> Result<Json<&'static Profile>, ApiError> {
    profile::find(&username)
        .map(Json)
        .ok_or(ApiError::ProfileNotFound)
}

#[derive(Debug)]
enum ApiError {
    ProfileNotFound,
}

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            Self::ProfileNotFound => (StatusCode::NOT_FOUND, "profile_not_found"),
        };
        (status, Json(ErrorBody { error })).into_response()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use axum::{
        body::{Body, to_bytes},
        http::{Request, Uri},
    };
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;

    async fn get_json(path: &str) -> (StatusCode, Value) {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = router().oneshot(request).await.unwrap();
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
}
