use axum::{
    extract::{rejection::JsonRejection, FromRequest, Request},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::de::DeserializeOwned;
use validator::Validate;

/// Extractor that deserializes a JSON request body and validates it using `validator::Validate`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ValidatedJson<T>(pub T);

/// Error type returned when JSON extraction or validation fails.
#[derive(Debug)]
pub enum ValidationRejection {
    Json(JsonRejection),
    Validation(validator::ValidationErrors),
}

impl IntoResponse for ValidationRejection {
    fn into_response(self) -> Response {
        match self {
            Self::Json(err) => (
                StatusCode::BAD_REQUEST,
                format!("Invalid JSON payload: {err}"),
            )
                .into_response(),
            Self::Validation(err) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("Validation failed: {err}"),
            )
                .into_response(),
        }
    }
}

impl<T, S> FromRequest<S> for ValidatedJson<T>
where
    T: DeserializeOwned + Validate,
    S: Send + Sync,
{
    type Rejection = ValidationRejection;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(ValidationRejection::Json)?;
        value.validate().map_err(ValidationRejection::Validation)?;
        Ok(Self(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, Request};
    use serde::Deserialize;
    use validator::Validate;

    #[derive(Debug, Deserialize, Validate, PartialEq)]
    struct TestPayload {
        #[validate(length(min = 1))]
        name: String,
        #[validate(range(min = 1, max = 120))]
        age: u8,
    }

    fn build_json_request(body: &'static str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri("/test")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .expect("valid test request")
    }

    #[tokio::test]
    async fn valid_json_payload_is_accepted() {
        let req = build_json_request(r#"{"name":"Alice","age":30}"#);
        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;

        let ValidatedJson(payload) = result.expect("valid payload should be accepted");
        assert_eq!(
            payload,
            TestPayload {
                name: "Alice".to_string(),
                age: 30,
            }
        );
    }

    #[tokio::test]
    async fn invalid_payload_fails_validation_with_client_error() {
        let req = build_json_request(r#"{"name":"","age":0}"#);
        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;

        let err = result.expect_err("invalid payload should be rejected");
        let response = err.into_response();
        assert!(
            response.status().is_client_error(),
            "expected 4xx client error, got {}",
            response.status()
        );
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn empty_payload_is_rejected_with_client_error() {
        let req = build_json_request("");
        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;

        let err = result.expect_err("empty payload should be rejected");
        let response = err.into_response();
        assert!(
            response.status().is_client_error(),
            "expected 4xx client error, got {}",
            response.status()
        );
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn malformed_json_payload_is_rejected_with_client_error() {
        let req = build_json_request(r#"{"name":"Alice","age":"not-a-number"}"#);
        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;

        let err = result.expect_err("malformed JSON should be rejected");
        let response = err.into_response();
        assert!(
            response.status().is_client_error(),
            "expected 4xx client error, got {}",
            response.status()
        );
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
