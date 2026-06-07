use std::pin::Pin;

use colored::Colorize;
use futures::Stream;
use futures::StreamExt;

use crate::error::ProviderError;
use crate::providers::StreamChunk;

pub fn print_banner() {
    eprintln!();
    eprintln!("{}", "  Commit Brew".magenta().bold());
    eprintln!("{}", "  ───────────".magenta());
    eprintln!();
}

pub async fn display_stream(
    stream: Pin<Box<dyn Stream<Item = Result<StreamChunk, ProviderError>> + Send>>,
) -> Result<String, ProviderError> {
    let mut full_response = String::new();
    let mut stream = stream;

    eprintln!("  {} ", "Brewing your commit...".cyan().bold());
    eprintln!();

    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result?;

        if chunk.done {
            break;
        }

        eprint!("{}", chunk.content);
        full_response.push_str(&chunk.content);
    }

    eprintln!();
    Ok(full_response)
}

pub fn print_commit_message(message: &str) {
    let lines: Vec<&str> = message.lines().collect();
    let max_width = lines.iter().map(|l| l.len()).max().unwrap_or(40).max(40);
    let width = max_width + 2;
    let border = "─".repeat(width);

    eprintln!("  ┌{border}┐");

    for line in &lines {
        eprintln!("  │ {:<width$} │", line, width = width - 1);
    }

    eprintln!("  └{border}┘");
    eprintln!();
}
