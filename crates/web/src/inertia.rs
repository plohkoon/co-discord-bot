//! The server half of the Inertia.js v3 protocol (<https://inertiajs.com/the-protocol>).
//!
//! Handlers take an [`Inertia`] extractor and call [`Inertia::render`] with a
//! page component name and its props. A first page load gets a full HTML
//! document with the page object embedded in it; later navigations (marked by
//! the `X-Inertia` request header) get the page object as JSON.
//!
//! Hand-rolled rather than using the `axum-inertia` crate (evaluated for
//! RUST_MIGRATION.md §11.4): that crate targets the v2 wire format, which
//! embedded the page in a `data-page` attribute, whereas the v3 client reads
//! it from a `<script type="application/json">` element. It also has no shared
//! props, flash or validation errors, all of which later phases need, and its
//! last release was July 2025. The protocol is small enough to own.
//!
//! Redirects after a form submission should use `axum::response::Redirect::to`,
//! which answers 303 See Other. Inertia requires 303 after PUT/PATCH/DELETE (a
//! 302 would make the browser repeat the original method), so nothing more is
//! needed as long as nothing hand-builds a 302.

use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::assets::Assets;

/// Extractor for rendering Inertia pages. Requires `Arc<Assets>` in the
/// router state.
pub struct Inertia {
    assets: Arc<Assets>,
    url: String,
    is_inertia: bool,
    partial: Option<PartialReload>,
}

/// A request to re-fetch only some props of the current page.
struct PartialReload {
    component: String,
    only: Option<Vec<String>>,
    except: Vec<String>,
}

impl<S> FromRequestParts<S> for Inertia
where
    S: Send + Sync,
    Arc<Assets>: FromRef<S>,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let assets = Arc::<Assets>::from_ref(state);
        let headers = &parts.headers;
        let url = parts
            .uri
            .path_and_query()
            .map_or("/", |pq| pq.as_str())
            .to_owned();
        let is_inertia = header_str(headers, "x-inertia") == Some("true");

        // A client running a different build must reload rather than mix old
        // JS with new props. 409 + X-Inertia-Location makes it do a full visit.
        if is_inertia
            && parts.method == Method::GET
            && header_str(headers, "x-inertia-version").is_some_and(|v| v != assets.version)
        {
            return Err((StatusCode::CONFLICT, [("x-inertia-location", url)]).into_response());
        }

        let partial = header_str(headers, "x-inertia-partial-component")
            .filter(|_| is_inertia)
            .map(|component| PartialReload {
                component: component.to_owned(),
                only: header_str(headers, "x-inertia-partial-data").map(split_list),
                except: header_str(headers, "x-inertia-partial-except")
                    .map(split_list)
                    .unwrap_or_default(),
            });

        Ok(Self {
            assets,
            url,
            is_inertia,
            partial,
        })
    }
}

impl Inertia {
    /// Render `component` (a path under `frontend/src/pages`, e.g. `"Home"`)
    /// with `props`, which must serialise to a JSON object.
    pub fn render(self, component: &str, props: impl Serialize) -> Response {
        let mut props = match serde_json::to_value(props) {
            Ok(Value::Object(map)) => map,
            Ok(other) => {
                tracing::error!(component, kind = ?other, "Inertia props must serialise to an object");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            Err(error) => {
                tracing::error!(component, %error, "could not serialise Inertia props");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        };

        if let Some(partial) = self.partial.as_ref().filter(|p| p.component == component) {
            if let Some(only) = &partial.only {
                props.retain(|key, _| only.contains(key));
            }
            props.retain(|key, _| !partial.except.contains(key));
        }
        // The client expects `errors` on every page, even when there are none.
        props
            .entry("errors")
            .or_insert_with(|| Value::Object(Map::new()));

        let page = json!({
            "component": component,
            "props": props,
            "url": self.url,
            "version": self.assets.version,
            "flash": {},
            "rescuedProps": [],
        });

        let mut response = if self.is_inertia {
            let mut response = axum::Json(page).into_response();
            response
                .headers_mut()
                .insert("x-inertia", HeaderValue::from_static("true"));
            response
        } else {
            Html(document(&self.assets, &page)).into_response()
        };
        // The same URL answers with HTML or JSON depending on X-Inertia, so
        // caches must key on it, or Back can show raw JSON.
        response
            .headers_mut()
            .insert(header::VARY, HeaderValue::from_static("X-Inertia"));
        response
    }
}

/// The HTML shell for a first page load. React mounts into `#app` and reads
/// the page object from the JSON script beside it.
fn document(assets: &Assets, page: &Value) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en" class="h-full">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title inertia>co-bot</title>
<link rel="icon" href="/icon.svg" type="image/svg+xml">
{head}
</head>
<body class="min-h-full">
<script data-page="app" type="application/json">{page}</script>
<div id="app"></div>
</body>
</html>
"#,
        head = assets.head_tags,
        page = script_safe_json(page),
    )
}

/// JSON that can't break out of a `<script>` element. A prop containing
/// `</script>` would otherwise end the element and inject markup. The escapes
/// stay valid JSON, so the client parses the same value.
fn script_safe_json(value: &Value) -> String {
    value
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

fn split_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use axum::Router;
    use axum::body::Body;
    use axum::http::Request;
    use axum::routing::get;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;

    fn app() -> Router {
        let assets = Arc::new(Assets {
            head_tags: r#"<script type="module" src="/assets/app.js"></script>"#.into(),
            version: "v1".into(),
            static_dir: PathBuf::new(),
        });
        Router::new()
            .route(
                "/",
                get(|i: Inertia| async move {
                    i.render("Home", json!({ "a": 1, "b": "</script><b>", "c": 3 }))
                }),
            )
            .with_state(assets)
    }

    async fn send(request: Request<Body>) -> (StatusCode, HeaderMap, String) {
        let response = app().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        (
            parts.status,
            parts.headers,
            String::from_utf8(bytes.to_vec()).unwrap(),
        )
    }

    fn inertia_get(uri: &str) -> axum::http::request::Builder {
        Request::get(uri)
            .header("x-inertia", "true")
            .header("x-inertia-version", "v1")
    }

    #[tokio::test]
    async fn first_load_embeds_the_page_in_html() {
        let (status, headers, body) =
            send(Request::get("/?x=1").body(Body::empty()).unwrap()).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::VARY], "X-Inertia");
        assert!(body.contains(r#"<script type="module" src="/assets/app.js"></script>"#));
        let json = body
            .split(r#"<script data-page="app" type="application/json">"#)
            .nth(1)
            .and_then(|rest| rest.split("</script>").next())
            .unwrap();
        assert!(
            !json.contains('<'),
            "props must not be able to close the script element"
        );
        let page: Value = serde_json::from_str(json).unwrap();
        assert_eq!(page["component"], "Home");
        assert_eq!(page["url"], "/?x=1");
        assert_eq!(page["version"], "v1");
        assert_eq!(page["props"]["b"], "</script><b>", "escaping round-trips");
        assert_eq!(page["props"]["errors"], json!({}));
    }

    #[tokio::test]
    async fn inertia_visits_get_json() {
        let (status, headers, body) = send(inertia_get("/").body(Body::empty()).unwrap()).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["x-inertia"], "true");
        assert_eq!(headers[header::VARY], "X-Inertia");
        let page: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(page["props"]["a"], 1);
        assert_eq!(page["flash"], json!({}));
    }

    #[tokio::test]
    async fn a_stale_client_is_told_to_reload() {
        let request = Request::get("/?page=2")
            .header("x-inertia", "true")
            .header("x-inertia-version", "old")
            .body(Body::empty())
            .unwrap();
        let (status, headers, _) = send(request).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(headers["x-inertia-location"], "/?page=2");
    }

    #[tokio::test]
    async fn partial_reloads_filter_props() {
        let only = inertia_get("/")
            .header("x-inertia-partial-component", "Home")
            .header("x-inertia-partial-data", "a, c")
            .body(Body::empty())
            .unwrap();
        let page: Value = serde_json::from_str(&send(only).await.2).unwrap();
        assert_eq!(page["props"], json!({ "a": 1, "c": 3, "errors": {} }));

        let except = inertia_get("/")
            .header("x-inertia-partial-component", "Home")
            .header("x-inertia-partial-except", "a")
            .body(Body::empty())
            .unwrap();
        let page: Value = serde_json::from_str(&send(except).await.2).unwrap();
        assert!(page["props"].get("a").is_none());
        assert_eq!(page["props"]["c"], 3);
    }

    #[tokio::test]
    async fn partial_reload_for_another_component_returns_everything() {
        let request = inertia_get("/")
            .header("x-inertia-partial-component", "Other")
            .header("x-inertia-partial-data", "a")
            .body(Body::empty())
            .unwrap();
        let page: Value = serde_json::from_str(&send(request).await.2).unwrap();
        assert_eq!(page["props"]["c"], 3);
    }
}
