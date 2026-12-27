use axum::http::{HeaderName, HeaderValue};
use std::env;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;

pub fn security_headers() -> Vec<SetResponseHeaderLayer<HeaderValue>> {
    vec![
        SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("x-content-type-options"),
            HeaderValue::from_static("nosniff"),
        ),
        SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("DENY"),
        ),
        SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("strict-transport-security"),
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        ),
        SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self';",
            ),
        ),
        SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ),
    ]
}

pub fn parse_allowed_origins(raw: &str) -> Vec<HeaderValue> {
    raw.split(',')
        .filter_map(|s| {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<HeaderValue>().ok()
            }
        })
        .collect()
}

pub fn is_wildcard_origin(raw: &str) -> bool {
    raw.trim() == "*"
}

pub fn cors_layer() -> Option<CorsLayer> {
    if let Ok(origins_str) = env::var("ALLOWED_ORIGINS") {
        if !origins_str.trim().is_empty() {
            let cors = CorsLayer::new()
                .allow_methods(tower_http::cors::Any)
                .allow_headers(tower_http::cors::Any);

            let cors = if is_wildcard_origin(&origins_str) {
                cors.allow_origin(tower_http::cors::Any)
            } else {
                let origins = parse_allowed_origins(&origins_str);

                if origins.is_empty() {
                    return None;
                }

                cors.allow_origin(AllowOrigin::list(origins))
            };
            return Some(cors);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
        routing::get,
        Router,
    };
    use std::sync::Mutex;
    use tower::ServiceExt;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn is_wildcard_origin_detects_wildcard() {
        assert!(is_wildcard_origin("*"));
        assert!(is_wildcard_origin(" * "));
        assert!(!is_wildcard_origin(""));
        assert!(!is_wildcard_origin("https://a.example.com"));
    }

    #[test]
    fn parse_allowed_origins_returns_empty_for_empty_or_whitespace() {
        assert!(parse_allowed_origins("").is_empty());
        assert!(parse_allowed_origins("   \t\n  ").is_empty());
        assert!(parse_allowed_origins(", , ,").is_empty());
    }

    #[test]
    fn parse_allowed_origins_parses_comma_separated_values_with_whitespace() {
        let origins = parse_allowed_origins("  https://a.example.com ,  https://b.example.com , ");
        assert_eq!(
            origins,
            vec![
                HeaderValue::from_static("https://a.example.com"),
                HeaderValue::from_static("https://b.example.com"),
            ]
        );
    }

    #[test]
    fn parse_allowed_origins_skips_invalid_header_values() {
        let origins = parse_allowed_origins(
            "https://valid.example.com, https://bad\norigin.example.com, https://also-valid.example.com",
        );
        assert_eq!(
            origins,
            vec![
                HeaderValue::from_static("https://valid.example.com"),
                HeaderValue::from_static("https://also-valid.example.com"),
            ]
        );
    }

    #[tokio::test]
    async fn security_headers_sets_all_five_headers() {
        let mut app = Router::new().route("/test", get(|| async { "ok" }));
        for layer in security_headers() {
            app = app.layer(layer);
        }

        let response = app
            .oneshot(Request::builder().uri("/test").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers();
        assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
        assert_eq!(headers.get("x-frame-options").unwrap(), "DENY");
        assert_eq!(
            headers.get("strict-transport-security").unwrap(),
            "max-age=31536000; includeSubDomains"
        );
        assert_eq!(
            headers.get("content-security-policy").unwrap(),
            "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self';"
        );
        assert_eq!(
            headers.get("referrer-policy").unwrap(),
            "strict-origin-when-cross-origin"
        );
    }

    #[test]
    fn cors_layer_returns_none_when_unset() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::remove_var("ALLOWED_ORIGINS");
        assert!(cors_layer().is_none());
    }

    #[test]
    fn cors_layer_returns_none_when_empty_or_whitespace() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::set_var("ALLOWED_ORIGINS", "");
        assert!(cors_layer().is_none());

        env::set_var("ALLOWED_ORIGINS", "   \t\n  ");
        assert!(cors_layer().is_none());
        env::remove_var("ALLOWED_ORIGINS");
    }

    #[test]
    fn cors_layer_returns_none_for_invalid_values() {
        let _guard = ENV_LOCK.lock().unwrap();
        env::set_var("ALLOWED_ORIGINS", ",,,");
        assert!(cors_layer().is_none());

        env::set_var("ALLOWED_ORIGINS", "https://example.com\ninvalid");
        assert!(cors_layer().is_none());
        env::remove_var("ALLOWED_ORIGINS");
    }

    #[tokio::test]
    async fn cors_layer_allows_any_origin_for_wildcard() {
        let layer = {
            let _guard = ENV_LOCK.lock().unwrap();
            env::set_var("ALLOWED_ORIGINS", "*");
            let layer = cors_layer().expect("wildcard should produce a CorsLayer");
            env::remove_var("ALLOWED_ORIGINS");
            layer
        };

        let app = Router::new()
            .route("/test", get(|| async { "ok" }))
            .layer(layer);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/test")
                    .header("origin", "https://example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(
            response
                .headers()
                .get("access-control-allow-origin")
                .unwrap(),
            "*"
        );
    }

    #[tokio::test]
    async fn cors_layer_allows_only_explicit_origins() {
        let layer = {
            let _guard = ENV_LOCK.lock().unwrap();
            env::set_var(
                "ALLOWED_ORIGINS",
                "https://a.example.com, https://b.example.com",
            );
            let layer = cors_layer().expect("explicit origins should produce a CorsLayer");
            env::remove_var("ALLOWED_ORIGINS");
            layer
        };

        let app = Router::new()
            .route("/test", get(|| async { "ok" }))
            .layer(layer);

        let resp_a = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/test")
                    .header("origin", "https://a.example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp_a.headers().get("access-control-allow-origin").unwrap(),
            "https://a.example.com"
        );

        let resp_b = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/test")
                    .header("origin", "https://b.example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp_b.headers().get("access-control-allow-origin").unwrap(),
            "https://b.example.com"
        );

        let resp_other = app
            .oneshot(
                Request::builder()
                    .uri("/test")
                    .header("origin", "https://evil.example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(resp_other
            .headers()
            .get("access-control-allow-origin")
            .is_none());
    }
}
