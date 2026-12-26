use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{sse::Event, IntoResponse, Sse},
    Json,
};
use futures::StreamExt;
use serde_json::json;
use std::convert::Infallible;
use std::sync::Arc;

use crate::application::dtos::{HealthStatus, Input};
use crate::domain::agent::team::AgentEvent;
use crate::interface::http::routes::AppState;
use crate::interface::http::validation::ValidatedJson;

pub async fn docs_redirect() -> impl IntoResponse {
    (
        StatusCode::SEE_OTHER,
        [("Location", "https://agent-team.com/docs")],
    )
}

pub async fn health_check() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(HealthStatus {
            status: "ok".to_string(),
            service: "fastapi-autogen-team".to_string(),
        }),
    )
}

pub async fn get_models() -> impl IntoResponse {
    let model_info = json!({
        "object": "list",
        "data": [
            {
                "id": "minimax-m2.7:cloud",
                "object": "model",
                "created": 1686935002,
                "owned_by": "openai-compatible",
                "permission": [],
                "root": "minimax-m2.7:cloud",
                "parent": null,
            }
        ]
    });
    Json(model_info)
}

pub async fn route_query(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ValidatedJson(request): ValidatedJson<Input>,
) -> impl IntoResponse {
    // Basic Header Sanitization
    let _auth = headers.get("authorization");

    // Validation: Empty messages
    if request.messages.is_empty() {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "Unprocessable Entity",
                "details": "messages list cannot be empty"
            })),
        )
            .into_response();
    }

    if request.stream.unwrap_or(false) {
        let model = request.model.clone();
        match state.team.run_stream(request).await {
            Ok(stream) => {
                let id = format!("chatcmpl-{}", chrono::Utc::now().timestamp_millis());
                let created = chrono::Utc::now().timestamp() as u64;

                let id_role = id.clone();
                let model_role = model.clone();
                let role_chunk = json!({
                    "id": id_role,
                    "object": "chat.completion.chunk",
                    "created": created,
                    "model": model_role,
                    "choices": [{
                        "delta": { "role": "assistant" },
                        "index": 0,
                        "finish_reason": null
                    }]
                });

                let role_stream = futures::stream::once(async move {
                    Ok::<Event, Infallible>(Event::default().data(role_chunk.to_string()))
                });

                let content_stream = stream.flat_map(move |res| {
                    let events: Vec<Result<Event, Infallible>> = match res {
                        // --- Progress event: planner / searcher stage update ---
                        Ok(AgentEvent::Progress { stage, message }) => {
                            let chunk = json!({
                                "id": id,
                                "object": "chat.completion.chunk",
                                "created": created,
                                "model": model,
                                "choices": [{
                                    "delta": {
                                        "content": "",
                                        "reasoning_content": format!("[{}] {}\n", stage, message)
                                    },
                                    "index": 0,
                                    "finish_reason": null
                                }]
                            });
                            vec![Ok(Event::default().data(chunk.to_string()))]
                        }

                        // --- Delta event: a single QA streaming token ---
                        Ok(AgentEvent::Delta(content)) => {
                            let has_terminate = content.contains("TERMINATE");
                            let cleaned_content = if has_terminate {
                                content.replace("TERMINATE", "")
                            } else {
                                content
                            };

                            let finish_reason = if has_terminate {
                                Some("stop")
                            } else {
                                None
                            };

                            let chunk = json!({
                                "id": id,
                                "object": "chat.completion.chunk",
                                "created": created,
                                "model": model,
                                "choices": [{
                                    "delta": { "content": cleaned_content },
                                    "index": 0,
                                    "finish_reason": finish_reason
                                }]
                            });
                            vec![Ok(Event::default().data(chunk.to_string()))]
                        }

                        // --- Done event: emit final finish_reason=stop chunk before [DONE] ---
                        Ok(AgentEvent::Done) => {
                            let stop_chunk = json!({
                                "id": id,
                                "object": "chat.completion.chunk",
                                "created": created,
                                "model": model,
                                "choices": [{
                                    "delta": {},
                                    "index": 0,
                                    "finish_reason": "stop"
                                }]
                            });
                            vec![
                                Ok(Event::default().data(stop_chunk.to_string())),
                                Ok(Event::default().data("[DONE]")),
                            ]
                        }

                        // --- Error: surface as a delta with generic error content to avoid info leakage ---
                        Err(e) => {
                            tracing::error!("Stream error: {}", e);
                            let chunk = json!({
                                "id": id,
                                "object": "chat.completion.chunk",
                                "created": created,
                                "model": model,
                                "choices": [{
                                    "delta": {
                                        "content": "\nAn error occurred while processing the request."
                                    },
                                    "index": 0,
                                    "finish_reason": "stop"
                                }]
                            });
                            vec![Ok(Event::default().data(chunk.to_string()))]
                        }
                    };
                    futures::stream::iter(events)
                });

                let sse_stream = role_stream.chain(content_stream);
                return Sse::new(sse_stream)
                    .keep_alive(axum::response::sse::KeepAlive::default())
                    .into_response();
            }
            Err(e) => {
                tracing::error!("Error initializing stream: {}", e);
                let once_stream = futures::stream::once(async move {
                    Ok::<Event, Infallible>(Event::default().data("[DONE]"))
                });
                return Sse::new(once_stream)
                    .keep_alive(axum::response::sse::KeepAlive::default())
                    .into_response();
            }
        }
    }

    // Non-streaming path — unchanged
    let response = match state.team.run(request).await {
        Ok(res) => res,
        Err(e) => {
            tracing::error!("Error running team: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "error": "Internal Server Error",
                    "details": "An error occurred while processing the request."
                })),
            )
                .into_response();
        }
    };

    let output = json!({
        "id": "chatcmpl-default",
        "object": "chat.completion",
        "created": chrono::Utc::now().timestamp(),
        "model": "minimax-m2.7:cloud",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": response,
            },
            "finish_reason": "stop"
        }],
        "usage": {
            "prompt_tokens": 0,
            "completion_tokens": 0,
            "total_tokens": 0
        }
    });

    Json(output).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::agent::team::AgentTeam;
    use http_body_util::BodyExt;

    #[tokio::test]
    async fn test_health_check_returns_ok_with_expected_json() {
        let response = health_check().await.into_response();
        assert_eq!(response.status(), StatusCode::OK);

        let body_bytes = response
            .into_body()
            .collect()
            .await
            .expect("failed to collect response body")
            .to_bytes();
        let json: serde_json::Value =
            serde_json::from_slice(&body_bytes).expect("response body is not valid JSON");

        assert_eq!(
            json,
            json!({
                "status": "ok",
                "service": "fastapi-autogen-team"
            })
        );
    }

    #[tokio::test]
    async fn test_get_models_returns_ok_with_expected_json() {
        let response = get_models().await.into_response();
        assert_eq!(response.status(), StatusCode::OK);

        let body_bytes = response
            .into_body()
            .collect()
            .await
            .expect("failed to collect response body")
            .to_bytes();
        let json: serde_json::Value =
            serde_json::from_slice(&body_bytes).expect("response body is not valid JSON");

        assert_eq!(json["object"], "list");
        let data = json["data"].as_array().expect("data should be an array");
        assert!(!data.is_empty());
        assert_eq!(data[0]["id"], "minimax-m2.7:cloud");
    }

    #[tokio::test]
    async fn test_route_query_empty_messages_returns_unprocessable_entity() {
        std::env::set_var("LITELLM_API_KEY", "test-dummy-key");
        let team = AgentTeam::new()
            .await
            .expect("failed to create AgentTeam with dummy key");
        let state = Arc::new(AppState { team });

        let input = Input {
            model: "minimax-m2.7:cloud".to_string(),
            user: None,
            messages: vec![],
            temperature: None,
            top_p: None,
            presence_penalty: None,
            frequency_penalty: None,
            stream: None,
        };

        let response = route_query(State(state), HeaderMap::new(), ValidatedJson(input))
            .await
            .into_response();

        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let body_bytes = response
            .into_body()
            .collect()
            .await
            .expect("failed to collect response body")
            .to_bytes();
        let json: serde_json::Value =
            serde_json::from_slice(&body_bytes).expect("response body is not valid JSON");

        assert_eq!(json["error"], "Unprocessable Entity");
        assert_eq!(json["details"], "messages list cannot be empty");
    }
}
