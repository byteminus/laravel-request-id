# Laravel Request ID

Laravel Request ID is a Tower middleware for Laravel Rust that assigns a correlation ID to an HTTP request and returns the same value in its `X-Request-ID` response header. Use the ID to match request logs to client reports.

## Install

From your Laravel Rust application directory, add the package from the v1.0.0 tag:

```sh
cargo add laravel-request-id --git https://github.com/byteminus/laravel-request-id --tag v1.0.0
```

## Register the middleware

Add the layer to the existing middleware configuration in `src/app.rs`:

```rust
use laravel::http::layer;
use laravel::prelude::*;
use laravel_request_id::RequestIdLayer;

fn attach_request_ids() {
    let _ = Application::configure().with_middleware(|middleware, _| {
        middleware.prepend(layer(RequestIdLayer::new()));
    });
}
```

Keep the rest of your application's builder chain and launch code in place. Put the layer ahead of middleware that reads the request ID. Laravel Rust accepts Tower layers through its [documented middleware interface](https://laravel.com/rust/docs/middleware#tower-layers).

## Verify

Run your application and request an existing route, replacing the URL if your app uses another host or port:

```sh
curl -i http://localhost:8000/
```

The result includes an `X-Request-ID` header. The same header is accessible from the request headers in handlers and middleware. For a standalone Axum router, register the layer with `Router::layer(RequestIdLayer::new())`.

## Deployment behavior

- The default generates a fresh UUID v4 for each request, even if the client supplied one.
- Behind a proxy that strips or overwrites client IDs, call `RequestIdLayer::new().accept_incoming(true)` to preserve valid IDs. A valid input is one header with 1–64 ASCII characters from letters, digits, hyphen, underscore and period. Missing, invalid or repeated values get a fresh UUID.
- The same ID is emitted for HTTP error responses that pass through the layer. A shared cache may replay a stored response header if it serves requests ahead of the application.
- Use IDs for correlation only. They confer no identity, authorization or idempotency.

Run `cargo test --all-targets` to verify request and response behavior against Axum.

MIT licensed. An independent Byteminus package.


See the package documentation for Laravel Rust integration. This release documents compatibility with the Laravel Rust 0.2 API.
