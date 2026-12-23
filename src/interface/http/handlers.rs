use axum::{
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub object: String,
    pub owned_by: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ModelListResponse {
    pub object: String,
    pub data: Vec<ModelInfo>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RouteQueryRequest {
    pub model: Option<String>,
    pub messages: Vec<ChatMessage>,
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

pub async fn route_query(Json(payload): Json<RouteQueryRequest>) -> impl IntoResponse {
    if payload.messages.is_empty() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "messages must not be empty"
            })),
        )
            .into_response();
    }

    (
        StatusCode::OK,
        Json(json!({
            "object": "chat.completion",
            "model": payload.model.unwrap_or_else(|| "minimax-m2.7:cloud".to_string()),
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
    async fn get_models_returns_ok_with_minimax_model() {
        let response = get_models().await.into_response();
        assert_eq!(response.status(), StatusCode::OK);

        let body_bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("failed to read response body");
        let body: Value =
            serde_json::from_slice(&body_bytes).expect("response body is not valid JSON");

        assert_eq!(body["object"], "list");
        let data = body["data"].as_array().expect("data field must be an array");
        assert!(
            data.iter().any(|item| item["id"] == "minimax-m2.7:cloud"),
            "expected minimax-m2.7:cloud in data: {body}"
        );
    }

    #[tokio::test]
    async fn route_query_returns_unprocessable_entity_when_messages_empty() {
        let payload = RouteQueryRequest {
            model: Some("minimax-m2.7:cloud".to_string()),
            messages: vec![],
        };

        let response = route_query(Json(payload)).await.into_response();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
