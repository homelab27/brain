use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub default_brain: Option<String>,
}

impl Config {
    pub fn load(home: &Path) -> Result<Self> {
        let path = home.join("config.toml");
        if !path.is_file() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("no se pudo leer {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("config.toml inválida: {}", path.display()))
    }

    pub fn ensure_init(home: &Path) -> Result<PathBuf> {
        let brains = home.join("brains");
        fs::create_dir_all(&brains)
            .with_context(|| format!("no se pudo crear {}", brains.display()))?;
        let config_path = home.join("config.toml");
        if !config_path.is_file() {
            fs::write(&config_path, "default_brain = \"\"\n")?;
        }
        Ok(config_path)
    }
}
