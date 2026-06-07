mod cli;
mod error;

use clap::Parser;

fn main() -> anyhow::Result<()> {
    let _cli = cli::Cli::parse();
    Ok(())
}
