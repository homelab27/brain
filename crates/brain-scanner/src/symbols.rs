use brain_core::ScanSymbol;
use tree_sitter::Node;

use super::chunks::redact;
use super::make_scan_symbol;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    TypeScript,
    Tsx,
    JavaScript,
    Python,
    Go,
}

impl Language {
    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension {
            "rs" => Some(Self::Rust),
            "ts" => Some(Self::TypeScript),
            "tsx" => Some(Self::Tsx),
            "js" | "jsx" | "mjs" | "cjs" => Some(Self::JavaScript),
            "py" => Some(Self::Python),
            "go" => Some(Self::Go),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::Tsx => "tsx",
            Self::JavaScript => "javascript",
            Self::Python => "python",
            Self::Go => "go",
        }
    }

    fn parser(self) -> Option<tree_sitter::Parser> {
        let language: tree_sitter::Language = match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
            Self::Go => tree_sitter_go::LANGUAGE.into(),
        };
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&language).ok()?;
        Some(parser)
    }
}

pub fn extract(language: Language, source: &str) -> Option<Vec<ScanSymbol>> {
    let mut parser = language.parser()?;
    let tree = parser.parse(source, None)?;
    let mut symbols = Vec::new();
    walk(language, tree.root_node(), source, &mut symbols, None, 0);
    Some(symbols)
}

fn walk(
    language: Language,
    node: Node<'_>,
    source: &str,
    out: &mut Vec<ScanSymbol>,
    parent: Option<usize>,
    depth: usize,
) {
    if depth > 64 {
        return;
    }
    if let Some(kind) = symbol_kind(language, node.kind()) {
        let raw_name = symbol_name(node, source).unwrap_or_else(|| node.kind().to_string());
        let name = redact(&raw_name);
        let start = node.start_position().row as i64 + 1;
        let end = node.end_position().row as i64 + 1;
        let signature = node
            .utf8_text(source.as_bytes())
            .ok()
            .and_then(|text| text.lines().next())
            .map(|line| redact(line.trim()));
        out.push(make_scan_symbol(name, kind, start, end, signature, parent));
        let index = out.len() - 1;
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            walk(language, child, source, out, Some(index), depth + 1);
        }
        return;
    }
    if import_kind(language, node.kind()) {
        let raw = node
            .utf8_text(source.as_bytes())
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let name: String = raw.chars().take(200).collect();
        let name = redact(&name);
        out.push(make_scan_symbol(
            name.clone(),
            "import",
            node.start_position().row as i64 + 1,
            node.end_position().row as i64 + 1,
            Some(name),
            parent,
        ));
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk(language, child, source, out, parent, depth + 1);
    }
}

fn symbol_kind(language: Language, kind: &str) -> Option<&'static str> {
    match language {
        Language::Rust => match kind {
            "function_item" => Some("function"),
            "struct_item" => Some("struct"),
            "enum_item" => Some("enum"),
            "trait_item" => Some("trait"),
            "impl_item" => Some("impl"),
            "mod_item" => Some("module"),
            "macro_definition" => Some("macro"),
            "static_item" => Some("static"),
            "const_item" => Some("const"),
            _ => None,
        },
        Language::TypeScript | Language::Tsx | Language::JavaScript => match kind {
            "function_declaration" | "function_signature" => Some("function"),
            "class_declaration" | "abstract_class_declaration" => Some("class"),
            "method_definition" | "method_signature" => Some("method"),
            "interface_declaration" => Some("interface"),
            "type_alias_declaration" => Some("type"),
            "enum_declaration" => Some("enum"),
            _ => None,
        },
        Language::Python => match kind {
            "function_definition" => Some("function"),
            "class_definition" => Some("class"),
            _ => None,
        },
        Language::Go => match kind {
            "function_declaration" => Some("function"),
            "method_declaration" => Some("method"),
            "type_spec" => Some("type"),
            _ => None,
        },
    }
}

fn import_kind(language: Language, kind: &str) -> bool {
    match language {
        Language::Rust => kind == "use_declaration",
        Language::TypeScript | Language::Tsx | Language::JavaScript => kind == "import_statement",
        Language::Python => kind == "import_statement" || kind == "import_from_statement",
        Language::Go => kind == "import_declaration",
    }
}

fn symbol_name(node: Node<'_>, source: &str) -> Option<String> {
    for field in ["name", "type", "declarator"] {
        if let Some(child) = node.child_by_field_name(field)
            && let Ok(text) = child.utf8_text(source.as_bytes())
        {
            let text = text.trim();
            if !text.is_empty() {
                return Some(text.to_string());
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(
            child.kind(),
            "identifier" | "type_identifier" | "field_identifier" | "property_identifier"
        ) && let Ok(text) = child.utf8_text(source.as_bytes())
        {
            let text = text.trim();
            if !text.is_empty() {
                return Some(text.to_string());
            }
        }
    }
    None
}
