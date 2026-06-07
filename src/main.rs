mod cli;
mod commit;
mod config;
mod error;
mod git;
mod prompt;
mod providers;
mod streaming;

use clap::Parser;

use crate::config::Config;

fn main() -> anyhow::Result<()> {
    let _cli = cli::Cli::parse();
    let _config = Config::load()?;
    Ok(())
}
