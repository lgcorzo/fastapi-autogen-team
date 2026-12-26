use axum::{
    async_trait,
    extract::{FromRequest, Request},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::de::DeserializeOwned;

pub struct ValidatedJson<T>(pub T);

#[async_trait]
impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(ValidatedJson(value)),
            Err(rejection) => {
                let status = match rejection.status() {
                    StatusCode::PAYLOAD_TOO_LARGE => StatusCode::PAYLOAD_TOO_LARGE,
                    _ => StatusCode::UNPROCESSABLE_ENTITY,
                };

                // Log the detailed error internally to prevent information leakage
                tracing::error!("JSON validation rejection: {}", rejection);

                let details = match status {
                    StatusCode::PAYLOAD_TOO_LARGE => {
                        "The request payload exceeds the maximum allowed size."
                    }
                    _ => "Failed to parse request body as JSON or invalid payload structure.",
                };

                let body = Json(serde_json::json!({
                    "error": status.canonical_reason().unwrap_or("Error"),
                    "details": details
                }));
                Err((status, body).into_response())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Request as HttpRequest},
    };
    use http_body_util::BodyExt;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct TestPayload {
        name: String,
        count: u32,
    }

    #[tokio::test]
    async fn valid_json_payload_is_accepted() {
        let req = HttpRequest::builder()
            .method("POST")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"name":"alice","count":3}"#))
            .unwrap();

        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;
        match result {
            Ok(ValidatedJson(payload)) => {
                assert_eq!(payload.name, "alice");
                assert_eq!(payload.count, 3);
            }
            Err(_) => panic!("expected valid JSON payload to be accepted"),
        }
    }

    #[tokio::test]
    async fn invalid_json_payload_is_rejected_with_unprocessable_entity() {
        let req = HttpRequest::builder()
            .method("POST")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"name":"alice","count":"not-a-number"}"#))
            .unwrap();

        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;
        match result {
            Err(response) => {
                assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
            }
            Ok(_) => panic!("expected invalid JSON payload to be rejected"),
        }
    }

    #[tokio::test]
    async fn malformed_json_payload_returns_formatted_422_response() {
        let req = HttpRequest::builder()
            .method("POST")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"name":"alice", "#))
            .unwrap();

        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;
        match result {
            Err(response) => {
                assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
                let body_bytes = response.into_body().collect().await.unwrap().to_bytes();
                let json: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
                assert_eq!(
                    json,
                    serde_json::json!({
                        "error": "Unprocessable Entity",
                        "details": "Failed to parse request body as JSON or invalid payload structure."
                    })
                );
            }
            Ok(_) => panic!("expected malformed JSON payload to be rejected"),
        }
    }

    #[tokio::test]
    async fn empty_payload_is_rejected_with_unprocessable_entity() {
        let req = HttpRequest::builder()
            .method("POST")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::empty())
            .unwrap();

        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;
        match result {
            Err(response) => {
                assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
            }
            Ok(_) => panic!("expected empty payload to be rejected"),
        }
    }
}
