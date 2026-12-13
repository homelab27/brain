use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::config::write_atomic;
use crate::harness::HookStyle;

pub const START_MARKER: &str = "agents hook start";
pub const END_MARKER: &str = "agents hook end";
const MODULE_MARKER: &str = "agent-bridge:brain";

pub fn preview(style: HookStyle, brain: &str, binary: &Path) -> Result<String> {
    Ok(match style {
        HookStyle::ClaudeSettings => serde_json::to_string_pretty(&claude_entries(brain, binary))?,
        HookStyle::CopilotHooks => serde_json::to_string_pretty(&copilot_entries(brain, binary))?,
        HookStyle::PiExtension => pi_source(brain, binary),
        HookStyle::OpenCodePlugin => opencode_source(brain, binary),
    })
}

pub fn install(style: HookStyle, target: &Path, brain: &str, binary: &Path) -> Result<()> {
    match style {
        HookStyle::ClaudeSettings => merge_claude(target, brain, binary),
        HookStyle::CopilotHooks => merge_copilot(target, brain, binary),
        HookStyle::PiExtension => write_module(target, &pi_source(brain, binary)),
        HookStyle::OpenCodePlugin => write_module(target, &opencode_source(brain, binary)),
    }
}

/// Retira solo las entradas que instaló Brain, dejando intacto el resto del
/// fichero y cualquier edición posterior de la persona.
pub fn uninstall(style: HookStyle, target: &Path) -> Result<()> {
    if !target.exists() {
        return Ok(());
    }
    match style {
        HookStyle::PiExtension | HookStyle::OpenCodePlugin => {
            if fs::read_to_string(target)?.contains(MODULE_MARKER) {
                fs::remove_file(target)?;
            }
        }
        HookStyle::ClaudeSettings => remove_claude(target)?,
        HookStyle::CopilotHooks => remove_copilot(target)?,
    }
    Ok(())
}

fn remove_claude(target: &Path) -> Result<()> {
    let mut value = read_object(target)?;
    let Some(object) = value.as_object_mut() else {
        return Ok(());
    };
    let Some(hooks) = object.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(());
    };
    for event in ["SessionStart", "Stop"] {
        let Some(list) = hooks.get_mut(event).and_then(Value::as_array_mut) else {
            continue;
        };
        list.retain(|entry| {
            let text = serde_json::to_string(entry).unwrap_or_default();
            !text.contains(START_MARKER) && !text.contains(END_MARKER)
        });
        if list.is_empty() {
            hooks.remove(event);
        }
    }
    if hooks.is_empty() {
        object.remove("hooks");
    }
    write_atomic(target, serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

fn remove_copilot(target: &Path) -> Result<()> {
    let mut value = read_object(target)?;
    let Some(object) = value.as_object_mut() else {
        return Ok(());
    };
    if let Some(hooks) = object.get_mut("hooks").and_then(Value::as_object_mut) {
        if let Some(list) = hooks.get_mut("sessionStart").and_then(Value::as_array_mut) {
            list.retain(|entry| {
                !serde_json::to_string(entry)
                    .unwrap_or_default()
                    .contains(START_MARKER)
            });
            if list.is_empty() {
                hooks.remove("sessionStart");
            }
        }
        if hooks.is_empty() {
            object.remove("hooks");
        }
    }
    if object.len() == 1 && object.get("version").is_some_and(Value::is_number) {
        object.remove("version");
    }
    write_atomic(target, serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

fn write_module(target: &Path, source: &str) -> Result<()> {
    if target.exists() && !fs::read_to_string(target)?.contains(MODULE_MARKER) {
        bail!(
            "{} ya existe y no lo gestiona Brain; revísalo antes de instalar hooks",
            target.display()
        );
    }
    write_atomic(target, source)?;
    Ok(())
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

fn pi_source(brain: &str, binary: &Path) -> String {
    format!(
        r#"// agent-bridge:brain — contexto de sesión de Brain para Pi.
import {{ execFileSync }} from "node:child_process";

const BRAIN = {brain_bin};
const SLUG = {slug};

function loadContext() {{
  try {{
    const out = execFileSync(BRAIN, ["--brain", SLUG, "agents", "hook", "start"], {{
      input: JSON.stringify({{ cwd: process.cwd(), source: "new" }}),
      encoding: "utf8",
      timeout: 20000,
      stdio: ["pipe", "pipe", "ignore"]
    }});
    const payload = JSON.parse(out);
    return payload?.hookSpecificOutput?.additionalContext ?? "";
  }} catch {{
    return "";
  }}
}}

export default function (pi) {{
  let injected = false;
  let context = "";
  pi.on("session_start", async () => {{
    injected = false;
    context = "";
  }});
  pi.on("before_agent_start", async (event) => {{
    if (injected) return;
    injected = true;
    context = loadContext();
    if (!context) return;
    return {{ systemPrompt: event.systemPrompt + "\n\n" + context }};
  }});
}}
"#,
        brain_bin = js_string(&binary.to_string_lossy()),
        slug = js_string(brain)
    )
}

fn opencode_source(brain: &str, binary: &Path) -> String {
    format!(
        r#"// agent-bridge:brain — contexto de sesión de Brain para OpenCode.
import {{ execFileSync }} from "node:child_process";

const BRAIN = {brain_bin};
const SLUG = {slug};

function loadContext() {{
  try {{
    const out = execFileSync(BRAIN, ["--brain", SLUG, "agents", "hook", "start"], {{
      input: JSON.stringify({{ cwd: process.cwd(), source: "new" }}),
      encoding: "utf8",
      timeout: 20000,
      stdio: ["pipe", "pipe", "ignore"]
    }});
    const payload = JSON.parse(out);
    return payload?.hookSpecificOutput?.additionalContext ?? "";
  }} catch {{
    return "";
  }}
}}

export default {{
  id: "brain",
  async setup(ctx) {{
    const cache = new Map();
    await ctx.session.hook("context", (event) => {{
      const key = event.sessionID;
      if (!cache.has(key)) cache.set(key, loadContext());
      const context = cache.get(key);
      if (context) event.system.push({{ type: "text", text: context }});
    }});
  }}
}};
"#,
        brain_bin = js_string(&binary.to_string_lossy()),
        slug = js_string(brain)
    )
}

fn js_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into())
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
    write_atomic(target, serde_json::to_string_pretty(&value)?)?;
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
    write_atomic(target, serde_json::to_string_pretty(&value)?)?;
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
