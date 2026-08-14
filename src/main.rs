use anyhow::Result;
use clap::StructOpt;

use toipe::config::ToipeConfig;
use toipe::Toipe;

fn main() -> Result<()> {
    let config = ToipeConfig::parse();
    let mut toipe = Toipe::new(config)?;

    loop {
        if let Ok((true, _)) = toipe.test() {
            toipe.restart()?;
        } else {
            break;
        }
    }
    Ok(())
}
