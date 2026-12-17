use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const SUBDIRS: [&str; 7] = [
    "attachments",
    "backups",
    "exports",
    "logs",
    "cache",
    "indexes",
    "templates",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub data_dir: PathBuf,
    pub default_brain: Option<String>,
    pub backup_retention_days: u32,
    pub telemetry: bool,
    pub llm: LlmConfig,
    pub embeddings: EmbeddingsConfig,
    pub auto_relate: AutoRelateConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoRelateConfig {
    pub enabled: bool,
    pub direct_threshold: f64,
    pub propose_threshold: f64,
    pub max_links: usize,
}

impl Default for AutoRelateConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            direct_threshold: 0.85,
            propose_threshold: 0.75,
            max_links: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LlmConfig {
    pub mode: String,
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub api_key_env: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EmbeddingsConfig {
    pub mode: String,
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub api_key_env: String,
    pub dimensions: u32,
}

impl Default for EmbeddingsConfig {
    fn default() -> Self {
        Self {
            mode: "disabled".into(),
            provider: String::new(),
            model: String::new(),
            base_url: String::new(),
            api_key_env: "BRAIN_EMBEDDINGS_API_KEY".into(),
            dimensions: 0,
        }
    }
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            mode: "disabled".into(),
            provider: String::new(),
            model: String::new(),
            base_url: String::new(),
            api_key_env: "BRAIN_LLM_API_KEY".into(),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::new(),
            default_brain: None,
            backup_retention_days: 30,
            telemetry: false,
            llm: LlmConfig::default(),
            embeddings: EmbeddingsConfig::default(),
            auto_relate: AutoRelateConfig::default(),
        }
    }
}

impl Config {
    /// Carga la configuración del directorio de datos, creándolo si no existe.
    pub fn load_or_init(home: &Path) -> Result<(Self, PathBuf)> {
        fs::create_dir_all(home).with_context(|| format!("no se pudo crear {}", home.display()))?;
        set_mode(home, 0o700)?;
        let home = home
            .canonicalize()
            .with_context(|| format!("no se pudo resolver {}", home.display()))?;

        for sub in SUBDIRS {
            let dir = home.join(sub);
            fs::create_dir_all(&dir)
                .with_context(|| format!("no se pudo crear {}", dir.display()))?;
            set_mode(&dir, 0o700)?;
        }

        let config_path = home.join("config.toml");
        let mut config = if config_path.exists() {
            let text = fs::read_to_string(&config_path)?;
            toml::from_str(&text)
                .with_context(|| format!("config.toml inválida: {}", config_path.display()))?
        } else {
            let config = Config {
                data_dir: home.clone(),
                ..Config::default()
            };
            fs::write(&config_path, toml::to_string_pretty(&config)?)?;
            set_mode(&config_path, 0o600)?;
            config
        };

        if config.data_dir.as_os_str().is_empty() {
            config.data_dir = home;
        } else if config.data_dir.is_relative() {
            config.data_dir = home.join(&config.data_dir);
        }
        Ok((config, config_path))
    }

    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join("brain.db")
    }

    /// Opciones de auto-relación; `None` si está deshabilitada o mal configurada.
    pub fn auto_relate_options(&self) -> Option<brain_storage::AutoRelateOptions> {
        if !self.auto_relate.enabled {
            return None;
        }
        match self.build_auto_relate_options() {
            Ok(options) => Some(options),
            Err(error) => {
                eprintln!("auto_relate deshabilitado: {error}");
                None
            }
        }
    }

    /// Opciones para el backfill explícito; funciona aunque `enabled = false`.
    pub fn auto_relate_backfill_options(&self) -> Result<brain_storage::AutoRelateOptions> {
        self.build_auto_relate_options().map_err(anyhow::Error::msg)
    }

    fn build_auto_relate_options(
        &self,
    ) -> std::result::Result<brain_storage::AutoRelateOptions, String> {
        let embeddings = brain_embeddings::EmbeddingConfig::from_settings(
            &self.embeddings.mode,
            &self.embeddings.model,
            &self.embeddings.base_url,
            &self.embeddings.api_key_env,
            self.embeddings.dimensions,
        )
        .map_err(|error| error.to_string())?;
        brain_storage::AutoRelateOptions::new(
            embeddings,
            self.auto_relate.direct_threshold,
            self.auto_relate.propose_threshold,
            self.auto_relate.max_links,
        )
        .map_err(|error| error.to_string())
    }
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
