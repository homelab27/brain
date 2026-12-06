use std::fs;
use std::net::SocketAddr;
use std::path::Path;

use anyhow::{Context, Result, bail};
use brain_api::AppState;

pub fn serve(
    db_path: std::path::PathBuf,
    data_dir: &Path,
    default_brain: Option<String>,
    addr: &str,
    token: Option<String>,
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
    runtime.block_on(brain_api::serve(
        AppState {
            db_path,
            default_brain,
            token,
        },
        addr,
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
    fs::write(path, &token)?;
    set_mode(path, 0o600)?;
    Ok(token)
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(mode);
    fs::set_permissions(path, permissions)?;
    Ok(())
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> Result<()> {
    Ok(())
}
