use std::future::Future;
use std::pin::Pin;

use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::{GenerateRequest, Provider, ProviderStream, StreamChunk};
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

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .header("X-Title", "Gitsumi")
            .json(chat_request)
            .send()
            .await
            .map_err(|e| ProviderError::RequestFailed(e.to_string()))?;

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
                    if !line.starts_with("data: ") {
                        continue;
                    }

                    let data = &line[6..];
                    if data == "[DONE]" {
                        chunks.push(Ok(StreamChunk {
                            content: String::new(),
                            done: true,
                        }));
                        continue;
                    }

                    match serde_json::from_str::<StreamResponse>(data) {
                        Ok(stream_response) => {
                            if let Some(choice) = stream_response.choices.first() {
                                let content = choice.delta.content.clone().unwrap_or_default();
                                let done = choice.finish_reason.as_deref() == Some("stop");

                                if !content.is_empty() || done {
                                    chunks.push(Ok(StreamChunk { content, done }));
                                }
                            }
                        }
                        Err(e) => {
                            chunks.push(Err(ProviderError::StreamingError(e.to_string())));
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
        "openai-compatible"
    }
}
