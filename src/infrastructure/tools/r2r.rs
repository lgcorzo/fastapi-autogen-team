use rig::completion::ToolDefinition;
use rig::tool::Tool;
use serde::Deserialize;
use serde_json::json;
use std::env;
use thiserror::Error;

#[derive(Deserialize)]
pub struct R2RArgs {
    pub query: String,
}

#[derive(Debug, Error)]
pub enum R2RError {
    #[error("Environment variable missing: {0}")]
    EnvVarMissing(#[from] env::VarError),
    #[error("Request error: {0}")]
    RequestError(#[from] reqwest::Error),
    #[error("Other error: {0}")]
    Other(String),
}

pub struct R2RTool;

impl Tool for R2RTool {
    const NAME: &'static str = "r2r_search";
    type Error = R2RError;
    type Args = R2RArgs;
    type Output = String;

    async fn definition(&self, _prompt: String) -> ToolDefinition {
        ToolDefinition {
            name: "r2r_search".to_string(),
            description: "Search for general information and documents in the R2R (RAG) system."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search query."
                    }
                },
                "required": ["query"]
            }),
        }
    }

    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        let r2r_url = env::var("R2R_URL").unwrap_or_else(|_| "http://r2r:7272".to_string());
        get_r2r_results(&r2r_url, &args.query)
            .await
            .map_err(|e| R2RError::Other(e.to_string()))
    }
}

pub fn build_r2r_login_url(base_url: &str) -> String {
    format!("{}/v3/users/login", base_url.trim_end_matches('/'))
}

pub fn dedupe_and_cap_chunks(
    chunks: &[serde_json::Value],
    max_chunks: usize,
    max_chars: usize,
) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut combined = String::new();
    let mut kept = 0usize;

    for chunk in chunks {
        if kept >= max_chunks {
            break;
        }
        let Some(text) = chunk["text"].as_str() else {
            continue;
        };
        let normalized: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if normalized.is_empty() {
            continue;
        }
        // Deduplicate identical or near-identical repeated documents by content prefix.
        let fingerprint: String = normalized.chars().take(160).collect();
        if !seen.insert(fingerprint) {
            continue;
        }
        let sep = if combined.is_empty() {
            ""
        } else {
            "\n\n---\n\n"
        };
        let remaining = max_chars.saturating_sub(combined.chars().count() + sep.len());
        if remaining == 0 {
            break;
        }
        combined.push_str(sep);
        let snippet: String = text.chars().take(remaining).collect();
        combined.push_str(&snippet);
        kept += 1;
    }

    combined
}

pub async fn get_r2r_results(url: &str, query: &str) -> anyhow::Result<String> {
    let user = env::var("R2R_USER")?;
    let pwd = env::var("R2R_PWD")?;

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    // 1. Login to get token
    let login_url = build_r2r_login_url(url);
    let login_res = client
        .post(&login_url)
        .form(&[("username", &user), ("password", &pwd)])
        .send()
        .await?;

    let login_status = login_res.status();
    let login_body = login_res.text().await?;

    if !login_status.is_success() {
        anyhow::bail!(
            "R2R login failed with status {}. Body: {}",
            login_status,
            login_body
        );
    }

    let login_data: serde_json::Value = serde_json::from_str(&login_body).map_err(|e| {
        anyhow::anyhow!(
            "Failed to decode R2R login response: {}. Body: {}",
            e,
            login_body
        )
    })?;

    let token = login_data["results"]["access_token"]
        .as_str()
        .or_else(|| login_data["results"]["access_token"]["token"].as_str())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Failed to retrieve access token from R2R. Response was: {}",
                login_data
            )
        })?;

    // 2. Execute search query
    let search_url = format!("{}/v3/retrieval/search", url.trim_end_matches('/'));
    let search_res = client
        .post(&search_url)
        .bearer_auth(token)
        .json(&json!({
            "query": query,
            "stream": false,
            "search_settings": {
                "use_vector_search": true,
                "graph_settings": {
                    "enabled": false
                },
                "search_filters": {},
                "search_limit": 4
            }
        }))
        .send()
        .await?;

    let status = search_res.status();
    let body_text = search_res.text().await?;

    if !status.is_success() {
        anyhow::bail!(
            "R2R search query failed with status {}. Body: {}",
            status,
            body_text
        );
    }

    let search_data: serde_json::Value = serde_json::from_str(&body_text).map_err(|e| {
        anyhow::anyhow!(
            "Failed to decode R2R search response: {}. Body: {}",
            e,
            body_text
        )
    })?;

    // 3. Process, deduplicate, and cap search results for low-latency synthesis
    let mut combined_results = search_data["results"]["chunk_search_results"]
        .as_array()
        .map(|chunks| dedupe_and_cap_chunks(chunks, 3, 3500))
        .unwrap_or_default();

    if combined_results.is_empty() {
        combined_results = "No internal r2r result found".to_string();
    }

    Ok(combined_results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_r2r_login_url_plain() {
        assert_eq!(
            build_r2r_login_url("http://r2r:7272"),
            "http://r2r:7272/v3/users/login"
        );
    }

    #[test]
    fn test_build_r2r_login_url_single_trailing_slash() {
        assert_eq!(
            build_r2r_login_url("http://r2r:7272/"),
            "http://r2r:7272/v3/users/login"
        );
    }

    #[test]
    fn test_build_r2r_login_url_multiple_trailing_slashes() {
        assert_eq!(
            build_r2r_login_url("http://r2r:7272///"),
            "http://r2r:7272/v3/users/login"
        );
    }

    #[test]
    fn test_r2r_args_deserialization() {
        let json_str = r#"{"query": "rust async"}"#;
        let args: R2RArgs = serde_json::from_str(json_str).expect("Failed to deserialize R2RArgs");
        assert_eq!(args.query, "rust async");
    }

    #[test]
    fn test_r2r_args_deserialization_missing_field() {
        let json_str = r#"{}"#;
        let res: Result<R2RArgs, _> = serde_json::from_str(json_str);
        assert!(res.is_err());
    }

    #[test]
    fn test_r2r_tool_name_constant() {
        assert_eq!(R2RTool::NAME, "r2r_search");
    }

    #[test]
    fn test_r2r_error_display_formatting() {
        let env_err = R2RError::EnvVarMissing(env::VarError::NotPresent);
        assert_eq!(
            env_err.to_string(),
            "Environment variable missing: environment variable not found"
        );

        let other_err = R2RError::Other("custom failure".to_string());
        assert_eq!(other_err.to_string(), "Other error: custom failure");
    }

    #[test]
    fn test_dedupe_and_cap_chunks_removes_duplicates_and_caps() {
        let chunks = vec![
            json!({"text": "Alpha   doc body"}),
            json!({"text": "Alpha doc body"}),
            json!({"text": "Beta doc body with extra details"}),
        ];
        let out = dedupe_and_cap_chunks(&chunks, 3, 3500);
        assert_eq!(out.matches("Alpha").count(), 1);
        assert!(out.contains("Beta doc body"));

        let capped = dedupe_and_cap_chunks(&chunks, 3, 12);
        assert!(capped.chars().count() <= 12);
        assert_eq!(dedupe_and_cap_chunks(&[], 3, 3500), "");
    }
}
