use std::path::PathBuf;

use brain_storage::Storage;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "brain", version, about = "Brain: conocimiento local-first")]
struct Cli {
    /// Directorio de datos (por defecto ~/.brain)
    #[arg(long, global = true, env = "BRAIN_HOME")]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Crea el almacén y aplica las migraciones
    Init,
    /// Muestra el estado del almacén
    Status,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let home = cli.home.unwrap_or_else(default_home);
    let db = home.join("brain.db");
    match cli.command {
        Command::Init => {
            let storage = Storage::open(&db)?;
            println!(
                "Brain inicializado en {} (schema v{})",
                db.display(),
                storage.schema_version()?
            );
        }
        Command::Status => {
            let storage = Storage::open(&db)?;
            println!(
                "Brain: {}\nSchema: v{}\nBrains: {}",
                db.display(),
                storage.schema_version()?,
                storage.brain_count()?
            );
        }
    }
    Ok(())
}

fn default_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".brain")
}
