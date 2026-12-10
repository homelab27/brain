//! Resaltado de sintaxis para bloques de código Markdown.

use std::sync::OnceLock;

use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};
use syntect::{
    easy::HighlightLines,
    highlighting::{FontStyle, Style as SynStyle, ThemeSet},
    parsing::SyntaxSet,
    util::LinesWithEndings,
};

use crate::theme::Theme;

fn syntaxes() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn themes() -> &'static ThemeSet {
    static THEMES: OnceLock<ThemeSet> = OnceLock::new();
    THEMES.get_or_init(ThemeSet::load_defaults)
}

const ALIASES: &[(&str, &str)] = &[
    ("rs", "Rust"),
    ("rust", "Rust"),
    ("ts", "TypeScript"),
    ("tsx", "TypeScript"),
    ("js", "JavaScript"),
    ("jsx", "JavaScript"),
    ("py", "Python"),
    ("python", "Python"),
    ("go", "Go"),
    ("sh", "Bourne Again Shell (bash)"),
    ("bash", "Bourne Again Shell (bash)"),
    ("zsh", "Bourne Again Shell (bash)"),
    ("sql", "SQL"),
    ("json", "JSON"),
    ("toml", "TOML"),
    ("yaml", "YAML"),
    ("yml", "YAML"),
    ("md", "Markdown"),
];

pub fn highlight(code: &str, language: &str, theme: &Theme) -> Vec<Line<'static>> {
    let sanitized = crate::markdown::sanitize(code);
    let mut fallback = Vec::new();
    for line in sanitized.lines().take(2000) {
        fallback.push(Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(theme.text),
        )));
    }
    if sanitized.lines().count() > 2000 {
        fallback.push(Line::from(Span::styled(
            "… bloque truncado a 2000 líneas",
            theme.warning_style(),
        )));
    }

    let syntax = resolve_syntax(language);
    let Some(syntax) = syntax else {
        return fallback;
    };
    let Some(highlight_theme) = themes().themes.get(theme.syntax_theme_name()) else {
        return fallback;
    };

    let mut highlighter = HighlightLines::new(syntax, highlight_theme);
    let mut lines = Vec::new();
    for raw in LinesWithEndings::from(&sanitized).take(2000) {
        let Ok(ranges) = highlighter.highlight_line(raw, syntaxes()) else {
            return fallback;
        };
        let mut spans = Vec::new();
        for (style, text) in ranges {
            let text = text.trim_end_matches('\n');
            if text.is_empty() {
                continue;
            }
            spans.push(Span::styled(text.to_string(), to_style(style, theme)));
        }
        lines.push(Line::from(spans));
    }
    if lines.is_empty() { fallback } else { lines }
}

fn resolve_syntax(language: &str) -> Option<&'static syntect::parsing::SyntaxReference> {
    let language = language.trim().to_ascii_lowercase();
    let canonical = ALIASES
        .iter()
        .find(|(alias, _)| *alias == language)
        .map(|(_, name)| *name)
        .unwrap_or(language.as_str());
    syntaxes()
        .find_syntax_by_token(canonical)
        .or_else(|| syntaxes().find_syntax_by_name(canonical))
        .or_else(|| syntaxes().find_syntax_by_token(&language))
}

fn to_style(style: SynStyle, theme: &Theme) -> Style {
    let mut out = Style::default().fg(theme.terminal_color(
        style.foreground.r,
        style.foreground.g,
        style.foreground.b,
    ));
    if theme.is_mono() {
        out = Style::default();
    }
    if style.font_style.contains(FontStyle::BOLD) {
        out = out.add_modifier(Modifier::BOLD);
    }
    if style.font_style.contains(FontStyle::ITALIC) {
        out = out.add_modifier(Modifier::ITALIC);
    }
    if style.font_style.contains(FontStyle::UNDERLINE) {
        out = out.add_modifier(Modifier::UNDERLINED);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Theme, ThemePreference};

    #[test]
    fn highlights_rust_and_falls_back_for_unknown() {
        let theme = Theme::resolve(ThemePreference::Dark);
        let lines = highlight("fn main() {}\n", "rust", &theme);
        assert!(!lines.is_empty());
        let unknown = highlight("plain\n", "lenguaje-inventado", &theme);
        assert_eq!(unknown.len(), 1);
    }
}
