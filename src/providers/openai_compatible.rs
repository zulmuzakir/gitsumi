use std::future::Future;
use std::pin::Pin;

use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::{
    GenerateRequest, INITIAL_BACKOFF, LineStream, MAX_RETRIES, Provider, ProviderStream,
    StreamChunk, http_client, is_retryable,
};
use crate::error::ProviderError;

/// OpenAI-compatible LLM API provider (`OpenAI`, `OpenRouter`, `Ollama`, `LiteLLM`, etc.).
#[derive(Debug, Clone)]
pub struct OpenAICompatibleProvider {
    client: Client,
    api_key: String,
    api_url: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    temperature: f32,
    stream: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct Message {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: MessageContent,
}

#[derive(Deserialize)]
struct MessageContent {
    content: String,
}

#[derive(Deserialize)]
struct StreamResponse {
    choices: Vec<StreamChoice>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: Delta,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Delta {
    content: Option<String>,
}

impl OpenAICompatibleProvider {
    /// Creates a new provider instance.
    #[must_use]
    pub fn new(api_key: &str, api_url: &str) -> Self {
        Self {
            client: http_client(),
            api_key: api_key.to_string(),
            api_url: api_url.trim_end_matches('/').to_string(),
        }
    }

    fn build_chat_request(request: &GenerateRequest, stream: bool) -> ChatRequest {
        ChatRequest {
            model: request.model.clone(),
            messages: vec![
                Message {
                    role: "system".to_string(),
                    content: request.system_prompt.clone(),
                },
                Message {
                    role: "user".to_string(),
                    content: request.user_prompt.clone(),
                },
            ],
            max_tokens: Some(request.max_tokens),
            temperature: request.temperature,
            stream,
        }
    }

    async fn send_request(
        &self,
        chat_request: &ChatRequest,
    ) -> Result<reqwest::Response, ProviderError> {
        let url = format!("{}/chat/completions", self.api_url);

        let mut backoff = INITIAL_BACKOFF;
        let mut attempts = 0;
        let response = loop {
            attempts += 1;
            let resp = self
                .client
                .post(&url)
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Content-Type", "application/json")
                .header("X-Title", "Gitsumi")
                .json(chat_request)
                .send()
                .await
                .map_err(|e| ProviderError::RequestFailed(e.to_string()))?;

            let status = resp.status();
            if !is_retryable(status) || attempts >= MAX_RETRIES {
                break resp;
            }
            tokio::time::sleep(backoff).await;
            backoff *= 2;
        };

        let status = response.status();
        if status.as_u16() == 429 {
            return Err(ProviderError::RateLimited);
        }
        if status.as_u16() == 404 {
            return Err(ProviderError::ModelNotFound(chat_request.model.clone()));
        }
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(ProviderError::RequestFailed(format!(
                "HTTP {status}: {body}"
            )));
        }

        Ok(response)
    }
}

/// Parses a single SSE line from an OpenAI-compatible streaming response
/// into zero or more [`StreamChunk`]s.
fn parse_openai_line(line: &str) -> Vec<Result<StreamChunk, ProviderError>> {
    let line = line.trim();
    if !line.starts_with("data: ") {
        return Vec::new();
    }

    let data = &line[6..];
    if data == "[DONE]" {
        return vec![Ok(StreamChunk {
            content: String::new(),
            done: true,
        })];
    }

    match serde_json::from_str::<StreamResponse>(data) {
        Ok(stream_response) => stream_response
            .choices
            .first()
            .and_then(|choice| {
                let content = choice.delta.content.clone().unwrap_or_default();
                let done = choice.finish_reason.as_deref() == Some("stop");
                if !content.is_empty() || done {
                    Some(vec![Ok(StreamChunk { content, done })])
                } else {
                    None
                }
            })
            .unwrap_or_default(),
        Err(e) => vec![Err(ProviderError::StreamingError(e.to_string()))],
    }
}

impl Provider for OpenAICompatibleProvider {
    fn generate(
        &self,
        request: &GenerateRequest,
    ) -> Pin<Box<dyn Future<Output = Result<String, ProviderError>> + Send>> {
        let chat_request = Self::build_chat_request(request, false);
        let this = self.clone();
        Box::pin(async move {
            let response = this.send_request(&chat_request).await?;

            let chat_response: ChatResponse = response
                .json()
                .await
                .map_err(|e| ProviderError::RequestFailed(e.to_string()))?;

            chat_response
                .choices
                .first()
                .map(|c| c.message.content.clone())
                .ok_or_else(|| {
                    ProviderError::RequestFailed("No response from provider".to_string())
                })
        })
    }

    fn generate_stream(
        &self,
        request: &GenerateRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ProviderStream, ProviderError>> + Send>> {
        let chat_request = Self::build_chat_request(request, true);
        let this = self.clone();
        Box::pin(async move {
            let response = this.send_request(&chat_request).await?;

            let lines = LineStream::from_response(response);
            let flattened: ProviderStream =
                Box::pin(lines.flat_map(move |line_result| match line_result {
                    Ok(line) => futures::stream::iter(parse_openai_line(&line)),
                    Err(e) => futures::stream::iter(vec![Err(e)]),
                }));

            Ok(flattened)
        })
    }

    fn name(&self) -> &'static str {
        "openai-compatible"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_openai_line_should_extract_delta_content() {
        let line = "data: {\"choices\":[{\"delta\":{\"content\":\"hello\"}}]}";
        let chunks = parse_openai_line(line);
        assert_eq!(chunks.len(), 1);
        let chunk = chunks[0].as_ref().expect("should be ok");
        assert_eq!(chunk.content, "hello");
        assert!(!chunk.done);
    }

    #[test]
    fn parse_openai_line_should_signal_done_on_stop() {
        let line = "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}";
        let chunks = parse_openai_line(line);
        assert_eq!(chunks.len(), 1);
        let chunk = chunks[0].as_ref().expect("should be ok");
        assert!(chunk.done);
    }

    #[test]
    fn parse_openai_line_should_signal_done_on_done_token() {
        let chunks = parse_openai_line("data: [DONE]");
        assert_eq!(chunks.len(), 1);
        let chunk = chunks[0].as_ref().expect("should be ok");
        assert!(chunk.done);
    }

    #[test]
    fn parse_openai_line_should_skip_non_data_lines() {
        assert!(parse_openai_line(": keepalive").is_empty());
        assert!(parse_openai_line("").is_empty());
    }
}
