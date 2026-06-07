mod cli;
mod config;
mod error;

use clap::Parser;

use crate::config::Config;

fn main() -> anyhow::Result<()> {
    let _cli = cli::Cli::parse();
    let _config = Config::load()?;
    Ok(())
}
