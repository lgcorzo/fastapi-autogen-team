use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct RouteQueryRequest {
    pub model: Option<String>,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub object: String,
    pub owned_by: String,
}

#[derive(Debug, Serialize)]
pub struct ModelListResponse {
    pub object: String,
    pub data: Vec<ModelInfo>,
}

pub async fn get_models() -> impl IntoResponse {
    let response = ModelListResponse {
        object: "list".to_string(),
        data: vec![ModelInfo {
            id: "minimax-m2.7:cloud".to_string(),
            object: "model".to_string(),
            owned_by: "minimax".to_string(),
        }],
    };

    (StatusCode::OK, Json(response))
}

pub async fn route_query(Json(payload): Json<RouteQueryRequest>) -> Response {
    if payload.messages.is_empty() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": {
                    "message": "messages must not be empty",
                    "type": "invalid_request_error"
                }
            })),
        )
            .into_response();
    }

    let model = payload
        .model
        .unwrap_or_else(|| "minimax-m2.7:cloud".to_string());

    (
        StatusCode::OK,
        Json(json!({
            "id": "chatcmpl-local",
            "object": "chat.completion",
            "model": model,
            "choices": []
        })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use serde_json::Value;

    #[tokio::test]
    async fn get_models_returns_ok_with_expected_model_list() {
        let response = get_models().await.into_response();
        assert_eq!(response.status(), StatusCode::OK);

        let body_bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("failed to read response body");
        let body: Value =
            serde_json::from_slice(&body_bytes).expect("response body should be valid JSON");

        assert_eq!(body["object"], "list");
        let data = body["data"]
            .as_array()
            .expect("data field should be a JSON array");
        assert!(
            data.iter().any(|item| item["id"] == "minimax-m2.7:cloud"),
            "expected model list to contain minimax-m2.7:cloud"
        );
    }

    #[tokio::test]
    async fn route_query_returns_unprocessable_entity_when_messages_empty() {
        let request = RouteQueryRequest {
            model: Some("minimax-m2.7:cloud".to_string()),
            messages: vec![],
        };

        let response = route_query(Json(request)).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
