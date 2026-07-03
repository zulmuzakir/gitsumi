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

/// Anthropic Messages API provider.
#[derive(Debug, Clone)]
pub struct AnthropicProvider {
    client: Client,
    api_key: String,
    api_url: String,
}

#[derive(Serialize)]
struct MessagesRequest {
    model: String,
    system: String,
    messages: Vec<Message>,
    max_tokens: u32,
    temperature: f32,
    stream: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct Message {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct MessagesResponse {
    content: Vec<ContentBlock>,
}

#[derive(Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    block_type: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct StreamEvent {
    #[serde(rename = "type")]
    event_type: String,
    delta: Option<DeltaContent>,
}

#[derive(Deserialize)]
struct DeltaContent {
    text: Option<String>,
    stop_reason: Option<String>,
}

impl AnthropicProvider {
    /// Creates a new provider instance.
    #[must_use]
    pub fn new(api_key: &str, api_url: &str) -> Self {
        Self {
            client: http_client(),
            api_key: api_key.to_string(),
            api_url: api_url.trim_end_matches('/').to_string(),
        }
    }

    fn build_messages_request(request: &GenerateRequest, stream: bool) -> MessagesRequest {
        MessagesRequest {
            model: request.model.clone(),
            system: request.system_prompt.clone(),
            messages: vec![Message {
                role: "user".to_string(),
                content: request.user_prompt.clone(),
            }],
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            stream,
        }
    }

    async fn send_request(
        &self,
        messages_request: &MessagesRequest,
    ) -> Result<reqwest::Response, ProviderError> {
        let url = format!("{}/v1/messages", self.api_url);

        let mut backoff = INITIAL_BACKOFF;
        let mut attempts = 0;
        let response = loop {
            attempts += 1;
            let resp = self
                .client
                .post(&url)
                .header("x-api-key", &self.api_key)
                .header("anthropic-version", "2023-06-01")
                .header("Content-Type", "application/json")
                .json(messages_request)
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
            return Err(ProviderError::ModelNotFound(messages_request.model.clone()));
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

impl Provider for AnthropicProvider {
    fn generate(
        &self,
        request: &GenerateRequest,
    ) -> Pin<Box<dyn Future<Output = Result<String, ProviderError>> + Send>> {
        let messages_request = Self::build_messages_request(request, false);
        let this = self.clone();
        Box::pin(async move {
            let response = this.send_request(&messages_request).await?;

            let messages_response: MessagesResponse = response
                .json()
                .await
                .map_err(|e| ProviderError::RequestFailed(e.to_string()))?;

            messages_response
                .content
                .into_iter()
                .find(|block| block.block_type == "text")
                .and_then(|block| block.text)
                .ok_or_else(|| {
                    ProviderError::RequestFailed("No response from provider".to_string())
                })
        })
    }

    fn generate_stream(
        &self,
        request: &GenerateRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ProviderStream, ProviderError>> + Send>> {
        let messages_request = Self::build_messages_request(request, true);
        let this = self.clone();
        Box::pin(async move {
            let response = this.send_request(&messages_request).await?;

            let lines = LineStream::from_response(response);
            let flattened: ProviderStream =
                Box::pin(lines.flat_map(move |line_result| match line_result {
                    Ok(line) => futures::stream::iter(parse_anthropic_line(&line)),
                    Err(e) => futures::stream::iter(vec![Err(e)]),
                }));

            Ok(flattened)
        })
    }

    fn name(&self) -> &'static str {
        "anthropic"
    }
}

/// Parses a single SSE line from an Anthropic streaming response into zero or
/// more [`StreamChunk`]s.
fn parse_anthropic_line(line: &str) -> Vec<Result<StreamChunk, ProviderError>> {
    let line = line.trim();
    let Some(data) = line.strip_prefix("data: ") else {
        return Vec::new();
    };

    if data == "\"message_stop\"" || data.is_empty() {
        return Vec::new();
    }

    let Ok(event) = serde_json::from_str::<StreamEvent>(data) else {
        return Vec::new();
    };

    let mut out: Vec<Result<StreamChunk, ProviderError>> = Vec::new();
    match event.event_type.as_str() {
        "content_block_delta" => {
            if let Some(delta) = event.delta {
                let content = delta.text.unwrap_or_default();
                if !content.is_empty() {
                    out.push(Ok(StreamChunk {
                        content,
                        done: false,
                    }));
                }
            }
        }
        "message_delta" => {
            if let Some(delta) = event.delta
                && delta.stop_reason.as_deref() == Some("end_turn")
            {
                out.push(Ok(StreamChunk {
                    content: String::new(),
                    done: true,
                }));
            }
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_anthropic_line_should_extract_text_delta() {
        let line = "data: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"hello\"}}";
        let chunks = parse_anthropic_line(line);
        assert_eq!(chunks.len(), 1);
        let chunk = chunks[0].as_ref().expect("should be ok");
        assert_eq!(chunk.content, "hello");
        assert!(!chunk.done);
    }

    #[test]
    fn parse_anthropic_line_should_signal_done_on_end_turn() {
        let line = "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}";
        let chunks = parse_anthropic_line(line);
        assert_eq!(chunks.len(), 1);
        let chunk = chunks[0].as_ref().expect("should be ok");
        assert!(chunk.done);
    }

    #[test]
    fn parse_anthropic_line_should_skip_event_lines_and_message_stop() {
        assert!(parse_anthropic_line("event: content_block_delta").is_empty());
        assert!(parse_anthropic_line("data: \"message_stop\"").is_empty());
        assert!(parse_anthropic_line("").is_empty());
    }
}
