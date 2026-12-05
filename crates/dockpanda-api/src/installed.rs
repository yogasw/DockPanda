//! `GET /v1/installed-apps` and `POST /v1/installed-apps/{id}/launch`: the
//! OS applications a connected app may start.
//!
//! Both need the `apps.launch` scope (the master token always has it). A
//! launch names a catalog id and nothing else: the program comes from the
//! scanned catalog, never from the request.

use super::{authorized, error, scope_rejection, ApiState};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use dockpanda_core::{apps::AppsError, SCOPE_APPS_LAUNCH};

fn rejection(state: &ApiState, headers: &HeaderMap) -> Option<Response> {
    if !authorized(headers, state) {
        return Some(error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid local bearer token is required",
        ));
    }
    if let Some(response) = scope_rejection(headers, state, SCOPE_APPS_LAUNCH) {
        return Some(response);
    }
    (!state.opener.supports_installed_apps()).then(|| {
        error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "unsupported_capability",
            "Launching installed apps is unavailable on this system",
        )
    })
}

/// `GET /v1/installed-apps`: the launchable apps, sorted by name.
pub(crate) async fn list(State(state): State<ApiState>, headers: HeaderMap) -> Response {
    if let Some(response) = rejection(&state, &headers) {
        return response;
    }
    let opener = state.opener.clone();
    // The first scan reads the disk, so it stays off the async threads.
    match tokio::task::spawn_blocking(move || opener.list_installed_apps()).await {
        Ok(Ok(apps)) => Json(serde_json::json!({ "apps": apps })).into_response(),
        _ => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "app_list_failed",
            "The installed apps could not be listed",
        ),
    }
}

/// `POST /v1/installed-apps/{id}/launch`.
pub(crate) async fn launch(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Some(response) = rejection(&state, &headers) {
        return response;
    }
    let opener = state.opener.clone();
    match tokio::task::spawn_blocking(move || opener.launch_installed_app(&id)).await {
        Ok(Ok(app)) => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({ "launched": true, "app": app })),
        )
            .into_response(),
        Ok(Err(AppsError::InvalidId)) => error(
            StatusCode::BAD_REQUEST,
            "invalid_app_id",
            "The app id is not valid. Use an id from GET /v1/installed-apps",
        ),
        Ok(Err(AppsError::NotFound)) => error(
            StatusCode::NOT_FOUND,
            "app_not_found",
            "No installed app has that id. List the apps again: the catalog may have changed",
        ),
        Ok(Err(AppsError::Unsupported)) => error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "unsupported_capability",
            "This app cannot be launched on this system",
        ),
        Ok(Err(AppsError::Launch(reason))) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "app_launch_failed",
            format!("The app could not be started: {reason}"),
        ),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "app_launch_failed",
            "The app could not be started",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ApiServer, WindowOpener};
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        extract::ConnectInfo,
        http::Request,
        Router,
    };
    use dockpanda_core::apps::{AppKind, InstalledApp};
    use dockpanda_core::Store;
    use std::{net::SocketAddr, sync::Arc, sync::Mutex};
    use tower::ServiceExt;
    use uuid::Uuid;

    const KNOWN_ID: &str = "app_0123456789abcdef";

    #[derive(Default)]
    struct FakeOpener {
        launched: Mutex<Vec<String>>,
        unsupported: bool,
    }

    impl WindowOpener for FakeOpener {
        fn open(&self, _: &str, _: Uuid, _: &str) -> Result<String, String> {
            Ok("win".into())
        }
        fn supports_installed_apps(&self) -> bool {
            !self.unsupported
        }
        fn list_installed_apps(&self) -> Result<Vec<InstalledApp>, String> {
            Ok(vec![InstalledApp {
                id: KNOWN_ID.into(),
                name: "Notes".into(),
                icon: None,
                kind: AppKind::Bundle,
            }])
        }
        fn launch_installed_app(&self, id: &str) -> Result<InstalledApp, AppsError> {
            if !dockpanda_core::apps::is_valid_app_id(id) {
                return Err(AppsError::InvalidId);
            }
            if id != KNOWN_ID {
                return Err(AppsError::NotFound);
            }
            self.launched.lock().unwrap().push(id.to_owned());
            Ok(self.list_installed_apps().unwrap().remove(0))
        }
    }

    fn router(opener: Arc<FakeOpener>) -> (Router, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("state.json"));
        let mut state = store.load().unwrap();
        for (origin, token, scopes) in [
            (
                "https://scoped.example.com",
                "scoped-token",
                vec!["apps.launch".to_owned()],
            ),
            ("https://plain.example.com", "plain-token", vec![]),
        ] {
            state
                .upsert_grant_scoped(
                    origin,
                    "Test",
                    dockpanda_core::hash_token(token),
                    1,
                    &scopes,
                )
                .unwrap();
        }
        store.save(&state).unwrap();
        (ApiServer::new("secret".into()).router(store, opener), dir)
    }

    async fn call(
        router: &Router,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
    ) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder().method(method).uri(path);
        for (k, v) in headers {
            builder = builder.header(*k, *v);
        }
        let mut request = builder.body(Body::empty()).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1))));
        let response = router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    const MASTER: (&str, &str) = ("authorization", "Bearer secret");

    #[tokio::test]
    async fn lists_and_launches_with_the_master_token() {
        let opener = Arc::new(FakeOpener::default());
        let (router, _dir) = router(opener.clone());
        let (status, body) = call(&router, "GET", "/v1/installed-apps", &[MASTER]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["apps"][0]["id"], KNOWN_ID);
        assert_eq!(body["apps"][0]["name"], "Notes");
        assert_eq!(body["apps"][0]["kind"], "bundle");
        assert!(body["apps"][0].get("icon").is_none());

        let path = format!("/v1/installed-apps/{KNOWN_ID}/launch");
        let (status, body) = call(&router, "POST", &path, &[MASTER]).await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(body["launched"], true);
        assert_eq!(body["app"]["name"], "Notes");
        assert_eq!(*opener.launched.lock().unwrap(), vec![KNOWN_ID.to_owned()]);
    }

    #[tokio::test]
    async fn launch_refuses_anything_that_is_not_a_catalog_id() {
        let opener = Arc::new(FakeOpener::default());
        let (router, _dir) = router(opener.clone());
        for (id, expected) in [
            ("app_fedcba9876543210", StatusCode::NOT_FOUND),
            ("notepad.exe", StatusCode::BAD_REQUEST),
            ("C%3A%5CWindows%5Cnotepad.exe", StatusCode::BAD_REQUEST),
            ("..%2F..%2Fetc%2Fpasswd", StatusCode::BAD_REQUEST),
            ("app_0123456789abcdef%3Brm", StatusCode::BAD_REQUEST),
        ] {
            let path = format!("/v1/installed-apps/{id}/launch");
            let (status, body) = call(&router, "POST", &path, &[MASTER]).await;
            assert_eq!(status, expected, "{id}");
            assert!(body["error"]["code"].is_string(), "{id}");
        }
        assert!(opener.launched.lock().unwrap().is_empty());
        // A request body is never read: a command smuggled in one changes nothing.
        let path = format!("/v1/installed-apps/{KNOWN_ID}/launch?path=/bin/sh&cmd=id");
        let (status, _) = call(&router, "POST", &path, &[MASTER]).await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(opener.launched.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn needs_a_token_and_the_apps_scope() {
        let opener = Arc::new(FakeOpener::default());
        let (router, _dir) = router(opener.clone());
        let path = format!("/v1/installed-apps/{KNOWN_ID}/launch");
        assert_eq!(
            call(&router, "GET", "/v1/installed-apps", &[]).await.0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            call(&router, "POST", &path, &[]).await.0,
            StatusCode::UNAUTHORIZED
        );

        let plain = [
            ("authorization", "Bearer plain-token"),
            ("origin", "https://plain.example.com"),
        ];
        for (method, uri) in [("GET", "/v1/installed-apps"), ("POST", path.as_str())] {
            let (status, body) = call(&router, method, uri, &plain).await;
            assert_eq!(status, StatusCode::FORBIDDEN);
            assert_eq!(body["error"]["code"], "scope_required");
        }
        assert!(opener.launched.lock().unwrap().is_empty());

        let scoped = [
            ("authorization", "Bearer scoped-token"),
            ("origin", "https://scoped.example.com"),
        ];
        assert_eq!(
            call(&router, "GET", "/v1/installed-apps", &scoped).await.0,
            StatusCode::OK
        );
        assert_eq!(
            call(&router, "POST", &path, &scoped).await.0,
            StatusCode::ACCEPTED
        );
        // A page holding the master token (the dashboard bridge) is held to its origin's scopes.
        let bridge_plain = [MASTER, ("origin", "https://plain.example.com")];
        assert_eq!(
            call(&router, "GET", "/v1/installed-apps", &bridge_plain)
                .await
                .0,
            StatusCode::FORBIDDEN
        );
        let bridge_scoped = [MASTER, ("origin", "https://scoped.example.com")];
        assert_eq!(
            call(&router, "GET", "/v1/installed-apps", &bridge_scoped)
                .await
                .0,
            StatusCode::OK
        );
        // The scoped token is still bound to its own origin.
        let stolen = [
            ("authorization", "Bearer scoped-token"),
            ("origin", "https://plain.example.com"),
        ];
        assert_eq!(
            call(&router, "GET", "/v1/installed-apps", &stolen).await.0,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn an_unsupported_system_says_so_and_capabilities_follow() {
        let opener = Arc::new(FakeOpener {
            unsupported: true,
            ..Default::default()
        });
        let (router, _dir) = router(opener);
        let (status, body) = call(&router, "GET", "/v1/installed-apps", &[MASTER]).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["error"]["code"], "unsupported_capability");
        let (_, caps) = call(&router, "GET", "/v1/capabilities", &[MASTER]).await;
        assert_eq!(caps["features"]["installedApps"]["available"], false);

        let (router, _dir) = self::router(Arc::new(FakeOpener::default()));
        let (_, caps) = call(&router, "GET", "/v1/capabilities", &[MASTER]).await;
        assert_eq!(caps["features"]["installedApps"]["available"], true);
    }

    #[tokio::test]
    async fn connect_requests_carry_validated_scopes() {
        let (router, _dir) = router(Arc::new(FakeOpener::default()));
        let post = |body: &'static str| {
            let router = router.clone();
            async move {
                let mut request = Request::builder()
                    .method("POST")
                    .uri("/v1/connect")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap();
                request
                    .extensions_mut()
                    .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1))));
                router.oneshot(request).await.unwrap().status()
            }
        };
        assert_eq!(
            post(r#"{"name":"Tool","kind":"local","scopes":["shell.exec"]}"#).await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            post(r#"{"name":"Tool","kind":"local","scopes":["apps.launch"]}"#).await,
            StatusCode::ACCEPTED
        );
    }
}
