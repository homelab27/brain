use std::path::Path;

use anyhow::{Result, bail};
use brain_storage::Storage;
use clap::Subcommand;
use serde_json::json;

use super::backup;

#[derive(Subcommand)]
pub enum MigrateCommand {
    /// Muestra la versión aplicada y las migraciones pendientes
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Revierte migraciones hasta la versión indicada
    Down {
        #[arg(long)]
        to: u32,
        #[arg(long)]
        yes: bool,
    },
}

pub fn run_migrate(
    storage: &Storage,
    backups_dir: &Path,
    retention_days: u32,
    command: MigrateCommand,
) -> Result<()> {
    match command {
        MigrateCommand::Status { json } => {
            let (current, applied, pending) = storage.migration_status()?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "current": current,
                        "applied": applied,
                        "pending": pending,
                    }))?
                );
            } else {
                println!("Versión actual: v{current}");
                println!(
                    "Aplicadas: {}",
                    applied
                        .iter()
                        .map(|version| format!("v{version}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                println!(
                    "Pendientes: {}",
                    if pending.is_empty() {
                        "ninguna".to_string()
                    } else {
                        pending
                            .iter()
                            .map(|version| format!("v{version}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                );
            }
            Ok(())
        }
        MigrateCommand::Down { to, yes } => {
            if !yes {
                bail!("confirmación requerida: repite con --yes para revertir hasta v{to}");
            }
            let backup_path = backup(storage, backups_dir, None, retention_days)?;
            let reverted = storage.rollback_to(to)?;
            if reverted.is_empty() {
                println!("No había migraciones que revertir.");
            } else {
                println!(
                    "Revertidas: {} · copia previa verificada: {}",
                    reverted
                        .iter()
                        .map(|version| format!("v{version}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                    backup_path.display()
                );
            }
            println!(
                "Aviso: al abrir Brain de nuevo se reaplicarán las migraciones hacia delante."
            );
            Ok(())
        }
    }
}
