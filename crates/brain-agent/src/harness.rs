#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    JsonMcpServers,
    TomlMcpServers,
    OpenCodeJson,
    Generic,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Self::JsonMcpServers => "json mcpServers",
            Self::TomlMcpServers => "toml mcp_servers",
            Self::OpenCodeJson => "opencode mcp",
            Self::Generic => "generic",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Harness {
    pub id: &'static str,
    pub label: &'static str,
    pub target: Option<&'static str>,
    pub format: Format,
    pub hooks: bool,
    pub skills: bool,
    pub notes: &'static str,
}

pub const HARNESSES: &[Harness] = &[
    Harness {
        id: "claude-code",
        label: "Claude Code / Desktop",
        target: Some(".mcp.json"),
        format: Format::JsonMcpServers,
        hooks: true,
        skills: true,
        notes: "Hooks documentados; esta integración solo instala MCP e instrucciones.",
    },
    Harness {
        id: "cursor",
        label: "Cursor",
        target: Some(".cursor/mcp.json"),
        format: Format::JsonMcpServers,
        hooks: false,
        skills: false,
        notes: "MCP local y reglas AGENTS.md.",
    },
    Harness {
        id: "qwen-code",
        label: "Qwen Code",
        target: Some(".qwen/settings.json"),
        format: Format::JsonMcpServers,
        hooks: true,
        skills: true,
        notes: "Formato documentado de settings; verificar por versión.",
    },
    Harness {
        id: "qoder",
        label: "Qoder",
        target: Some(".qoder/mcp.json"),
        format: Format::JsonMcpServers,
        hooks: true,
        skills: true,
        notes: "Configuración de proyecto; verificar por versión.",
    },
    Harness {
        id: "codex",
        label: "Codex",
        target: Some(".codex/config.toml"),
        format: Format::TomlMcpServers,
        hooks: false,
        skills: false,
        notes: "Algunas versiones usan configuración global (~/.codex).",
    },
    Harness {
        id: "opencode",
        label: "OpenCode",
        target: Some("opencode.json"),
        format: Format::OpenCodeJson,
        hooks: false,
        skills: false,
        notes: "Objeto mcp con type local y comando en array.",
    },
    Harness {
        id: "gemini-cli",
        label: "Gemini CLI",
        target: Some(".gemini/settings.json"),
        format: Format::JsonMcpServers,
        hooks: false,
        skills: false,
        notes: "MCP local; verificar por versión.",
    },
    Harness {
        id: "generic",
        label: "Cliente MCP genérico",
        target: None,
        format: Format::Generic,
        hooks: false,
        skills: false,
        notes: "Imprime el snippet de configuración sin escribir archivos.",
    },
];

pub fn find(id: &str) -> Option<&'static Harness> {
    HARNESSES.iter().find(|harness| harness.id == id)
}
