use axum::{
    extract::{FromRequest, Request, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::de::DeserializeOwned;
use validator::Validate;

#[derive(Debug)]
pub struct ValidatedJson<T>(pub T);

#[derive(Debug)]
pub enum ValidationError {
    Json(JsonRejection),
    Validation(validator::ValidationErrors),
}

impl IntoResponse for ValidationError {
    fn into_response(self) -> Response {
        match self {
            ValidationError::Json(rejection) => {
                (rejection.status(), rejection.body_text()).into_response()
            }
            ValidationError::Validation(errors) => {
                (StatusCode::UNPROCESSABLE_ENTITY, format!("Validation error: {errors}"))
                    .into_response()
            }
        }
    }
}

impl<T, S> FromRequest<S> for ValidatedJson<T>
where
    T: DeserializeOwned + Validate,
    S: Send + Sync,
{
    type Rejection = ValidationError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(ValidationError::Json)?;

        value.validate().map_err(ValidationError::Validation)?;

        Ok(ValidatedJson(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Method, Request as HttpRequest},
    };
    use serde::Deserialize;
    use validator::Validate;

    #[derive(Debug, Deserialize, Validate, PartialEq)]
    struct TestPayload {
        #[validate(length(min = 3))]
        name: String,
        #[validate(range(min = 1, max = 120))]
        age: u8,
    }

    fn build_json_request(body: &'static str) -> Request {
        HttpRequest::builder()
            .method(Method::POST)
            .uri("/test")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .expect("valid request")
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
    async fn rejects_invalid_validation_payload_with_client_error() {
        let req = build_json_request(r#"{"name":"Al","age":0}"#);

        let err = ValidatedJson::<TestPayload>::from_request(req, &())
            .await
            .expect_err("invalid payload should be rejected");

        let response = err.into_response();
        assert!(response.status().is_client_error());
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn rejects_malformed_json_payload_with_client_error() {
        let req = build_json_request(r#"{"name":"Alice","age":"not_a_number"}"#);

        let err = ValidatedJson::<TestPayload>::from_request(req, &())
            .await
            .expect_err("malformed JSON should be rejected");

        let response = err.into_response();
        assert!(response.status().is_client_error());
    }

    #[tokio::test]
    async fn rejects_empty_payload_with_client_error() {
        let req = build_json_request("");

        let err = ValidatedJson::<TestPayload>::from_request(req, &())
            .await
            .expect_err("empty payload should be rejected");

        let response = err.into_response();
        assert!(response.status().is_client_error());
    }
}
