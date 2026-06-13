use std::future::Future;
use std::pin::Pin;

use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::{GenerateRequest, Provider, ProviderStream, StreamChunk};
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
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .unwrap_or_default();
        Self {
            client,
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

        let response = self
            .client
            .post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(messages_request)
            .send()
            .await
            .map_err(|e| ProviderError::RequestFailed(e.to_string()))?;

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

            let stream = response.bytes_stream().map(|chunk_result| {
                let chunk = match chunk_result {
                    Ok(c) => c,
                    Err(e) => {
                        return vec![Err(ProviderError::StreamingError(e.to_string()))];
                    }
                };
                let text = String::from_utf8_lossy(&chunk);

                let mut chunks: Vec<Result<StreamChunk, ProviderError>> = Vec::new();
                for line in text.lines() {
                    let line = line.trim();
                    if !line.starts_with("event: ") && !line.starts_with("data: ") {
                        continue;
                    }

                    if let Some(data) = line.strip_prefix("data: ") {
                        if data == "\"message_stop\"" || data.is_empty() {
                            continue;
                        }

                        if let Ok(event) = serde_json::from_str::<StreamEvent>(data) {
                            match event.event_type.as_str() {
                                "content_block_delta" => {
                                    if let Some(delta) = event.delta {
                                        let content = delta.text.unwrap_or_default();
                                        if !content.is_empty() {
                                            chunks.push(Ok(StreamChunk {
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
                                        chunks.push(Ok(StreamChunk {
                                            content: String::new(),
                                            done: true,
                                        }));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }

                chunks
            });

            let flattened: ProviderStream = Box::pin(stream.flat_map(futures::stream::iter));

            Ok(flattened)
        })
    }

    fn name(&self) -> &'static str {
        "anthropic"
    }
}
