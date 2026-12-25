use axum::{
    extract::{FromRequest, Json, Request},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::de::DeserializeOwned;
use validator::Validate;

/// Extractor that deserializes a JSON request body and validates it using `validator::Validate`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ValidatedJson<T>(pub T);

#[derive(Debug)]
pub enum ValidationRejection {
    InvalidJson(axum::extract::rejection::JsonRejection),
    ValidationError(validator::ValidationErrors),
}

impl IntoResponse for ValidationRejection {
    fn into_response(self) -> Response {
        match self {
            ValidationRejection::InvalidJson(rejection) => rejection.into_response(),
            ValidationRejection::ValidationError(errors) => {
                (StatusCode::UNPROCESSABLE_ENTITY, errors.to_string()).into_response()
            }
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
            .map_err(ValidationRejection::InvalidJson)?;
        value
            .validate()
            .map_err(ValidationRejection::ValidationError)?;
        Ok(ValidatedJson(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Method},
    };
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
            .method(Method::POST)
            .uri("/test")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap()
    }

    #[tokio::test]
    async fn accepts_valid_json_payload() {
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
    async fn rejects_empty_payload_with_client_error() {
        let req = build_json_request("");
        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;

        let rejection = result.expect_err("empty payload should be rejected");
        let response = rejection.into_response();
        assert!(response.status().is_client_error());
    }

    #[tokio::test]
    async fn rejects_malformed_json_with_client_error() {
        let req = build_json_request("{invalid-json");
        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;

        let rejection = result.expect_err("malformed json should be rejected");
        let response = rejection.into_response();
        assert!(response.status().is_client_error());
    }

    #[tokio::test]
    async fn rejects_invalid_fields_with_unprocessable_entity() {
        let req = build_json_request(r#"{"name":"","age":200}"#);
        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;

        let rejection = result.expect_err("invalid fields should fail validation");
        let response = rejection.into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
