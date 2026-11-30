use anyhow::Result;
use behavioral_re::{Cli, RunRequest, run};
use clap::Parser;

fn main() -> Result<()> {
    let cli = Cli::parse();
    run(RunRequest::from(cli))?;
    Ok(())
}
