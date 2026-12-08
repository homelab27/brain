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
    pub target: &'static str,
    pub scope: Scope,
    pub style: HookStyle,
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
    pub skills: Option<&'static str>,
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
            target: ".claude/settings.json",
            scope: Scope::Project,
            style: HookStyle::ClaudeSettings,
        }),
        skills: Some("~/.claude/skills"),
        notes: "MCP e instrucciones; con --hooks usa .claude/settings.json y con --skills ~/.claude/skills.",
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
            target: ".qwen/settings.json",
            scope: Scope::Project,
            style: HookStyle::ClaudeSettings,
        }),
        skills: Some("~/.qwen/skills"),
        notes: "MCP y hooks comparten .qwen/settings.json; skills en ~/.qwen/skills.",
    },
    Harness {
        id: "qoder",
        label: "Qoder",
        aliases: &["coder"],
        target: Some(".qoder/mcp.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: Some(HookSupport {
            target: ".qoder/settings.json",
            scope: Scope::Project,
            style: HookStyle::ClaudeSettings,
        }),
        skills: Some("~/.agents/skills"),
        notes: "Hooks en .qoder/settings.json; skills en el directorio de agentes ~/.agents/skills.",
    },
    Harness {
        id: "codex",
        label: "Codex",
        aliases: &[],
        target: Some("config.toml"),
        scope: Scope::Global,
        format: Format::TomlMcpServers,
        hooks: Some(HookSupport {
            target: "hooks.json",
            scope: Scope::Global,
            style: HookStyle::ClaudeSettings,
        }),
        skills: Some("~/.codex/skills"),
        notes: "Global en CODEX_HOME: config.toml, hooks.json y skills.",
    },
    Harness {
        id: "opencode",
        label: "OpenCode",
        aliases: &[],
        target: Some("opencode.json"),
        scope: Scope::Project,
        format: Format::OpenCodeJson,
        hooks: Some(HookSupport {
            target: ".opencode/plugins/brain.js",
            scope: Scope::Project,
            style: HookStyle::OpenCodePlugin,
        }),
        skills: Some(".opencode/skills"),
        notes: "MCP en opencode.json; plugin de contexto en .opencode/plugins; skills en .opencode/skills.",
    },
    Harness {
        id: "copilot",
        label: "GitHub Copilot CLI",
        aliases: &["github-copilot"],
        target: Some(".github/mcp.json"),
        scope: Scope::Project,
        format: Format::CopilotJson,
        hooks: Some(HookSupport {
            target: ".github/hooks/brain.json",
            scope: Scope::Project,
            style: HookStyle::CopilotHooks,
        }),
        skills: Some(".github/skills"),
        notes: "MCP en .github/mcp.json; hook sessionStart en .github/hooks/brain.json; skills en .github/skills.",
    },
    Harness {
        id: "pi",
        label: "Pi",
        aliases: &["pi-agent"],
        target: Some(".pi/mcp.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: Some(HookSupport {
            target: ".pi/extensions/brain.js",
            scope: Scope::Project,
            style: HookStyle::PiExtension,
        }),
        skills: Some(".pi/skills"),
        notes: "MCP en .pi/mcp.json; extensión de contexto en .pi/extensions; skills en .pi/skills.",
    },
    Harness {
        id: "dsh",
        label: "DeepSeek Harness",
        aliases: &["deepseek", "deepseek-harness"],
        target: Some("profiles/desktop/cordis.patch.yml"),
        scope: Scope::Global,
        format: Format::DshProfileYaml,
        hooks: None,
        skills: Some("~/.dsh/skills"),
        notes: "MCP por bloque en el perfil; skills en DSH_HOME/skills; sin mecanismo de hooks estable.",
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
