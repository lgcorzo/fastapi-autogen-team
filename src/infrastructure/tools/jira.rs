use rig::completion::ToolDefinition;
use rig::tool::Tool;
use serde::Deserialize;
use serde_json::json;
use std::env;
use thiserror::Error;

#[derive(Deserialize)]
pub struct JiraArgs {
    pub query: String,
}

#[derive(Debug, Error)]
pub enum JiraError {
    #[error("Environment variable missing: {0}")]
    EnvVarMissing(#[from] env::VarError),
    #[error("Request error: {0}")]
    RequestError(#[from] reqwest::Error),
    #[error("Other error: {0}")]
    Other(String),
}

pub struct JiraTool;

impl Tool for JiraTool {
    const NAME: &'static str = "jira_search";
    type Error = JiraError;
    type Args = JiraArgs;
    type Output = String;

    async fn definition(&self, _prompt: String) -> ToolDefinition {
        ToolDefinition {
            name: "jira_search".to_string(),
            description: "Search for tasks and issues in Jira.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search query (JQL compatible keywords)."
                    }
                },
                "required": ["query"]
            }),
        }
    }

    async fn call(&self, args: Self::Args) -> Result<Self::Output, Self::Error> {
        let jira_url = env::var("JIRA_INSTANCE_URL").map_err(JiraError::EnvVarMissing)?;
        get_jira_results(&jira_url, &args.query)
            .await
            .map_err(|e| JiraError::Other(e.to_string()))
    }
}

pub async fn get_jira_results(url: &str, query: &str) -> anyhow::Result<String> {
    let user = env::var("JIRA_USERNAME")?;
    let token = env::var("JIRA_API_TOKEN")?;

    let client = reqwest::Client::new();

    // JQL query
    let sanitized_query = query.replace('\\', "\\\\").replace('"', "\\\"");
    let trimmed_query = sanitized_query.trim();

    let trimmed_lower = trimmed_query.to_lowercase();
    let jql = if trimmed_lower.starts_with("key")
        && (trimmed_lower.contains('=') || trimmed_lower.contains('~'))
    {
        trimmed_query.to_string()
    } else {
        // Extract any words that look like a Jira issue key (e.g., GITOPS-24, DA-14)
        let issue_keys: Vec<&str> = trimmed_query
            .split(|c: char| !c.is_alphanumeric() && c != '-')
            .filter(|word| {
                let parts: Vec<&str> = word.split('-').collect();
                parts.len() == 2
                    && !parts[0].is_empty()
                    && parts[0].chars().all(|c| c.is_alphabetic())
                    && !parts[1].is_empty()
                    && parts[1].chars().all(|c| c.is_numeric())
            })
            .collect();

        if !issue_keys.is_empty() {
            let key_conditions: Vec<String> = issue_keys
                .iter()
                .map(|k| format!("key = \"{}\"", k))
                .collect();
            format!(
                "{} OR summary ~ \"{}\" OR description ~ \"{}\"",
                key_conditions.join(" OR "),
                sanitized_query,
                sanitized_query
            )
        } else {
            format!(
                "summary ~ \"{}\" OR description ~ \"{}\"",
                sanitized_query, sanitized_query
            )
        }
    };

    let search_url = format!("{}/rest/api/3/search/jql", url.trim_end_matches('/'));
    let res = client
        .get(&search_url)
        .basic_auth(&user, Some(&token))
        .query(&[("jql", jql.as_str()), ("fields", "summary,key")])
        .send()
        .await?;

    let data: serde_json::Value = res.json().await?;
    let issues = data["issues"].as_array();

    match issues {
        Some(list) if !list.is_empty() => {
            let res_list: Vec<String> = list
                .iter()
                .map(|issue| {
                    let key = issue["key"].as_str().unwrap_or("UNKNOWN");
                    let summary = issue["fields"]["summary"].as_str().unwrap_or("No summary");
                    format!("[{}] {}", key, summary)
                })
                .collect();
            Ok(res_list.join("\n"))
        }
        _ => Ok("No se encontraron resultados en Jira.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jira_args_deserialization() {
        let json_str = r#"{"query": "GITOPS-24"}"#;
        let args: JiraArgs = serde_json::from_str(json_str).expect("should deserialize JiraArgs");
        assert_eq!(args.query, "GITOPS-24");
    }

    #[test]
    fn jira_tool_name_constant() {
        assert_eq!(JiraTool::NAME, "jira_search");
    }

    #[test]
    fn jira_error_display_formatting() {
        let env_err = JiraError::EnvVarMissing(env::VarError::NotPresent);
        assert!(env_err
            .to_string()
            .contains("Environment variable missing:"));

        let other_err = JiraError::Other("connection timeout".to_string());
        assert_eq!(other_err.to_string(), "Other error: connection timeout");
    }

    #[test]
    fn jira_error_other_display_includes_exact_message() {
        let _ci_remediation_probe: u32 = "deliberate_e0308";
        let msg = "unexpected 502 bad gateway from Jira";
        let err = JiraError::Other(msg.to_string());
        let displayed = format!("{err}");
        assert!(displayed.contains(msg));
        assert_eq!(displayed, format!("Other error: {msg}"));
    }
}
