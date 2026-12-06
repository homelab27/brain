mod config;

use std::path::PathBuf;

use anyhow::bail;
use brain_core::BrainKind;
use brain_storage::{NewBrain, Storage};
use clap::{Parser, Subcommand};
use config::Config;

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
    /// Crea el almacén, la configuración y los directorios
    Init,
    /// Muestra el estado del almacén
    Status,
    /// Crea un brain
    Create {
        name: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long, default_value = "project")]
        kind: String,
        #[arg(long)]
        slug: Option<String>,
    },
    /// Lista los brains activos
    List {
        /// Incluye archivados
        #[arg(long)]
        all: bool,
        /// Salida JSON
        #[arg(long)]
        json: bool,
    },
    /// Muestra un brain por id o slug
    Show {
        brain: String,
        #[arg(long)]
        json: bool,
    },
    /// Cambia el nombre de un brain (el slug se mantiene)
    Rename { brain: String, name: String },
    /// Archiva un brain sin borrar sus datos
    Archive { brain: String },
    /// Elimina un brain y todos sus datos
    Delete {
        brain: String,
        /// Confirma una operación irreversible
        #[arg(long)]
        yes: bool,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let home = cli.home.unwrap_or_else(default_home);
    let (config, config_path) = Config::load_or_init(&home)?;
    let storage = Storage::open(&config.database_path())?;

    match cli.command {
        Command::Init => {
            println!(
                "Brain inicializado en {} (schema v{})",
                config.data_dir.display(),
                storage.schema_version()?
            );
            println!("Config: {}", config_path.display());
        }
        Command::Status => {
            let (total, active) = storage.brain_counts()?;
            println!("Datos: {}", config.data_dir.display());
            println!("Config: {}", config_path.display());
            println!("DB: {}", config.database_path().display());
            println!("Schema: v{}", storage.schema_version()?);
            println!("Brains: {active} activos / {total} totales");
        }
        Command::Create {
            name,
            description,
            kind,
            slug,
        } => {
            let kind = kind.parse::<BrainKind>().map_err(|e| anyhow::anyhow!(e))?;
            let brain = storage.create_brain(NewBrain {
                name: &name,
                description: description.as_deref().unwrap_or(""),
                kind,
                slug: slug.as_deref(),
            })?;
            println!("Brain creado: {} ({})", brain.slug, brain.id);
        }
        Command::List { all, json } => {
            let brains = storage.list_brains(all)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&brains)?);
            } else if brains.is_empty() {
                println!("No hay brains.");
            } else {
                println!("{:<20} {:<28} {:<16} STATUS", "SLUG", "NAME", "KIND");
                for brain in brains {
                    println!(
                        "{:<20} {:<28} {:<16} {}",
                        brain.slug,
                        brain.name,
                        brain.kind.as_str(),
                        brain.status.as_str()
                    );
                }
            }
        }
        Command::Show { brain, json } => {
            let brain = storage.get_brain(&brain)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&brain)?);
            } else {
                println!("id: {}", brain.id);
                println!("slug: {}", brain.slug);
                println!("name: {}", brain.name);
                println!("description: {}", brain.description);
                println!("kind: {}", brain.kind);
                println!("status: {}", brain.status);
                println!("settings: {}", serde_json::to_string(&brain.settings)?);
                println!("created_at: {}", brain.created_at);
                println!("updated_at: {}", brain.updated_at);
            }
        }
        Command::Rename { brain, name } => {
            let brain = storage.rename_brain(&brain, &name)?;
            println!("Brain renombrado: {} -> {}", brain.slug, brain.name);
        }
        Command::Archive { brain } => {
            let brain = storage.archive_brain(&brain)?;
            println!("Brain archivado: {} ({})", brain.slug, brain.status);
        }
        Command::Delete { brain, yes } => {
            if !yes {
                bail!("confirmación requerida: repite con --yes para eliminar '{brain}'");
            }
            storage.delete_brain(&brain)?;
            println!("Brain eliminado: {brain}");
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
