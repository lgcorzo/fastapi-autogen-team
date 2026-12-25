use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct ModelInfo {
    pub id: String,
    pub object: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct ModelsResponse {
    pub object: String,
    pub data: Vec<ModelInfo>,
}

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
pub struct RouteQueryResponse {
    pub id: String,
    pub object: String,
    pub model: String,
}

pub async fn get_models() -> Response {
    let payload = ModelsResponse {
        object: "list".to_string(),
        data: vec![ModelInfo {
            id: "minimax-m2.7:cloud".to_string(),
            object: "model".to_string(),
        }],
    };
    (StatusCode::OK, Json(payload)).into_response()
}

pub async fn route_query(Json(payload): Json<RouteQueryRequest>) -> Response {
    if payload.messages.is_empty() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(serde_json::json!({
                "error": "messages must not be empty"
            })),
        )
            .into_response();
    }

    let model = payload
        .model
        .unwrap_or_else(|| "minimax-m2.7:cloud".to_string());

    let response = RouteQueryResponse {
        id: "chatcmpl-local".to_string(),
        object: "chat.completion".to_string(),
        model,
    };

    (StatusCode::OK, Json(response)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn get_models_returns_ok_with_expected_model_list() {
        let response = get_models().await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body should be readable");
        let parsed: serde_json::Value =
            serde_json::from_slice(&body).expect("response body should be valid JSON");

        assert_eq!(parsed["object"], "list");
        let data = parsed["data"]
            .as_array()
            .expect("data field should be an array");
        assert!(
            data.iter().any(|m| m["id"] == "minimax-m2.7:cloud"),
            "expected minimax-m2.7:cloud in models list"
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
