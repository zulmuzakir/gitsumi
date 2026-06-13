/// Anthropic provider implementation.
pub mod anthropic;
/// OpenAI-compatible provider implementation.
pub mod openai_compatible;

use std::future::Future;
use std::pin::Pin;

use futures::Stream;

use crate::config::ProviderType;
use crate::error::ProviderError;

/// Parameters for an LLM generation request.
pub struct GenerateRequest {
    /// System-level instructions for the model.
    pub system_prompt: String,
    /// User-facing prompt content.
    pub user_prompt: String,
    /// Model identifier to use.
    pub model: String,
    /// Maximum tokens to generate.
    pub max_tokens: u32,
    /// Sampling temperature (0.0–2.0).
    pub temperature: f32,
}

/// A single chunk from a streaming LLM response.
pub struct StreamChunk {
    /// Text content of this chunk.
    pub content: String,
    /// Whether this is the final chunk.
    pub done: bool,
}

/// Pinned, boxed stream of [`StreamChunk`] results from a provider.
pub type ProviderStream = Pin<Box<dyn Stream<Item = Result<StreamChunk, ProviderError>> + Send>>;

/// Trait for LLM providers that can generate text or stream responses.
pub trait Provider {
    /// Generates a complete response for the given request.
    fn generate(
        &self,
        request: &GenerateRequest,
    ) -> Pin<Box<dyn Future<Output = Result<String, ProviderError>> + Send>>;
    /// Returns a streaming response for the given request.
    fn generate_stream(
        &self,
        request: &GenerateRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ProviderStream, ProviderError>> + Send>>;
    /// Returns the provider's display name.
    fn name(&self) -> &str;
}

/// Creates a new provider based on the configured provider type.
#[must_use]
pub fn create_provider(
    provider_type: &ProviderType,
    api_key: &str,
    api_url: &str,
) -> Box<dyn Provider> {
    match provider_type {
        ProviderType::OpenAiCompatible => {
            Box::new(openai_compatible::OpenAICompatibleProvider::new(api_key, api_url))
        }
        ProviderType::Anthropic => {
            Box::new(anthropic::AnthropicProvider::new(api_key, api_url))
        }
    }
}
