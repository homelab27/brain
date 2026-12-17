use std::fs;
use std::net::SocketAddr;
use std::path::Path;

use anyhow::{Context, Result, bail};
use brain_api::AppState;
use brain_storage::AutoRelateOptions;

pub fn serve(
    db_path: std::path::PathBuf,
    data_dir: &Path,
    default_brain: Option<String>,
    addr: &str,
    token: Option<String>,
    auto_relate: Option<AutoRelateOptions>,
) -> Result<()> {
    let addr: SocketAddr = addr
        .parse()
        .with_context(|| format!("dirección inválida: {addr}"))?;
    if !addr.ip().is_loopback() {
        bail!("la API solo puede escuchar en loopback: {addr}");
    }
    let token_path = data_dir.join("api.token");
    let token = match token.or_else(|| std::env::var("BRAIN_API_TOKEN").ok()) {
        Some(token) => token,
        None => load_or_create_token(&token_path)?,
    };
    println!("API en http://{addr} (token en {})", token_path.display());
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(brain_api::serve_with_auto_relate(
        AppState {
            db_path,
            default_brain,
            token,
        },
        addr,
        auto_relate,
    ))?;
    Ok(())
}

fn load_or_create_token(path: &Path) -> Result<String> {
    if let Ok(token) = fs::read_to_string(path) {
        let token = token.trim().to_string();
        if !token.is_empty() {
            return Ok(token);
        }
    }
    let token = format!("{}{}", brain_core::new_id(), brain_core::new_id());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    write_private(path, &token)?;
    Ok(token)
}

#[cfg(unix)]
fn write_private(path: &Path, contents: &str) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(contents.as_bytes())?;
    Ok(())
}

#[cfg(not(unix))]
fn write_private(path: &Path, contents: &str) -> Result<()> {
    fs::write(path, contents)?;
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn token_file_is_private_from_creation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("api.token");

        write_private(&path, "token").unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}
