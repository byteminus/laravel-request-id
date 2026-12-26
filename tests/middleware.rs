use axum::body::Body;
use axum::{routing::get, Router};
use http::{HeaderMap, HeaderValue, Request, StatusCode};
use laravel_request_id::{RequestIdLayer, REQUEST_ID_HEADER};
use tower::ServiceExt;
use uuid::{Uuid, Version};

fn router(layer: RequestIdLayer) -> Router {
    Router::new()
        .route(
            "/",
            get(|headers: HeaderMap| async move {
                let observed = headers.get(REQUEST_ID_HEADER).unwrap().clone();
                (
                    StatusCode::BAD_REQUEST,
                    [
                        ("x-observed-id", observed),
                        ("x-request-id", HeaderValue::from_static("override-me")),
                    ],
                )
            }),
        )
        .layer(layer)
}

fn check_generated_id(id: &HeaderValue) {
    let parsed = Uuid::parse_str(id.to_str().unwrap()).unwrap();
    assert_eq!(parsed.get_version(), Some(Version::Random));
}

fn request() -> Request<Body> {
    Request::new(Body::empty())
}

#[tokio::test]
async fn generates_distinct_ids_and_propagates_to_error_responses() {
    let app = router(RequestIdLayer::new());
    let first = app.clone().oneshot(request()).await.unwrap();
    let second = app.oneshot(request()).await.unwrap();

    assert_eq!(first.status(), StatusCode::BAD_REQUEST);
    let first_id = &first.headers()[REQUEST_ID_HEADER];
    let second_id = &second.headers()[REQUEST_ID_HEADER];
    check_generated_id(first_id);
    assert_eq!(first_id, &first.headers()["x-observed-id"]);
    assert_ne!(first_id, second_id);
}

#[tokio::test]
async fn discards_a_client_id_by_default() {
    let mut req = request();
    req.headers_mut()
        .insert(REQUEST_ID_HEADER, HeaderValue::from_static("client"));
    let response = router(RequestIdLayer::new()).oneshot(req).await.unwrap();
    check_generated_id(&response.headers()[REQUEST_ID_HEADER]);
}

#[tokio::test]
async fn preserves_a_valid_trusted_id_at_the_length_boundary() {
    let mut req = request();
    let accepted = HeaderValue::from_str(&format!("proxy-id._{}", "x".repeat(54))).unwrap();
    assert_eq!(accepted.as_bytes().len(), 64);
    req.headers_mut()
        .insert(REQUEST_ID_HEADER, accepted.clone());

    let response = router(RequestIdLayer::new().accept_incoming(true))
        .oneshot(req)
        .await
        .unwrap();
    assert_eq!(&response.headers()[REQUEST_ID_HEADER], &accepted);
    assert_eq!(&response.headers()["x-observed-id"], &accepted);
}

#[tokio::test]
async fn replaces_empty_oversized_or_ambiguous_values() {
    let app = router(RequestIdLayer::new().accept_incoming(true));
    let oversized = "x".repeat(65);
    for ids in [
        vec![""],
        vec![&oversized],
        vec!["includes space"],
        vec!["combined,values"],
        vec!["first", "second"],
    ] {
        let mut req = request();
        for id in ids {
            req.headers_mut()
                .append(REQUEST_ID_HEADER, HeaderValue::from_str(id).unwrap());
        }
        let response = app.clone().oneshot(req).await.unwrap();
        check_generated_id(&response.headers()[REQUEST_ID_HEADER]);
    }
}
