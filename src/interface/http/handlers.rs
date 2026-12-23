use axum::{
    extract::Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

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
pub struct ErrorResponse {
    pub error: String,
}

pub async fn get_models() -> Response {
    let payload = ModelsResponse {
        object: "list".to_string(),
        data: vec![ModelInfo {
            id: "minimax-m2.7:cloud".to_string(),
            object: "model".to_string(),
            owned_by: "zeroclaw".to_string(),
        }],
    };

    (StatusCode::OK, Json(payload)).into_response()
}

pub async fn route_query(Json(req): Json<RouteQueryRequest>) -> Response {
    if req.messages.is_empty() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(ErrorResponse {
                error: "messages must not be empty".to_string(),
            }),
        )
            .into_response();
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "routed",
            "model": req.model.unwrap_or_else(|| "minimax-m2.7:cloud".to_string()),
        })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn test_get_models_returns_ok_with_minimax_model() {
        let response = get_models().await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("failed to read response body");
        let json: serde_json::Value =
            serde_json::from_slice(&body).expect("response body is not valid JSON");

        assert_eq!(json["object"], "list");
        let data = json["data"].as_array().expect("data must be an array");
        assert!(
            data.iter().any(|item| item["id"] == "minimax-m2.7:cloud"),
            "expected data to contain minimax-m2.7:cloud"
        );
    }

    #[tokio::test]
    async fn test_route_query_empty_messages_returns_unprocessable_entity() {
        let req = RouteQueryRequest {
            model: Some("minimax-m2.7:cloud".to_string()),
            messages: vec![],
        };

        let response = route_query(Json(req)).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
