use std::pin::Pin;

use colored::Colorize;
use futures::Stream;
use futures::StreamExt;
use terminal_size::{terminal_size, Width};

use crate::error::ProviderError;
use crate::providers::StreamChunk;

const MIN_BOX_WIDTH: usize = 40;
const DEFAULT_MAX_WIDTH: usize = 80;
const BOX_PADDING: usize = 6;

pub fn print_banner() {
    eprintln!();
    eprintln!("{}", "  Gitsumi".magenta().bold());
    eprintln!("{}", "  ───────".magenta());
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
    let max_width = terminal_size()
        .map(|(Width(w), _)| w as usize)
        .unwrap_or(DEFAULT_MAX_WIDTH)
        .saturating_sub(BOX_PADDING)
        .max(MIN_BOX_WIDTH);

    let wrapped: Vec<String> = message
        .lines()
        .flat_map(|line| {
            if line.is_empty() {
                vec![String::new()]
            } else {
                textwrap::wrap(line, max_width)
                    .into_iter()
                    .map(|cow| cow.into_owned())
                    .collect()
            }
        })
        .collect();

    let content_width = wrapped
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(MIN_BOX_WIDTH)
        .max(MIN_BOX_WIDTH);

    let border = "─".repeat(content_width + 2);

    eprintln!("  ┌{border}┐");

    for line in &wrapped {
        eprintln!(
            "  │ {:<width$} │",
            line,
            width = content_width
        );
    }

    eprintln!("  └{border}┘");
    eprintln!();
}
