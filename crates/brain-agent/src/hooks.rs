use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::harness::HookStyle;

pub const START_MARKER: &str = "agents hook start";
pub const END_MARKER: &str = "agents hook end";

pub fn entries(style: HookStyle, brain: &str, binary: &Path) -> Value {
    match style {
        HookStyle::ClaudeSettings => claude_entries(brain, binary),
        HookStyle::CopilotHooks => copilot_entries(brain, binary),
    }
}

pub fn merge(style: HookStyle, target: &Path, brain: &str, binary: &Path) -> Result<()> {
    match style {
        HookStyle::ClaudeSettings => merge_claude(target, brain, binary),
        HookStyle::CopilotHooks => merge_copilot(target, brain, binary),
    }
}

fn claude_entries(brain: &str, binary: &Path) -> Value {
    json!({
        "SessionStart": [{
            "hooks": [{
                "type": "command",
                "command": claude_command(brain, binary, "start"),
                "timeout": 20,
                "statusMessage": "Cargando contexto de Brain"
            }]
        }],
        "Stop": [{
            "hooks": [{
                "type": "command",
                "command": claude_command(brain, binary, "end"),
                "timeout": 10,
                "statusMessage": "Recordatorio de cierre de Brain"
            }]
        }]
    })
}

fn copilot_entries(brain: &str, binary: &Path) -> Value {
    json!({
        "version": 1,
        "hooks": {
            "sessionStart": [{
                "type": "command",
                "command": copilot_command(brain, binary),
                "timeoutSec": 20
            }]
        }
    })
}

fn merge_claude(target: &Path, brain: &str, binary: &Path) -> Result<()> {
    let mut value = read_object(target)?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("la configuración no es un objeto JSON"))?;
    let hooks = object.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("hooks no es un objeto"))?;
    let wanted = claude_entries(brain, binary);
    for (event, marker) in [("SessionStart", START_MARKER), ("Stop", END_MARKER)] {
        let list = hooks.entry(event).or_insert_with(|| json!([]));
        let list = list
            .as_array_mut()
            .ok_or_else(|| anyhow::anyhow!("hooks.{event} no es una lista"))?;
        if serde_json::to_string(&*list)?.contains(marker) {
            continue;
        }
        if let Some(extra) = wanted[event].as_array() {
            list.extend(extra.iter().cloned());
        }
    }
    fs::write(target, serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

fn merge_copilot(target: &Path, brain: &str, binary: &Path) -> Result<()> {
    let mut value = read_object(target)?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("la configuración no es un objeto JSON"))?;
    object.insert("version".into(), json!(1));
    let hooks = object.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("hooks no es un objeto"))?;
    let list = hooks.entry("sessionStart").or_insert_with(|| json!([]));
    let list = list
        .as_array_mut()
        .ok_or_else(|| anyhow::anyhow!("hooks.sessionStart no es una lista"))?;
    if !serde_json::to_string(&*list)?.contains(START_MARKER)
        && let Some(extra) = copilot_entries(brain, binary)["hooks"]["sessionStart"].as_array()
    {
        list.extend(extra.iter().cloned());
    }
    fs::write(target, serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

fn read_object(target: &Path) -> Result<Value> {
    if target.exists() {
        serde_json::from_str(&fs::read_to_string(target)?)
            .with_context(|| format!("JSON inválido en {}", target.display()))
    } else {
        Ok(json!({}))
    }
}

fn claude_command(brain: &str, binary: &Path, event: &str) -> String {
    format!(
        "{} --brain {} agents hook {event}",
        quote(&binary.to_string_lossy()),
        quote(brain)
    )
}

fn copilot_command(brain: &str, binary: &Path) -> String {
    format!(
        "{} --brain {} agents hook start --format copilot",
        quote(&binary.to_string_lossy()),
        quote(brain)
    )
}

fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
