//! Assign an HTTP request ID and propagate it to the response.
//!
//! Attach [`RequestIdLayer`] to your Laravel Rust application or Tower service.

#![forbid(unsafe_code)]

use http::{HeaderMap, HeaderName, HeaderValue, Request, Response};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use tower_layer::Layer;
use tower_service::Service;
use uuid::Uuid;

/// The name used for the correlation header.
pub const REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// Assign a UUID v4 by default or preserve valid IDs provided by a trusted hop.
#[derive(Clone, Copy, Debug, Default)]
pub struct RequestIdLayer {
    accept_incoming: bool,
}

impl RequestIdLayer {
    /// Generate a fresh ID for every request.
    pub fn new() -> Self {
        Self::default()
    }

    /// Preserve a valid incoming ID when a trusted proxy controls the header.
    ///
    /// The proxy must strip client-supplied IDs or replace them with trusted values.
    pub fn accept_incoming(mut self, accept: bool) -> Self {
        self.accept_incoming = accept;
        self
    }
}

impl<S> Layer<S> for RequestIdLayer {
    type Service = RequestId<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RequestId {
            inner,
            accept_incoming: self.accept_incoming,
        }
    }
}

/// The Tower service constructed by [`RequestIdLayer`].
#[derive(Clone, Debug)]
pub struct RequestId<S> {
    inner: S,
    accept_incoming: bool,
}

impl<S, RequestBody, ResponseBody> Service<Request<RequestBody>> for RequestId<S>
where
    S: Service<Request<RequestBody>, Response = Response<ResponseBody>>,
    S::Future: Send + 'static,
{
    type Response = Response<ResponseBody>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, mut request: Request<RequestBody>) -> Self::Future {
        let id = if self.accept_incoming {
            incoming_id(request.headers()).cloned()
        } else {
            None
        }
        .unwrap_or_else(generate_id);

        request.headers_mut().insert(REQUEST_ID_HEADER, id.clone());
        let response = self.inner.call(request);

        Box::pin(async move {
            let mut response = response.await?;
            response.headers_mut().insert(REQUEST_ID_HEADER, id);
            Ok(response)
        })
    }
}

fn generate_id() -> HeaderValue {
    let encoded = Uuid::new_v4().hyphenated().to_string();
    HeaderValue::from_str(&encoded).expect("a UUID contains only ASCII hex digits and hyphens")
}

fn incoming_id(headers: &HeaderMap) -> Option<&HeaderValue> {
    let mut values = headers.get_all(REQUEST_ID_HEADER).iter();
    let value = values.next()?;
    let bytes = value.as_bytes();

    if values.next().is_some() || !(1..=64).contains(&bytes.len()) {
        return None;
    }

    bytes
        .iter()
        .all(|&byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        .then_some(value)
}
