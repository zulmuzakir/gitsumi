/// Anthropic provider implementation.
pub mod anthropic;
/// OpenAI-compatible provider implementation.
pub mod openai_compatible;

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use futures::{Stream, StreamExt};
use std::collections::VecDeque;

use crate::config::ProviderType;
use crate::error::ProviderError;

/// Per-request HTTP timeout for provider calls.
const HTTP_TIMEOUT: Duration = Duration::from_mins(1);
/// Maximum send attempts (initial + retries) on retryable HTTP errors.
const MAX_RETRIES: u32 = 3;
/// Initial backoff between retries; doubled each attempt.
const INITIAL_BACKOFF: Duration = Duration::from_secs(2);

/// Builds a [`reqwest::Client`] with the standard request timeout.
///
/// Falls back to a default client if the builder fails (it should not with
/// default settings) so construction never panics.
#[must_use]
pub(crate) fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(HTTP_TIMEOUT)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Whether an HTTP status is worth retrying (transient overload).
fn is_retryable(status: reqwest::StatusCode) -> bool {
    status.as_u16() == 429 || status.is_server_error()
}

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

/// A stream that emits complete, newline-terminated lines from a byte-chunk
/// stream.
///
/// `reqwest::Response::bytes_stream` yields chunks at arbitrary byte
/// boundaries — an SSE `data:` line can be split across two chunks. This
/// stream buffers the trailing partial line until the next chunk arrives so
/// callers always see whole lines.
pub(crate) struct LineStream {
    inner: Pin<Box<dyn Stream<Item = Result<Vec<u8>, ProviderError>> + Send>>,
    buf: Vec<u8>,
    pending: VecDeque<String>,
    exhausted: bool,
}

impl LineStream {
    /// Creates a `LineStream` from any byte-chunk stream.
    pub(crate) fn new(
        inner: impl Stream<Item = Result<Vec<u8>, ProviderError>> + Send + 'static,
    ) -> Self {
        Self {
            inner: Box::pin(inner),
            buf: Vec::new(),
            pending: VecDeque::new(),
            exhausted: false,
        }
    }

    /// Creates a `LineStream` from a reqwest response body.
    pub(crate) fn from_response(response: reqwest::Response) -> Self {
        let inner = response.bytes_stream().map(|res| {
            res.map(|b| b.to_vec())
                .map_err(|e| ProviderError::StreamingError(e.to_string()))
        });
        Self::new(inner)
    }
}

impl Stream for LineStream {
    type Item = Result<String, ProviderError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = &mut *self;
        loop {
            if let Some(line) = this.pending.pop_front() {
                return Poll::Ready(Some(Ok(line)));
            }

            if this.exhausted {
                // Flush any trailing bytes that never received a newline.
                if !this.buf.is_empty() {
                    let line = String::from_utf8_lossy(&this.buf).trim().to_string();
                    this.buf.clear();
                    if !line.is_empty() {
                        return Poll::Ready(Some(Ok(line)));
                    }
                }
                return Poll::Ready(None);
            }

            match this.inner.as_mut().poll_next(cx) {
                Poll::Ready(Some(Ok(bytes))) => {
                    this.buf.extend_from_slice(&bytes);
                    while let Some(pos) = this.buf.iter().position(|&b| b == b'\n') {
                        let line_bytes: Vec<u8> = this.buf.drain(..=pos).collect();
                        let line = String::from_utf8_lossy(&line_bytes).trim_end().to_string();
                        this.pending.push_back(line);
                    }
                    // Loop back to emit the freshly buffered lines.
                }
                Poll::Ready(Some(Err(e))) => {
                    this.exhausted = true;
                    return Poll::Ready(Some(Err(e)));
                }
                Poll::Ready(None) => {
                    this.exhausted = true;
                    // Loop back to flush any trailing partial line.
                }
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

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
        ProviderType::OpenAiCompatible => Box::new(
            openai_compatible::OpenAICompatibleProvider::new(api_key, api_url),
        ),
        ProviderType::Anthropic => Box::new(anthropic::AnthropicProvider::new(api_key, api_url)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::stream;

    #[tokio::test]
    async fn line_stream_reassembles_line_split_across_chunks() {
        // Regression: a single `data:` line split across two byte chunks with
        // no newline until the second chunk. The old per-chunk parser dropped
        // the partial line and failed to parse the JSON.
        let chunks: Vec<Result<Vec<u8>, ProviderError>> = vec![
            Ok(b"data: {\"choices\":[{\"delta\":{\"content\":\"hel".to_vec()),
            Ok(b"lo\"}}]}\n\n".to_vec()),
            Ok(b"data: [DONE]\n\n".to_vec()),
        ];
        let mut s = LineStream::new(stream::iter(chunks));
        let mut lines = Vec::new();
        while let Some(line) = s.next().await {
            let line = line.expect("line should decode");
            if !line.is_empty() {
                lines.push(line);
            }
        }
        assert_eq!(
            lines,
            vec![
                "data: {\"choices\":[{\"delta\":{\"content\":\"hello\"}}]}",
                "data: [DONE]",
            ]
        );
    }

    #[tokio::test]
    async fn line_stream_handles_crlf_and_trailing_partial_line() {
        let chunks: Vec<Result<Vec<u8>, ProviderError>> =
            vec![Ok(b"alpha\r\nbeta\r\n".to_vec()), Ok(b"gamma".to_vec())];
        let mut s = LineStream::new(stream::iter(chunks));
        let mut lines = Vec::new();
        while let Some(line) = s.next().await {
            let line = line.expect("line should decode");
            if !line.is_empty() {
                lines.push(line);
            }
        }
        assert_eq!(lines, vec!["alpha", "beta", "gamma"]);
    }
}
