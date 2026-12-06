use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};
use brain_storage::Storage;

pub fn backup(
    storage: &Storage,
    backups_dir: &Path,
    out: Option<PathBuf>,
    retention_days: u32,
) -> Result<PathBuf> {
    fs::create_dir_all(backups_dir)?;
    let path = out.unwrap_or_else(|| backups_dir.join(format!("brain-{}.db", now_epoch())));
    storage.backup_to(&path)?;
    prune(backups_dir, retention_days)?;
    println!("Backup verificado: {}", path.display());
    Ok(path)
}

pub fn restore(storage: &mut Storage, backup: &Path, backups_dir: &Path, yes: bool) -> Result<()> {
    if !yes {
        bail!(
            "confirmación requerida: repite con --yes para restaurar {}",
            backup.display()
        );
    }
    brain_storage::verify_integrity(backup)?;
    fs::create_dir_all(backups_dir)?;
    let safety = backups_dir.join(format!("pre-restore-{}.db", now_epoch()));
    storage.backup_to(&safety)?;
    storage.restore_from(backup)?;
    println!(
        "Restaurado {}. Copia previa: {}",
        backup.display(),
        safety.display()
    );
    Ok(())
}

fn prune(directory: &Path, retention_days: u32) -> Result<()> {
    if retention_days == 0 {
        return Ok(());
    }
    let now = now_epoch();
    let max_age = u64::from(retention_days) * 86_400;
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(stamp) = name
            .strip_prefix("brain-")
            .and_then(|name| name.strip_suffix(".db"))
        else {
            continue;
        };
        let Ok(epoch) = stamp.parse::<u64>() else {
            continue;
        };
        if now.saturating_sub(epoch) > max_age {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}
