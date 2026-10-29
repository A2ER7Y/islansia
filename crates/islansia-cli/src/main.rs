use clap::{Parser, Subcommand};
use islansia_core::config::IslansiaConfig;
use islansia_core::detection::DetectionReport;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[clap(
    name = "islansia",
    version,
    about = "Commandes de diagnostic non destructives d’Islansia"
)]
struct Cli {
    #[clap(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Détecte la session sans prétendre sonder les protocoles natifs.
    Detect,
    /// Valide et migre en mémoire une configuration, sans l’écrire.
    CheckConfig { path: PathBuf },
    /// Affiche la configuration par défaut sur stdout.
    DefaultConfig,
}

fn run(cli: Cli) -> islansia_core::Result<()> {
    match cli.command {
        Command::Detect => {
            println!(
                "{}",
                serde_json::to_string_pretty(&DetectionReport::detect())?
            );
        }
        Command::CheckConfig { path } => {
            let config = IslansiaConfig::load(&path)?;
            println!(
                "{}",
                serde_json::to_string(&serde_json::json!({
                    "valid": true,
                    "schema_version": config.schema_version
                }))?
            );
        }
        Command::DefaultConfig => {
            println!(
                "{}",
                serde_json::to_string_pretty(&IslansiaConfig::default())?
            );
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run(Cli::parse()) {
        eprintln!("islansia: {error}");
        std::process::exit(2);
    }
}
