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

#[derive(Debug, Clone, Copy)]
pub struct Harness {
    pub id: &'static str,
    pub label: &'static str,
    pub aliases: &'static [&'static str],
    pub target: Option<&'static str>,
    pub scope: Scope,
    pub format: Format,
    pub hooks: bool,
    pub skills: bool,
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
        hooks: true,
        skills: true,
        notes: "Hooks documentados; esta integración solo instala MCP e instrucciones.",
    },
    Harness {
        id: "cursor",
        label: "Cursor",
        aliases: &[],
        target: Some(".cursor/mcp.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: false,
        skills: false,
        notes: "MCP local y reglas AGENTS.md.",
    },
    Harness {
        id: "qwen-code",
        label: "Qwen Code",
        aliases: &["qwen"],
        target: Some(".qwen/settings.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: true,
        skills: true,
        notes: "Formato documentado de settings; verificar por versión.",
    },
    Harness {
        id: "qoder",
        label: "Qoder",
        aliases: &["coder"],
        target: Some(".qoder/mcp.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: true,
        skills: true,
        notes: "Configuración de proyecto; verificar por versión.",
    },
    Harness {
        id: "codex",
        label: "Codex",
        aliases: &[],
        target: Some("config.toml"),
        scope: Scope::Global,
        format: Format::TomlMcpServers,
        hooks: false,
        skills: false,
        notes: "Configuración global en CODEX_HOME o ~/.codex/config.toml.",
    },
    Harness {
        id: "opencode",
        label: "OpenCode",
        aliases: &[],
        target: Some("opencode.json"),
        scope: Scope::Project,
        format: Format::OpenCodeJson,
        hooks: false,
        skills: false,
        notes: "Objeto mcp con type local y comando en array.",
    },
    Harness {
        id: "copilot",
        label: "GitHub Copilot CLI",
        aliases: &["github-copilot"],
        target: Some(".github/mcp.json"),
        scope: Scope::Project,
        format: Format::CopilotJson,
        hooks: false,
        skills: false,
        notes: "mcpServers con type local y tools; se carga tras confiar en el proyecto.",
    },
    Harness {
        id: "pi",
        label: "Pi",
        aliases: &["pi-agent"],
        target: Some(".pi/mcp.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: false,
        skills: false,
        notes: "MCP de proyecto; Pi lo lee tras confiar en el proyecto. AGENTS.md soportado.",
    },
    Harness {
        id: "dsh",
        label: "DeepSeek Harness",
        aliases: &["deepseek", "deepseek-harness"],
        target: Some("profiles/desktop/cordis.patch.yml"),
        scope: Scope::Global,
        format: Format::DshProfileYaml,
        hooks: false,
        skills: false,
        notes: "Perfil desktop en DSH_HOME o ~/.dsh; inserta dsh-mcp-client stdio.",
    },
    Harness {
        id: "gemini-cli",
        label: "Gemini CLI",
        aliases: &["gemini"],
        target: Some(".gemini/settings.json"),
        scope: Scope::Project,
        format: Format::JsonMcpServers,
        hooks: false,
        skills: false,
        notes: "MCP local; verificar por versión.",
    },
    Harness {
        id: "generic",
        label: "Cliente MCP genérico",
        aliases: &[],
        target: None,
        scope: Scope::Project,
        format: Format::Generic,
        hooks: false,
        skills: false,
        notes: "Imprime el snippet de configuración sin escribir archivos.",
    },
];

pub fn find(id: &str) -> Option<&'static Harness> {
    let id = id.to_lowercase();
    HARNESSES
        .iter()
        .find(|harness| harness.id == id || harness.aliases.iter().any(|alias| *alias == id))
}
