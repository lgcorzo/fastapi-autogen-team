use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
pub struct RouteQueryRequest {
    #[serde(default)]
    pub messages: Vec<Value>,
}

#[derive(Debug, Serialize)]
pub struct ModelInfo {
    pub id: &'static str,
    pub object: &'static str,
    pub owned_by: &'static str,
}

#[derive(Debug, Serialize)]
pub struct ModelsResponse {
    pub object: &'static str,
    pub data: Vec<ModelInfo>,
}

pub async fn get_models() -> Response {
    let body = ModelsResponse {
        object: "list",
        data: vec![ModelInfo {
            id: "minimax-m2.7:cloud",
            object: "model",
            owned_by: "zeroclaw",
        }],
    };
    (StatusCode::OK, Json(body)).into_response()
}

pub async fn route_query(Json(payload): Json<RouteQueryRequest>) -> Response {
    if payload.messages.is_empty() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "messages must not be empty" })),
        )
            .into_response();
    }

    (StatusCode::OK, Json(json!({ "status": "ok" }))).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn get_models_returns_ok_with_openai_list_containing_minimax() {
        let response = get_models().await;
        assert_eq!(response.status(), StatusCode::OK);

        let body_bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("failed to read response body");
        let json: Value =
            serde_json::from_slice(&body_bytes).expect("response body is not valid JSON");

        assert_eq!(json["object"], "list");
        let data = json["data"].as_array().expect("data should be an array");
        assert!(
            data.iter().any(|m| m["id"] == "minimax-m2.7:cloud"),
            "expected data to contain model minimax-m2.7:cloud, got: {json}"
        );
    }

    #[tokio::test]
    async fn route_query_returns_422_when_messages_is_empty() {
        let payload = RouteQueryRequest { messages: vec![] };
        let response = route_query(Json(payload)).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
