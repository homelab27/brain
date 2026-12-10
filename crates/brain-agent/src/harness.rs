#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    JsonMcpServers,
    TomlMcpServers,
    OpenCodeJson,
    CopilotJson,
    DshProfileYaml,
    Generic,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Self::JsonMcpServers => "json mcpServers",
            Self::TomlMcpServers => "toml mcp_servers",
            Self::OpenCodeJson => "opencode mcp",
            Self::CopilotJson => "copilot json",
            Self::DshProfileYaml => "dsh profile yaml",
            Self::Generic => "generic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Project,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookStyle {
    ClaudeSettings,
    CopilotHooks,
    PiExtension,
    OpenCodePlugin,
}

#[derive(Debug, Clone, Copy)]
pub struct HookSupport {
    pub project: Option<&'static str>,
    pub global: Option<&'static str>,
    pub style: HookStyle,
}

#[derive(Debug, Clone, Copy)]
pub struct SkillSupport {
    pub project: Option<&'static str>,
    pub global: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct Harness {
    pub id: &'static str,
    pub label: &'static str,
    pub aliases: &'static [&'static str],
    pub target: Option<&'static str>,
    pub scope: Scope,
    pub format: Format,
    pub hooks: Option<HookSupport>,
    pub skills: Option<SkillSupport>,
    pub notes: &'static str,
}

pub const HARNESSES: &[Harness] = &[
    Harness {
        id: "claude-code",
        label: "Claude Code / Desktop",
        aliases: &["claude"],
        target: Some(".mcp.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: Some(HookSupport {
            project: Some(".claude/settings.json"),
            global: Some(".claude/settings.json"),
            style: HookStyle::ClaudeSettings,
        }),
        skills: Some(SkillSupport {
            project: Some(".claude/skills"),
            global: Some(".claude/skills"),
        }),
        notes: "MCP, hooks y skills por workspace o globales según --scope.",
    },
    Harness {
        id: "cursor",
        label: "Cursor",
        aliases: &[],
        target: Some(".cursor/mcp.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: None,
        skills: None,
        notes: "MCP local y reglas AGENTS.md.",
    },
    Harness {
        id: "qwen-code",
        label: "Qwen Code",
        aliases: &["qwen"],
        target: Some(".qwen/settings.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: Some(HookSupport {
            project: Some(".qwen/settings.json"),
            global: Some(".qwen/settings.json"),
            style: HookStyle::ClaudeSettings,
        }),
        skills: Some(SkillSupport {
            project: Some(".qwen/skills"),
            global: Some(".qwen/skills"),
        }),
        notes: "MCP y hooks comparten .qwen/settings.json; skills por workspace o globales.",
    },
    Harness {
        id: "qoder",
        label: "Qoder",
        aliases: &["coder"],
        target: Some(".qoder/mcp.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: Some(HookSupport {
            project: Some(".qoder/settings.json"),
            global: Some(".qoder/settings.json"),
            style: HookStyle::ClaudeSettings,
        }),
        skills: Some(SkillSupport {
            project: Some(".agents/skills"),
            global: Some(".agents/skills"),
        }),
        notes: "Hooks en .qoder/settings.json; skills en el directorio de agentes.",
    },
    Harness {
        id: "codex",
        label: "Codex",
        aliases: &[],
        target: Some("config.toml"),
        scope: Scope::Global,
        format: Format::TomlMcpServers,
        hooks: Some(HookSupport {
            project: None,
            global: Some("hooks.json"),
            style: HookStyle::ClaudeSettings,
        }),
        skills: Some(SkillSupport {
            project: None,
            global: Some("skills"),
        }),
        notes: "Solo global en CODEX_HOME: config.toml, hooks.json y skills.",
    },
    Harness {
        id: "opencode",
        label: "OpenCode",
        aliases: &[],
        target: Some("opencode.json"),
        scope: Scope::Project,
        format: Format::OpenCodeJson,
        hooks: Some(HookSupport {
            project: Some(".opencode/plugins/brain.js"),
            global: Some(".config/opencode/plugins/brain.js"),
            style: HookStyle::OpenCodePlugin,
        }),
        skills: Some(SkillSupport {
            project: Some(".opencode/skills"),
            global: Some(".config/opencode/skills"),
        }),
        notes: "MCP en opencode.json; plugin y skills por workspace o globales.",
    },
    Harness {
        id: "copilot",
        label: "GitHub Copilot CLI",
        aliases: &["github-copilot"],
        target: Some(".mcp.json"),
        scope: Scope::Project,
        format: Format::CopilotJson,
        hooks: Some(HookSupport {
            project: Some(".github/hooks/brain.json"),
            global: Some(".copilot/hooks/brain.json"),
            style: HookStyle::CopilotHooks,
        }),
        skills: Some(SkillSupport {
            project: Some(".github/skills"),
            global: Some(".copilot/skills"),
        }),
        notes: "MCP en .mcp.json del workspace; hooks y skills por workspace o globales.",
    },
    Harness {
        id: "pi",
        label: "Pi",
        aliases: &["pi-agent"],
        target: Some(".pi/mcp.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: Some(HookSupport {
            project: Some(".pi/extensions/brain.js"),
            global: Some(".pi/agent/extensions/brain.js"),
            style: HookStyle::PiExtension,
        }),
        skills: Some(SkillSupport {
            project: Some(".pi/skills"),
            global: Some(".pi/agent/skills"),
        }),
        notes: "MCP en .pi/mcp.json; extensión y skills por workspace o globales. Requiere confiar en el proyecto.",
    },
    Harness {
        id: "dsh",
        label: "DeepSeek Harness",
        aliases: &["deepseek", "deepseek-harness"],
        target: Some("profiles/desktop/cordis.patch.yml"),
        scope: Scope::Global,
        format: Format::DshProfileYaml,
        hooks: None,
        skills: Some(SkillSupport {
            project: None,
            global: Some("skills"),
        }),
        notes: "MCP por bloque en el perfil; skills globales en DSH_HOME/skills; sin hooks.",
    },
    Harness {
        id: "gemini-cli",
        label: "Gemini CLI",
        aliases: &["gemini"],
        target: Some(".gemini/settings.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: None,
        skills: None,
        notes: "MCP local; verificar por versión.",
    },
    Harness {
        id: "generic",
        label: "Cliente MCP genérico",
        aliases: &[],
        target: None,
        scope: Scope::Project,
        format: Format::Generic,
        hooks: None,
        skills: None,
        notes: "Imprime el snippet de configuración sin escribir archivos.",
    },
];

pub fn find(id: &str) -> Option<&'static Harness> {
    let id = id.to_lowercase();
    HARNESSES
        .iter()
        .find(|harness| harness.id == id || harness.aliases.iter().any(|alias| *alias == id))
}
