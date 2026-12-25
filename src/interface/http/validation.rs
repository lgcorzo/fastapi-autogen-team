use axum::{
    async_trait,
    extract::{rejection::JsonRejection, FromRequest, Request},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::de::DeserializeOwned;
use validator::Validate;

#[derive(Debug, Clone, Copy, Default)]
pub struct ValidatedJson<T>(pub T);

#[async_trait]
impl<T, S> FromRequest<S> for ValidatedJson<T>
where
    T: DeserializeOwned + Validate,
    S: Send + Sync,
{
    type Rejection = ValidationError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(ValidationError::JsonRejection)?;
        value.validate().map_err(ValidationError::Validation)?;
        Ok(ValidatedJson(value))
    }
}

#[derive(Debug)]
pub enum ValidationError {
    JsonRejection(JsonRejection),
    Validation(validator::ValidationErrors),
}

impl IntoResponse for ValidationError {
    fn into_response(self) -> Response {
        match self {
            ValidationError::JsonRejection(rejection) => {
                (rejection.status(), rejection.body_text()).into_response()
            }
            ValidationError::Validation(errors) => {
                (StatusCode::UNPROCESSABLE_ENTITY, errors.to_string()).into_response()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{header, Method, Request},
    };
    use serde::Deserialize;
    use validator::Validate;

    #[derive(Debug, Deserialize, Validate, PartialEq)]
    struct TestPayload {
        #[validate(length(min = 1))]
        name: String,
        #[validate(range(min = 1))]
        age: u32,
    }

    fn build_json_request(body: &'static str) -> Request<Body> {
        Request::builder()
            .method(Method::POST)
            .uri("/")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .expect("valid test request")
    }

    #[tokio::test]
    async fn accepts_valid_json_payload() {
        let req = build_json_request(r#"{"name":"Alice","age":30}"#);
        let result = ValidatedJson::<TestPayload>::from_request(req, &()).await;

        assert!(result.is_ok());
        let ValidatedJson(payload) = result.unwrap();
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
        let err = ValidatedJson::<TestPayload>::from_request(req, &())
            .await
            .expect_err("empty payload must be rejected");

        let response = err.into_response();
        assert!(response.status().is_client_error());
    }

    #[tokio::test]
    async fn rejects_malformed_json_with_client_error() {
        let req = build_json_request(r#"{"name": "Alice", "age": }"#);
        let err = ValidatedJson::<TestPayload>::from_request(req, &())
            .await
            .expect_err("malformed JSON must be rejected");

        let response = err.into_response();
        assert!(response.status().is_client_error());
    }

    #[tokio::test]
    async fn rejects_validation_failure_with_unprocessable_entity() {
        let req = build_json_request(r#"{"name":"","age":0}"#);
        let err = ValidatedJson::<TestPayload>::from_request(req, &())
            .await
            .expect_err("invalid field values must be rejected");

        let response = err.into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
