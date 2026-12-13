use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::harness::Format;

const DSH_BEGIN: &str = "# agent-bridge:begin";
const DSH_END: &str = "# agent-bridge:end";

/// Escribe con temporal y rename para no dejar el destino a medias.
pub(crate) fn write_atomic(target: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    let temp = target.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&temp, contents)?;
    if let Ok(metadata) = fs::metadata(target) {
        fs::set_permissions(&temp, metadata.permissions())?;
    }
    if let Err(error) = fs::rename(&temp, target) {
        let _ = fs::remove_file(&temp);
        return Err(error.into());
    }
    Ok(())
}

pub fn mcp_snippet(brain: &str, binary: &Path) -> Value {
    json!({
        "mcpServers": {
            "brain": {
                "command": binary.to_string_lossy(),
                "args": ["--brain", brain, "mcp"]
            }
        }
    })
}

pub fn write_dsh_profile(target: &Path, brain: &str, binary: &Path) -> Result<()> {
    let mut current = if target.exists() {
        fs::read_to_string(target)?
    } else {
        String::new()
    };
    if current.contains(DSH_BEGIN) {
        bail!("{} ya contiene un bloque de Agent Bridge", target.display());
    }
    if !current.is_empty() && !current.ends_with('\n') {
        current.push('\n');
    }
    if !current.is_empty() {
        current.push('\n');
    }
    let command = serde_json::to_string(&binary.to_string_lossy().to_string())?;
    let brain = serde_json::to_string(brain)?;
    current.push_str(&format!(
        "{DSH_BEGIN}\n- insert:\n    - id: mcp-brain\n      name: \"@deepseek-ai/dsh-mcp-client\"\n      config:\n        serverName: brain\n        transport: stdio\n        command: {command}\n        args:\n          - --brain\n          - {brain}\n          - mcp\n{DSH_END}\n"
    ));
    write_atomic(target, current)?;
    Ok(())
}

pub fn remove_dsh_profile(target: &Path) -> Result<()> {
    let Ok(current) = fs::read_to_string(target) else {
        return Ok(());
    };
    let Some(start) = current.find(DSH_BEGIN) else {
        return Ok(());
    };
    let Some(end) = current.find(DSH_END) else {
        return Ok(());
    };
    let mut updated = current[..start].trim_end().to_string();
    let tail = current[end + DSH_END.len()..].trim_start_matches('\n');
    if !updated.is_empty() && !tail.is_empty() {
        updated.push('\n');
    }
    updated.push_str(tail);
    if updated.trim().is_empty() {
        fs::remove_file(target)?;
    } else {
        if !updated.ends_with('\n') {
            updated.push('\n');
        }
        write_atomic(target, updated)?;
    }
    Ok(())
}

pub fn write_json_mcp_servers(target: &Path, brain: &str, binary: &Path) -> Result<()> {
    let mut value = read_json_object(target)?;
    let servers = value
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("la configuración no es un objeto JSON"))?
        .entry("mcpServers")
        .or_insert_with(|| json!({}));
    let servers = servers
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("mcpServers no es un objeto"))?;
    servers.insert(
        "brain".to_string(),
        json!({
            "command": binary.to_string_lossy(),
            "args": ["--brain", brain, "mcp"]
        }),
    );
    write_atomic(target, serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

pub fn write_copilot(target: &Path, brain: &str, binary: &Path) -> Result<()> {
    // Copilot comparte .mcp.json con Claude Code: usa "stdio", que ambos aceptan.
    let mut value = read_json_object(target)?;
    let servers = value
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("la configuración no es un objeto JSON"))?
        .entry("mcpServers")
        .or_insert_with(|| json!({}));
    let servers = servers
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("mcpServers no es un objeto"))?;
    servers.insert(
        "brain".to_string(),
        json!({
            "type": "stdio",
            "command": binary.to_string_lossy(),
            "args": ["--brain", brain, "mcp"],
            "tools": ["*"]
        }),
    );
    write_atomic(target, serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

pub fn write_opencode(target: &Path, brain: &str, binary: &Path) -> Result<()> {
    let mut value = read_json_object(target)?;
    let mcp = value
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("la configuración no es un objeto JSON"))?
        .entry("mcp")
        .or_insert_with(|| json!({}));
    let mcp = mcp
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("mcp no es un objeto"))?;
    mcp.insert(
        "brain".to_string(),
        json!({
            "type": "local",
            "command": [binary.to_string_lossy(), "--brain", brain, "mcp"],
            "enabled": true
        }),
    );
    write_atomic(target, serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

pub fn write_toml_mcp_servers(target: &Path, brain: &str, binary: &Path) -> Result<()> {
    let mut value: toml::Value = if target.exists() {
        toml::from_str(&fs::read_to_string(target)?)
            .with_context(|| format!("TOML inválido en {}", target.display()))?
    } else {
        toml::Value::Table(Default::default())
    };
    let table = value
        .as_table_mut()
        .ok_or_else(|| anyhow::anyhow!("la configuración no es una tabla TOML"))?;
    let servers = table
        .entry("mcp_servers")
        .or_insert_with(|| toml::Value::Table(Default::default()));
    let servers = servers
        .as_table_mut()
        .ok_or_else(|| anyhow::anyhow!("mcp_servers no es una tabla"))?;
    let mut entry = toml::Table::new();
    entry.insert(
        "command".into(),
        toml::Value::String(binary.to_string_lossy().to_string()),
    );
    entry.insert(
        "args".into(),
        toml::Value::Array(vec![
            toml::Value::String("--brain".into()),
            toml::Value::String(brain.into()),
            toml::Value::String("mcp".into()),
        ]),
    );
    servers.insert("brain".into(), toml::Value::Table(entry));
    write_atomic(target, toml::to_string_pretty(&value)?)?;
    Ok(())
}

/// Elimina de forma quirúrgica la entrada `brain` del fichero de configuración,
/// conservando el resto del contenido y las ediciones que haya hecho la persona.
pub fn remove_mcp(format: Format, target: &Path) -> Result<()> {
    if format == Format::Generic || !target.exists() {
        return Ok(());
    }
    match format {
        Format::JsonMcpServers | Format::CopilotJson => remove_json_server(target, "mcpServers"),
        Format::OpenCodeJson => remove_json_server(target, "mcp"),
        Format::TomlMcpServers => remove_toml_server(target),
        Format::DshProfileYaml => remove_dsh_profile(target),
        Format::Generic => Ok(()),
    }
}

fn remove_json_server(target: &Path, container: &str) -> Result<()> {
    let mut value = read_json_object(target)?;
    let Some(object) = value.as_object_mut() else {
        return Ok(());
    };
    let Some(servers) = object.get_mut(container).and_then(Value::as_object_mut) else {
        return Ok(());
    };
    if servers.remove("brain").is_none() {
        return Ok(());
    }
    if servers.is_empty() {
        object.remove(container);
    }
    write_atomic(target, serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

fn remove_toml_server(target: &Path) -> Result<()> {
    let mut value: toml::Value = toml::from_str(&fs::read_to_string(target)?)
        .with_context(|| format!("TOML inválido en {}", target.display()))?;
    let Some(table) = value.as_table_mut() else {
        return Ok(());
    };
    let Some(servers) = table
        .get_mut("mcp_servers")
        .and_then(toml::Value::as_table_mut)
    else {
        return Ok(());
    };
    if servers.remove("brain").is_none() {
        return Ok(());
    }
    if servers.is_empty() {
        table.remove("mcp_servers");
    }
    write_atomic(target, toml::to_string_pretty(&value)?)?;
    Ok(())
}

fn read_json_object(target: &Path) -> Result<Value> {
    if target.exists() {
        serde_json::from_str(&fs::read_to_string(target)?)
            .with_context(|| format!("JSON inválido en {}", target.display()))
    } else {
        Ok(json!({}))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn write_atomic_replaces_and_keeps_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, "{}").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

        write_atomic(&path, r#"{"a":1}"#).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), r#"{"a":1}"#);
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert!(!fs::read_dir(dir.path()).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("tmp-")
        }));
    }
}
