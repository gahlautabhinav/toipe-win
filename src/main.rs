use anyhow::Result;
use clap::StructOpt;

use toipe::config::ToipeConfig;
use toipe::Toipe;

fn main() -> Result<()> {
    let config = ToipeConfig::parse();
    let mut toipe = Toipe::new(config)?;

    while let Ok((true, _)) = toipe.test() {
        toipe.restart()?;
    }
    Ok(())
}
