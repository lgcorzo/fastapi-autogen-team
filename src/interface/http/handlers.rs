use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Deserialize, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct RouteQueryRequest {
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
    pub model: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub object: String,
    pub owned_by: String,
}

#[derive(Debug, Serialize)]
pub struct ModelsResponse {
    pub object: String,
    pub data: Vec<ModelInfo>,
}

pub async fn get_models() -> Response {
    let payload = ModelsResponse {
        object: "list".to_string(),
        data: vec![ModelInfo {
            id: "minimax-m2.7:cloud".to_string(),
            object: "model".to_string(),
            owned_by: "minimax".to_string(),
        }],
    };

    (StatusCode::OK, Json(payload)).into_response()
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

    (
        StatusCode::OK,
        Json(json!({
            "status": "ok",
            "model": payload.model.unwrap_or_else(|| "minimax-m2.7:cloud".to_string())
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
    async fn get_models_returns_ok_with_openai_compatible_list() {
        let response = get_models().await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("failed to read response body");
        let json: Value = serde_json::from_slice(&body).expect("response body is not valid JSON");

        assert_eq!(json["object"], "list");
        let data = json["data"].as_array().expect("data should be an array");
        assert!(
            data.iter().any(|item| item["id"] == "minimax-m2.7:cloud"),
            "expected minimax-m2.7:cloud in models list"
        );
    }

    #[tokio::test]
    async fn route_query_returns_unprocessable_entity_when_messages_empty() {
        let request = RouteQueryRequest {
            messages: vec![],
            model: None,
        };

        let response = route_query(Json(request)).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
