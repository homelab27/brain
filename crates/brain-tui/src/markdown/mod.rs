//! Parser y render de Markdown para la TUI.
//!
//! El contenido de Brain es dato no confiable: se sanea antes de renderizar y
//! nunca se ejecutan escapes de terminal.

pub mod syntax;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

use crate::theme::Theme;

#[derive(Debug, Clone, PartialEq)]
enum Inline {
    Text {
        text: String,
        strong: bool,
        emphasis: bool,
        code: bool,
        strike: bool,
        link: Option<String>,
    },
}

impl Inline {
    fn plain(&self) -> &str {
        match self {
            Self::Text { text, .. } => text,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Block {
    Heading(u8, Vec<Inline>),
    Paragraph(Vec<Inline>),
    ListItem {
        depth: usize,
        marker: String,
        content: Vec<Inline>,
    },
    Quote(Vec<Inline>),
    Code {
        lang: String,
        text: String,
    },
    Table {
        aligns: Vec<pulldown_cmark::Alignment>,
        head: Vec<Vec<Vec<Inline>>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Rule,
}

#[derive(Debug, Clone, Default)]
pub struct RenderedDoc {
    pub lines: Vec<Line<'static>>,
}

#[derive(Debug, Clone, Default)]
pub struct MdDocument {
    blocks: Vec<Block>,
}

#[derive(Default)]
struct Styles {
    strong: usize,
    emphasis: usize,
    strike: usize,
    link: Option<String>,
}

impl Styles {
    fn is_strong(&self) -> bool {
        self.strong > 0
    }
    fn is_emphasis(&self) -> bool {
        self.emphasis > 0
    }
    fn is_strike(&self) -> bool {
        self.strike > 0
    }
}

struct Builder {
    blocks: Vec<Block>,
    styles: Styles,
    heading: Option<(u8, Vec<Inline>)>,
    paragraph: Vec<Inline>,
    quote_depth: usize,
    list_stack: Vec<(bool, u64, usize)>,
    items: Vec<(usize, String, Vec<Inline>)>,
    table: Option<TableBuilder>,
    code: Option<(String, String)>,
    in_paragraph: bool,
}

struct TableBuilder {
    aligns: Vec<pulldown_cmark::Alignment>,
    head: Vec<Vec<Vec<Inline>>>,
    rows: Vec<Vec<Vec<Inline>>>,
    current_row: Vec<Vec<Inline>>,
    cell: Vec<Inline>,
    in_head: bool,
}

impl Builder {
    fn push_text(&mut self, text: &str) {
        let text = text.to_string();
        if let Some((_, content)) = self.code.as_mut() {
            content.push_str(&text);
            return;
        }
        if let Some(item) = self.items.last_mut() {
            item.2.push(Inline::Text {
                text,
                strong: self.styles.is_strong(),
                emphasis: self.styles.is_emphasis(),
                code: false,
                strike: self.styles.is_strike(),
                link: self.styles.link.clone(),
            });
            return;
        }
        if let Some(table) = self.table.as_mut() {
            table.cell.push(Inline::Text {
                text,
                strong: self.styles.is_strong(),
                emphasis: self.styles.is_emphasis(),
                code: false,
                strike: self.styles.is_strike(),
                link: self.styles.link.clone(),
            });
            return;
        }
        if let Some((_, content)) = self.heading.as_mut() {
            content.push(Inline::Text {
                text,
                strong: true,
                emphasis: false,
                code: false,
                strike: false,
                link: None,
            });
            return;
        }
        self.paragraph.push(Inline::Text {
            text,
            strong: self.styles.is_strong(),
            emphasis: self.styles.is_emphasis(),
            code: false,
            strike: self.styles.is_strike(),
            link: self.styles.link.clone(),
        });
    }

    fn push_code(&mut self, text: &str) {
        let inline = Inline::Text {
            text: text.to_string(),
            strong: false,
            emphasis: false,
            code: true,
            strike: false,
            link: None,
        };
        if let Some(item) = self.items.last_mut() {
            item.2.push(inline);
        } else if let Some(table) = self.table.as_mut() {
            table.cell.push(inline);
        } else {
            self.paragraph.push(inline);
        }
    }

    fn flush_paragraph(&mut self) {
        if self.paragraph.is_empty() {
            return;
        }
        let content = std::mem::take(&mut self.paragraph);
        if self.quote_depth > 0 {
            self.blocks.push(Block::Quote(content));
        } else {
            self.blocks.push(Block::Paragraph(content));
        }
    }
}

pub fn parse(markdown: &str) -> MdDocument {
    let markdown = sanitize(markdown);
    if markdown.len() > 1_048_576 {
        let mut end = 1_048_576;
        while !markdown.is_char_boundary(end) {
            end -= 1;
        }
        return parse_impl(&markdown[..end]);
    }
    parse_impl(&markdown)
}

fn parse_impl(markdown: &str) -> MdDocument {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    let parser = Parser::new_ext(markdown, options);

    let mut builder = Builder {
        blocks: Vec::new(),
        styles: Styles::default(),
        heading: None,
        paragraph: Vec::new(),
        quote_depth: 0,
        list_stack: Vec::new(),
        items: Vec::new(),
        table: None,
        code: None,
        in_paragraph: false,
    };

    for event in parser {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    builder.in_paragraph = true;
                }
                Tag::Heading { level, .. } => {
                    builder.heading = Some((level as u8, Vec::new()));
                }
                Tag::BlockQuote(_) => builder.quote_depth += 1,
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        pulldown_cmark::CodeBlockKind::Fenced(info) => {
                            info.split_whitespace().next().unwrap_or("").to_string()
                        }
                        pulldown_cmark::CodeBlockKind::Indented => String::new(),
                    };
                    builder.code = Some((lang, String::new()));
                }
                Tag::List(start) => {
                    let ordered = start.is_some();
                    let next = start.unwrap_or(1);
                    builder
                        .list_stack
                        .push((ordered, next, builder.list_stack.len()));
                }
                Tag::Item => {
                    let (ordered, next, _) =
                        builder.list_stack.last().copied().unwrap_or((false, 1, 0));
                    let marker = if ordered {
                        format!("{next}.")
                    } else {
                        "•".to_string()
                    };
                    if let Some(last) = builder.list_stack.last_mut() {
                        last.1 += 1;
                    }
                    builder.items.push((
                        builder.list_stack.len().saturating_sub(1),
                        marker,
                        Vec::new(),
                    ));
                }
                Tag::Table(aligns) => {
                    builder.table = Some(TableBuilder {
                        aligns,
                        head: Vec::new(),
                        rows: Vec::new(),
                        current_row: Vec::new(),
                        cell: Vec::new(),
                        in_head: false,
                    });
                }
                Tag::TableHead => {
                    if let Some(table) = builder.table.as_mut() {
                        table.in_head = true;
                    }
                }
                Tag::TableRow => {
                    if let Some(table) = builder.table.as_mut() {
                        table.current_row.clear();
                    }
                }
                Tag::TableCell => {
                    if let Some(table) = builder.table.as_mut() {
                        table.cell.clear();
                    }
                }
                Tag::Emphasis => builder.styles.emphasis += 1,
                Tag::Strong => builder.styles.strong += 1,
                Tag::Strikethrough => builder.styles.strike += 1,
                Tag::Link { dest_url, .. } => builder.styles.link = Some(dest_url.to_string()),
                Tag::Image { dest_url, .. } => builder.styles.link = Some(dest_url.to_string()),
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => {
                    builder.in_paragraph = false;
                    if builder.items.is_empty() && builder.heading.is_none() {
                        builder.flush_paragraph();
                    }
                }
                TagEnd::Heading(_) => {
                    if let Some((level, content)) = builder.heading.take() {
                        builder.blocks.push(Block::Heading(level, content));
                    }
                }
                TagEnd::BlockQuote(_) => {
                    builder.quote_depth = builder.quote_depth.saturating_sub(1)
                }
                TagEnd::CodeBlock => {
                    if let Some((lang, text)) = builder.code.take() {
                        builder.blocks.push(Block::Code { lang, text });
                    }
                }
                TagEnd::List(_) => {
                    builder.list_stack.pop();
                }
                TagEnd::Item => {
                    if let Some((depth, marker, content)) = builder.items.pop() {
                        builder.blocks.push(Block::ListItem {
                            depth,
                            marker,
                            content,
                        });
                    }
                }
                TagEnd::Table => {
                    if let Some(table) = builder.table.take() {
                        builder.blocks.push(Block::Table {
                            aligns: table.aligns,
                            head: table.head,
                            rows: table.rows,
                        });
                    }
                }
                TagEnd::TableHead => {
                    if let Some(table) = builder.table.as_mut() {
                        table.in_head = false;
                        if !table.current_row.is_empty() {
                            let row = std::mem::take(&mut table.current_row);
                            table.head.push(row);
                        }
                    }
                }
                TagEnd::TableRow => {
                    if let Some(table) = builder.table.as_mut() {
                        let row = std::mem::take(&mut table.current_row);
                        if table.in_head {
                            table.head.push(row);
                        } else {
                            table.rows.push(row);
                        }
                    }
                }
                TagEnd::TableCell => {
                    if let Some(table) = builder.table.as_mut() {
                        let cell = std::mem::take(&mut table.cell);
                        table.current_row.push(cell);
                    }
                }
                TagEnd::Emphasis => {
                    builder.styles.emphasis = builder.styles.emphasis.saturating_sub(1)
                }
                TagEnd::Strong => builder.styles.strong = builder.styles.strong.saturating_sub(1),
                TagEnd::Strikethrough => {
                    builder.styles.strike = builder.styles.strike.saturating_sub(1)
                }
                TagEnd::Link | TagEnd::Image => builder.styles.link = None,
                _ => {}
            },
            Event::Text(text) => builder.push_text(&text),
            Event::Code(text) => builder.push_code(&text),
            Event::SoftBreak | Event::HardBreak => builder.push_text(" "),
            Event::Rule => {
                builder.flush_paragraph();
                builder.blocks.push(Block::Rule);
            }
            Event::TaskListMarker(done) => {
                builder.push_text(if done { "[x] " } else { "[ ] " });
            }
            _ => {}
        }
    }
    builder.flush_paragraph();
    MdDocument {
        blocks: builder.blocks,
    }
}

pub fn render(document: &MdDocument, theme: &Theme, width: usize) -> RenderedDoc {
    let width = width.max(20);
    let mut lines = Vec::new();
    for block in &document.blocks {
        match block {
            Block::Heading(level, content) => {
                if !lines.is_empty() {
                    lines.push(Line::default());
                }
                let style = match level {
                    1 => Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD),
                    2 => Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
                    _ => Style::default()
                        .fg(theme.muted)
                        .add_modifier(Modifier::BOLD),
                };
                lines.extend(wrap_inlines(content, style, "", 0, width, theme));
                if *level <= 2 {
                    lines.push(Line::from(Span::styled(
                        "─".repeat(width.min(48)),
                        theme.border_style(),
                    )));
                }
            }
            Block::Paragraph(content) => {
                lines.extend(wrap_inlines(
                    content,
                    Style::default().fg(theme.text),
                    "",
                    0,
                    width,
                    theme,
                ));
                lines.push(Line::default());
            }
            Block::Quote(content) => {
                lines.extend(wrap_inlines(
                    content,
                    Style::default().fg(theme.muted),
                    "│ ",
                    0,
                    width,
                    theme,
                ));
                lines.push(Line::default());
            }
            Block::ListItem {
                depth,
                marker,
                content,
            } => {
                let indent = "  ".repeat(*depth);
                let prefix = format!("{indent}{marker} ");
                let continuation = " ".repeat(prefix.width());
                lines.extend(wrap_inlines(
                    content,
                    Style::default().fg(theme.text),
                    &prefix,
                    continuation.width(),
                    width,
                    theme,
                ));
            }
            Block::Code { lang, text } => {
                lines.push(Line::from(Span::styled(
                    format!("  {}", if lang.is_empty() { "código" } else { lang }),
                    theme.muted_style().add_modifier(Modifier::BOLD),
                )));
                for line in syntax::highlight(text, lang, theme) {
                    let mut spans = vec![Span::raw("  ")];
                    spans.extend(line.spans);
                    lines.push(Line::from(spans));
                }
                lines.push(Line::default());
            }
            Block::Table { aligns, head, rows } => {
                lines.extend(render_table(aligns, head, rows, theme));
                lines.push(Line::default());
            }
            Block::Rule => {
                lines.push(Line::from(Span::styled(
                    "─".repeat(width.min(48)),
                    theme.border_style(),
                )));
                lines.push(Line::default());
            }
        }
    }
    RenderedDoc { lines }
}

fn wrap_inlines(
    inlines: &[Inline],
    base: Style,
    prefix: &str,
    indent: usize,
    width: usize,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let mut words: Vec<(String, Style)> = Vec::new();
    for inline in inlines {
        let style = inline_style(inline, base, theme);
        for (index, word) in inline.plain().split_whitespace().enumerate() {
            let separator = if index == 0 { "" } else { " " };
            words.push((format!("{separator}{word}"), style));
        }
    }
    if words.is_empty() {
        return Vec::new();
    }

    let mut lines = Vec::new();
    let mut current: Vec<Span<'static>> = Vec::new();
    let mut used = indent;
    let available = width.saturating_sub(indent).max(8);
    let mut first = true;

    for (word, style) in words {
        let word_width = word.trim_start().width();
        let extra = if current.is_empty() {
            word_width
        } else {
            word_width + 1
        };
        if used + extra > indent + available && !current.is_empty() {
            lines.push(finish_line(current, prefix, first));
            first = false;
            current = Vec::new();
            used = indent;
        }
        if current.is_empty() && word.starts_with(' ') {
            current.push(Span::styled(word.trim_start().to_string(), style));
            used += word_width;
        } else {
            current.push(Span::styled(word, style));
            used += extra;
        }
    }
    if !current.is_empty() {
        lines.push(finish_line(current, prefix, first));
    }
    lines
}

fn finish_line(mut spans: Vec<Span<'static>>, prefix: &str, first: bool) -> Line<'static> {
    if first && !prefix.is_empty() {
        spans.insert(0, Span::raw(prefix.to_string()));
    } else if !prefix.is_empty() {
        spans.insert(0, Span::raw(" ".repeat(prefix.width())));
    }
    Line::from(spans)
}

fn inline_style(inline: &Inline, base: Style, theme: &Theme) -> Style {
    let Inline::Text {
        strong,
        emphasis,
        code,
        strike,
        link,
        ..
    } = inline;
    let mut style = base;
    if *code {
        style = style.bg(theme.surface_alt).fg(theme.info);
    }
    if *strong {
        style = style.add_modifier(Modifier::BOLD);
    }
    if *emphasis {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if *strike {
        style = style.add_modifier(Modifier::CROSSED_OUT);
    }
    if link.is_some() {
        style = style.fg(theme.accent).add_modifier(Modifier::UNDERLINED);
    }
    style
}

fn render_table(
    aligns: &[pulldown_cmark::Alignment],
    head: &[Vec<Vec<Inline>>],
    rows: &[Vec<Vec<Inline>>],
    theme: &Theme,
) -> Vec<Line<'static>> {
    let mut all: Vec<&Vec<Vec<Inline>>> = head.iter().collect();
    all.extend(rows.iter());
    let columns = all.iter().map(|row| row.len()).max().unwrap_or(0);
    if columns == 0 {
        return Vec::new();
    }
    let mut widths = vec![0usize; columns];
    for row in &all {
        for (index, cell) in row.iter().enumerate() {
            let text = cell_plain(cell);
            widths[index] = widths[index].max(text.width());
        }
    }
    let mut lines = Vec::new();
    for (row_index, row) in all.iter().enumerate() {
        let mut spans = Vec::new();
        for (index, width) in widths.iter().enumerate().take(columns) {
            let text = row
                .get(index)
                .map(|cell| cell_plain(cell))
                .unwrap_or_default();
            let alignment = aligns
                .get(index)
                .copied()
                .unwrap_or(pulldown_cmark::Alignment::None);
            let padded = pad(&text, *width, alignment);
            let style = if row_index == 0 {
                Style::default().fg(theme.text).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.text)
            };
            if index > 0 {
                spans.push(Span::styled("│", theme.border_style()));
            }
            spans.push(Span::styled(padded, style));
        }
        lines.push(Line::from(spans));
        if row_index == 0 {
            lines.push(Line::from(Span::styled(
                widths
                    .iter()
                    .map(|width| "─".repeat(*width))
                    .collect::<Vec<_>>()
                    .join("┼"),
                theme.border_style(),
            )));
        }
    }
    lines
}

fn pad(text: &str, width: usize, alignment: pulldown_cmark::Alignment) -> String {
    let missing = width.saturating_sub(text.width());
    match alignment {
        pulldown_cmark::Alignment::Right => format!("{}{text}", " ".repeat(missing)),
        pulldown_cmark::Alignment::Center => {
            let left = missing / 2;
            format!("{}{text}{}", " ".repeat(left), " ".repeat(missing - left))
        }
        _ => format!("{text}{}", " ".repeat(missing)),
    }
}

fn cell_plain(cell: &[Inline]) -> String {
    cell.iter().map(Inline::plain).collect::<Vec<_>>().join(" ")
}

/// Elimina escapes de terminal y controles bidi del contenido no confiable.
pub fn sanitize(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\n' | '\t' => out.push(ch),
            '\r' => {}
            '\u{1b}' => {}
            c if (c as u32) < 0x20 => {}
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Theme, ThemePreference};

    fn theme() -> Theme {
        Theme::resolve(ThemePreference::Dark)
    }

    #[test]
    fn parses_headings_emphasis_and_lists() {
        let doc = parse("# Título\n\nTexto **fuerte** y *cursiva*.\n\n- uno\n- dos\n");
        let rendered = render(&doc, &theme(), 80);
        let text = rendered
            .lines
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("Título"));
        assert!(text.contains("fuerte"));
        assert!(text.contains("• uno"));
    }

    #[test]
    fn parses_tables_and_code() {
        let doc = parse("| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n");
        let rendered = render(&doc, &theme(), 40);
        let text = rendered
            .lines
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("a"));
        assert!(text.contains("1"));
        assert!(text.contains("rust"));
    }

    #[test]
    fn sanitizes_escapes_and_bidi() {
        let clean = sanitize("ok\u{1b}[31mrojo\u{202e}fin\r\n");
        assert_eq!(clean, "ok[31mrojofin\n");
    }

    #[test]
    fn wraps_long_paragraphs() {
        let doc = parse(&"palabra ".repeat(40));
        let rendered = render(&doc, &theme(), 30);
        assert!(rendered.lines.len() > 3);
        assert!(rendered.lines.iter().all(|line| line.width() <= 30));
    }
}
