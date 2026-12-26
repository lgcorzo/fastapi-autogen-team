use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthStatus {
    pub status: String,
    pub service: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ImageUrl {
    pub url: String,
    pub detail: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "type")]
pub enum Content {
    #[serde(rename = "image_url")]
    Image { image_url: ImageUrl },
    #[serde(rename = "text")]
    Text { text: String },
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModelInformation {
    pub id: String,
    pub name: String,
    pub description: String,
    pub pricing: HashMap<String, Value>,
    pub context_length: u32,
    pub architecture: HashMap<String, Value>,
    pub top_provider: HashMap<String, Value>,
    pub per_request_limits: Option<HashMap<String, Value>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Message {
    pub role: String,
    pub content: ContentType,
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(untagged)]
pub enum ContentType {
    String(String),
    List(Vec<Content>),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Input {
    pub model: String,
    pub user: Option<String>,
    pub messages: Vec<Message>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub presence_penalty: Option<f32>,
    pub frequency_penalty: Option<f32>,
    pub stream: Option<bool>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Output {
    pub id: String,
    pub object: String,
    pub created: i64,
    pub model: String,
    pub choices: Vec<HashMap<String, Value>>,
    pub usage: HashMap<String, Value>,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            id: "".to_string(),
            object: "chat.completion".to_string(),
            created: chrono::Utc::now().timestamp(),
            model: "".to_string(),
            choices: vec![],
            usage: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_content_text_serialization_and_deserialization() {
        let content = Content::Text {
            text: "Hello, world!".to_string(),
        };

        let json = serde_json::to_value(&content).expect("serialize Content::Text");
        assert_eq!(json["type"], "text");
        assert_eq!(json["text"], "Hello, world!");

        let deserialized: Content =
            serde_json::from_value(json).expect("deserialize Content::Text");
        match deserialized {
            Content::Text { text } => assert_eq!(text, "Hello, world!"),
            _ => panic!("expected Content::Text"),
        }
    }

    #[test]
    fn test_content_image_serialization_and_deserialization() {
        let content = Content::Image {
            image_url: ImageUrl {
                url: "https://example.com/image.png".to_string(),
                detail: Some("high".to_string()),
            },
        };

        let json = serde_json::to_value(&content).expect("serialize Content::Image");
        assert_eq!(json["type"], "image_url");
        assert_eq!(json["image_url"]["url"], "https://example.com/image.png");
        assert_eq!(json["image_url"]["detail"], "high");

        let deserialized: Content =
            serde_json::from_value(json).expect("deserialize Content::Image");
        match deserialized {
            Content::Image { image_url } => {
                assert_eq!(image_url.url, "https://example.com/image.png");
                assert_eq!(image_url.detail.as_deref(), Some("high"));
            }
            _ => panic!("expected Content::Image"),
        }
    }

    #[test]
    fn test_content_type_string_round_trip() {
        let content_type = ContentType::String("plain text".to_string());

        let json = serde_json::to_string(&content_type).expect("serialize ContentType::String");
        assert_eq!(json, "\"plain text\"");

        let deserialized: ContentType =
            serde_json::from_str(&json).expect("deserialize ContentType::String");
        match deserialized {
            ContentType::String(s) => assert_eq!(s, "plain text"),
            _ => panic!("expected ContentType::String"),
        }
    }

    #[test]
    fn test_content_type_list_round_trip() {
        let content_type = ContentType::List(vec![
            Content::Text {
                text: "Describe this".to_string(),
            },
            Content::Image {
                image_url: ImageUrl {
                    url: "https://example.com/pic.jpg".to_string(),
                    detail: None,
                },
            },
        ]);

        let json = serde_json::to_string(&content_type).expect("serialize ContentType::List");
        let deserialized: ContentType =
            serde_json::from_str(&json).expect("deserialize ContentType::List");

        match deserialized {
            ContentType::List(items) => {
                assert_eq!(items.len(), 2);
                match &items[0] {
                    Content::Text { text } => assert_eq!(text, "Describe this"),
                    _ => panic!("expected Content::Text at index 0"),
                }
                match &items[1] {
                    Content::Image { image_url } => {
                        assert_eq!(image_url.url, "https://example.com/pic.jpg");
                        assert!(image_url.detail.is_none());
                    }
                    _ => panic!("expected Content::Image at index 1"),
                }
            }
            _ => panic!("expected ContentType::List"),
        }
    }

    #[test]
    fn test_input_json_round_trip_with_message() {
        let input = Input {
            model: "gpt-4o".to_string(),
            user: Some("user-123".to_string()),
            messages: vec![Message {
                role: "user".to_string(),
                content: ContentType::String("Hi there".to_string()),
                name: Some("alice".to_string()),
            }],
            temperature: Some(0.7),
            top_p: Some(0.9),
            presence_penalty: Some(0.0),
            frequency_penalty: Some(0.0),
            stream: Some(false),
        };

        let json = serde_json::to_string(&input).expect("serialize Input");
        let deserialized: Input = serde_json::from_str(&json).expect("deserialize Input");

        assert_eq!(deserialized.model, "gpt-4o");
        assert_eq!(deserialized.user.as_deref(), Some("user-123"));
        assert_eq!(deserialized.temperature, Some(0.7));
        assert_eq!(deserialized.top_p, Some(0.9));
        assert_eq!(deserialized.presence_penalty, Some(0.0));
        assert_eq!(deserialized.frequency_penalty, Some(0.0));
        assert_eq!(deserialized.stream, Some(false));
        assert_eq!(deserialized.messages.len(), 1);
        assert_eq!(deserialized.messages[0].role, "user");
        assert_eq!(deserialized.messages[0].name.as_deref(), Some("alice"));
        match &deserialized.messages[0].content {
            ContentType::String(s) => assert_eq!(s, "Hi there"),
            _ => panic!("expected ContentType::String"),
        }
    }

    #[test]
    fn test_output_default() {
        let output = Output::default();

        assert_eq!(output.object, "chat.completion");
        assert!(output.id.is_empty());
        assert!(output.model.is_empty());
        assert!(output.choices.is_empty());
        assert!(output.usage.is_empty());
        assert!(output.created > 0);
    }

    #[test]
    fn test_health_status_json_round_trip() {
        let status = HealthStatus {
            status: "ok".to_string(),
            service: "rust-agent-team".to_string(),
        };

        let json = serde_json::to_string(&status).expect("serialize HealthStatus");
        let deserialized: HealthStatus =
            serde_json::from_str(&json).expect("deserialize HealthStatus");
        assert_eq!(deserialized, status);
    }

    #[test]
    fn test_message_serialization_with_name_none_and_some() {
        let msg_without_name = Message {
            role: "user".to_string(),
            content: ContentType::String("hello".to_string()),
            name: None,
        };
        let json_none =
            serde_json::to_value(&msg_without_name).expect("serialize Message with name: None");
        assert_eq!(json_none["role"], "user");
        assert_eq!(json_none["content"], "hello");
        assert!(json_none["name"].is_null());

        let msg_with_name = Message {
            role: "assistant".to_string(),
            content: ContentType::String("hi".to_string()),
            name: Some("helper".to_string()),
        };
        let json_some =
            serde_json::to_value(&msg_with_name).expect("serialize Message with name: Some");
        assert_eq!(json_some["role"], "assistant");
        assert_eq!(json_some["content"], "hi");
        assert_eq!(json_some["name"], "helper");
    }

    #[test]
    fn test_model_information_deserialization() {
        let json = serde_json::json!({
            "id": "openai/gpt-4o",
            "name": "GPT-4o",
            "description": "Multimodal flagship model",
            "pricing": {
                "prompt": "0.000005",
                "completion": "0.000015"
            },
            "context_length": 128000,
            "architecture": {
                "modality": "text+image->text"
            },
            "top_provider": {
                "max_completion_tokens": 16384
            },
            "per_request_limits": null
        });

        let model_info: ModelInformation =
            serde_json::from_value(json).expect("deserialize ModelInformation");
        assert_eq!(model_info.id, "openai/gpt-4o");
        assert_eq!(model_info.name, "GPT-4o");
        assert_eq!(model_info.description, "Multimodal flagship model");
        assert_eq!(
            model_info.pricing.get("prompt"),
            Some(&Value::String("0.000005".to_string()))
        );
        assert_eq!(model_info.context_length, 128000);
        assert_eq!(
            model_info.architecture.get("modality"),
            Some(&Value::String("text+image->text".to_string()))
        );
        assert_eq!(
            model_info.top_provider.get("max_completion_tokens"),
            Some(&Value::Number(16384.into()))
        );
        assert!(model_info.per_request_limits.is_none());
    }
}
