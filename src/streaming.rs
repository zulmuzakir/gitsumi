use std::pin::Pin;

use colored::Colorize;
use futures::Stream;
use futures::StreamExt;

use crate::error::ProviderError;
use crate::providers::StreamChunk;

pub async fn display_stream(
    stream: Pin<Box<dyn Stream<Item = Result<StreamChunk, ProviderError>> + Send>>,
) -> Result<String, ProviderError> {
    let mut full_response = String::new();
    let mut stream = stream;

    eprint!("{} ", "Brewing commit message...".cyan().bold());

    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result?;

        if chunk.done {
            eprintln!();
            break;
        }

        eprint!("{}", chunk.content.dimmed());
        full_response.push_str(&chunk.content);
    }

    Ok(full_response)
}

pub fn print_commit_message(message: &str) {
    let width = 50;
    let border = "─".repeat(width);

    eprintln!();
    eprintln!("┌{border}┐");

    for line in message.lines() {
        let padded = format!(" {:<width$} ", line, width = width - 2);
        eprintln!("│{padded}│");
    }

    eprintln!("└{border}┘");
    eprintln!();
}
