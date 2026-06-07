pub mod openrouter;

use std::pin::Pin;

use futures::Stream;

use crate::error::ProviderError;

pub struct GenerateRequest {
    pub prompt: String,
    pub model: String,
    pub max_tokens: u32,
    pub temperature: f32,
}

pub struct StreamChunk {
    pub content: String,
    pub done: bool,
}

pub trait Provider {
    #[allow(dead_code)]
    fn generate(&self, request: &GenerateRequest) -> impl std::future::Future<Output = Result<String, ProviderError>> + Send;
    fn generate_stream(
        &self,
        request: &GenerateRequest,
    ) -> impl std::future::Future<Output = Result<Pin<Box<dyn Stream<Item = Result<StreamChunk, ProviderError>> + Send>>, ProviderError>> + Send;
    #[allow(dead_code)]
    fn name(&self) -> &str;
}

pub fn create_provider(
    api_key: &str,
    api_url: &str,
) -> openrouter::OpenRouterProvider {
    openrouter::OpenRouterProvider::new(api_key, api_url)
}
