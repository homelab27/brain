use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::config::write_atomic;

pub const NAMES: &[(&str, &str)] = &[
    (
        "brain-retomar",
        include_str!("../skills/brain-retomar/SKILL.md"),
    ),
    (
        "brain-cerrar",
        include_str!("../skills/brain-cerrar/SKILL.md"),
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedSkill {
    pub name: &'static str,
    pub path: PathBuf,
    pub existing: bool,
}

pub fn plan(root: &Path) -> Vec<PlannedSkill> {
    NAMES
        .iter()
        .map(|&(name, _)| {
            let path = root.join(name).join("SKILL.md");
            PlannedSkill {
                name,
                existing: path.exists(),
                path,
            }
        })
        .collect()
}

pub fn write(planned: &PlannedSkill, body: &str) -> Result<()> {
    if let Some(parent) = planned.path.parent() {
        fs::create_dir_all(parent)?;
    }
    write_atomic(&planned.path, body)?;
    Ok(())
}

pub fn body(name: &str) -> &'static str {
    NAMES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, body)| *body)
        .unwrap_or_default()
}

pub fn remove(path: &Path) -> Result<()> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::remove_dir(parent);
    }
    Ok(())
}
