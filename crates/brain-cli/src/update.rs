//! Auto-update del binario `brain` desde las releases de GitHub.

use std::fs;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use sha2::{Digest, Sha256};

/// Exit code de `--check` cuando hay actualización disponible.
pub const EXIT_UPDATE_AVAILABLE: i32 = 10;

/// API/URL base del repositorio de releases; configurable para tests.
const DEFAULT_REPO: &str = "homelab27/brain";

#[derive(Debug, Default)]
pub struct UpdateOptions {
    pub check: bool,
    pub yes: bool,
    pub repo: Option<String>,
    pub timeout: Option<Duration>,
    /// Ruta del binario destino; por defecto `std::env::current_exe()`.
    pub to: Option<PathBuf>,
}

/// Exacción de `brain update` con `base_url` configurable (tests, mirrors).
pub fn run_update(opts: &UpdateOptions, base_url: Option<&str>) -> Result<i32> {
    let agent = ureq::AgentBuilder::new()
        .timeout(opts.timeout.unwrap_or(Duration::from_secs(30)))
        .build();
    let base = base_url.map(str::to_string).unwrap_or_else(|| {
        format!(
            "https://api.github.com/repos/{}",
            opts.repo.as_deref().unwrap_or(DEFAULT_REPO)
        )
    });
    let release = latest_release(&agent, &base)?;
    let current = env!("CARGO_PKG_VERSION");
    let latest = release.tag_name.trim_start_matches('v');
    println!("versión actual:  {current}");
    println!("última release:  {} ({})", latest, release.tag_name);
    if !is_newer(latest, current) {
        println!("Ya estás en la última versión.");
        return Ok(0);
    }
    if opts.check {
        println!("Actualización disponible.");
        return Ok(EXIT_UPDATE_AVAILABLE);
    }
    let target = detect_target()?;
    let asset_name = format!(
        "brain-{}-{}.{}",
        release.tag_name,
        target,
        archive_ext(target)
    );
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .with_context(|| {
            format!(
                "la release {} no publica el asset {asset_name}",
                release.tag_name
            )
        })?;
    println!("Descargando {asset_name}…");
    let archive = download(&agent, &asset.browser_download_url)?;
    // SHA256SUMS.txt vive junto al asset en la release.
    let checksums_url = join_url(
        asset.browser_download_url.trim_end_matches(&asset_name),
        "SHA256SUMS.txt",
    );
    let checksums_bytes = download(&agent, &checksums_url)?;
    let checksums = String::from_utf8(checksums_bytes).context("SHA256SUMS.txt no es UTF-8")?;
    verify_checksum(&archive, &asset_name, &checksums)?;
    let binario = extract_binary(&archive, target)?;
    let to = match &opts.to {
        Some(to) => to.clone(),
        None => std::env::current_exe().context("no pude localizar el binario en uso")?,
    };
    if !confirm(opts, &to, latest)? {
        println!("Cancelado.");
        return Ok(0);
    }
    install(&binario, &to)?;
    println!("Instalada {latest} en {} (backup: brain.bak)", to.display());
    Ok(0)
}

fn join_url(base: &str, name: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), name)
}

#[derive(Debug, serde::Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, serde::Deserialize)]
struct Asset {
    name: String,
    /// URL de descarga directa del asset.
    browser_download_url: String,
}

fn latest_release(agent: &ureq::Agent, base: &str) -> Result<Release> {
    let url = join_url(base.trim_end_matches('/'), "releases/latest");
    let mut text = String::new();
    agent
        .get(&url)
        .call()
        .with_context(|| format!("no pude consultar {url}"))?
        .into_reader()
        .read_to_string(&mut text)
        .context("respuesta inválida de la API de releases")?;
    serde_json::from_str(&text).with_context(|| format!("respuesta inesperada de {url}"))
}

fn download(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    agent
        .get(url)
        .call()
        .with_context(|| format!("descarga fallida: {url}"))?
        .into_reader()
        .read_to_end(&mut data)
        .context("lectura de la descarga fallida")?;
    Ok(data)
}

/// SHA256SUMS.txt usa el formato de `sha256sum`: `<hex>  <nombre>`.
pub fn verify_checksum(data: &[u8], asset_name: &str, checksums: &str) -> Result<()> {
    let digest = hex(&Sha256::digest(data));
    for line in checksums.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(expected), Some(name)) = (parts.next(), parts.next())
            && name.trim_start_matches('*') == asset_name
        {
            if !expected.eq_ignore_ascii_case(&digest) {
                bail!(
                    "checksum inválido para {asset_name}: esperado {expected}, descargado {digest}"
                );
            }
            return Ok(());
        }
    }
    bail!("{asset_name} no aparece en SHA256SUMS.txt");
}

/// Extrae el binario `brain`/`brain.exe` del tar.gz o zip del target.
pub fn extract_binary(archive: &[u8], target: &str) -> Result<Vec<u8>> {
    let binary = binary_name(target);
    if target.ends_with("windows-msvc") {
        let reader = std::io::Cursor::new(archive);
        let mut zip = zip::ZipArchive::new(reader).context("zip inválido")?;
        let mut entry = zip
            .by_name(binary)
            .with_context(|| format!("el zip no contiene {binary}"))?;
        let mut out = Vec::new();
        entry.read_to_end(&mut out)?;
        Ok(out)
    } else {
        let gz = flate2::read::GzDecoder::new(archive);
        let mut tar = tar::Archive::new(gz);
        for entry in tar.entries().context("tar inválido")? {
            let mut entry = entry.context("entrada de tar inválida")?;
            let path = entry.path()?.to_path_buf();
            if path == Path::new(binary) {
                let mut out = Vec::new();
                entry.read_to_end(&mut out)?;
                return Ok(out);
            }
        }
        bail!("el archivo no contiene {binary}");
    }
}

fn binary_name(target: &str) -> &'static str {
    if target.ends_with("windows-msvc") {
        "brain.exe"
    } else {
        "brain"
    }
}

fn archive_ext(target: &str) -> &'static str {
    if target.ends_with("windows-msvc") {
        "zip"
    } else {
        "tar.gz"
    }
}

pub fn detect_target() -> Result<&'static str> {
    Ok(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        (os, arch) => bail!("plataforma no soportada: {os}-{arch}"),
    })
}

/// True si `latest > current` según semver (sin prereleases).
pub fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim_start_matches('v')
            .split('.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let (l, c) = (parse(latest), parse(current));
    for i in 0..l.len().max(c.len()) {
        let a = l.get(i).copied().unwrap_or(0);
        let b = c.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

fn confirm(opts: &UpdateOptions, to: &Path, latest: &str) -> Result<bool> {
    if opts.yes {
        return Ok(true);
    }
    if !std::io::stdin().is_terminal() {
        bail!("no-TTY: usa --yes para instalar sin confirmación");
    }
    let mut input = String::new();
    print!("¿Instalar {latest} en {}? [s/N] ", to.display());
    std::io::stdout().flush()?;
    std::io::stdin().read_line(&mut input)?;
    Ok(matches!(
        input.trim().to_lowercase().as_str(),
        "s" | "si" | "sí" | "y" | "yes"
    ))
}

/// Backup + instalación atómica: escribe a un temporal en el mismo directorio
/// y renombra sobre el destino.
pub fn install(binary: &[u8], to: &Path) -> Result<()> {
    let dir = to
        .parent()
        .with_context(|| "destino sin directorio padre")?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".brain-new-{}", std::process::id()));
    fs::write(&tmp, binary).with_context(|| format!("escritura de {} fallida", tmp.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))
            .context("permisos del binario fallidos")?;
    }
    let backup = dir.join("brain.bak");
    if to.exists() {
        fs::copy(to, &backup).context("backup del binario anterior fallido")?;
    }
    fs::rename(&tmp, to).with_context(|| format!("instalación en {} fallida", to.display()))?;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_compara() {
        assert!(is_newer("2.10.0", "2.9.0"));
        assert!(is_newer("3.0.0", "2.99.99"));
        assert!(!is_newer("2.9.0", "2.9.0"));
        assert!(!is_newer("2.9.0", "2.10.0"));
        assert!(!is_newer("2.9", "2.9.0"));
    }

    #[test]
    fn checksum_valido_invalido() {
        let data = b"hola";
        let sums = format!(
            "{}  brain-v2.10.0-x86_64-unknown-linux-gnu.tar.gz",
            hex(&Sha256::digest(data))
        );
        assert!(
            verify_checksum(data, "brain-v2.10.0-x86_64-unknown-linux-gnu.tar.gz", &sums).is_ok()
        );
        let bad = sums.replace(&hex(&Sha256::digest(data)), "0000");
        assert!(
            verify_checksum(data, "brain-v2.10.0-x86_64-unknown-linux-gnu.tar.gz", &bad).is_err()
        );
        assert!(verify_checksum(data, "otro.tar.gz", &sums).is_err());
    }

    #[test]
    fn extrae_binario_de_tar_gz() {
        let mut tar = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(3);
        header.set_cksum();
        tar.append_data(&mut header, "brain", std::io::Cursor::new(b"bin"))
            .unwrap();
        let bytes = tar.into_inner().unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(&bytes).unwrap();
        let archive = gz.finish().unwrap();
        assert_eq!(
            extract_binary(&archive, "x86_64-unknown-linux-gnu").unwrap(),
            b"bin"
        );
    }

    #[test]
    fn instala_con_backup_atomico() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("brain");
        fs::write(&to, b"viejo").unwrap();
        install(b"nuevo", &to).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"nuevo");
        assert_eq!(fs::read(dir.path().join("brain.bak")).unwrap(), b"viejo");
        assert!(
            !dir.path()
                .join(format!(".brain-new-{}", std::process::id()))
                .exists()
        );
    }
}
