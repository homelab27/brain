//! Render de la TUI.

use brain_core::KnowledgeItem;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Cell, Clear, List, ListItem, ListState, Paragraph, Row, Table,
        TableState, Wrap,
    },
};

use crate::app::{App, DetailTab, Focus, FormState, Overlay, Section, ToastKind};
use crate::theme::Theme;

pub fn render(app: &mut App, frame: &mut Frame) {
    let area = frame.area();
    let theme = app.theme.clone();
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.bg).fg(theme.text)),
        area,
    );
    if area.width < 40 || area.height < 10 {
        let message = Paragraph::new(vec![
            Line::from(Span::styled(
                "Terminal demasiado pequeña",
                theme.warning_style(),
            )),
            Line::from("Necesita al menos 40x10."),
        ])
        .alignment(Alignment::Center)
        .block(panel("Brain", true, &theme));
        frame.render_widget(message, area);
        return;
    }

    if app.section == Section::Search && app.search_input {
        render_search_prompt(app, frame, area, &theme);
        render_overlay(app, frame, area, &theme);
        return;
    }

    let chunks = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(2),
    ])
    .split(area);

    render_header(app, frame, chunks[0], &theme);

    if app.section == Section::Search {
        render_search(app, frame, chunks[1], &theme);
    } else {
        let sidebar_width = (area.width as f32 * 0.24).clamp(18.0, 32.0) as u16;
        let body = Layout::horizontal([Constraint::Length(sidebar_width), Constraint::Min(30)])
            .split(chunks[1]);
        render_sidebar(app, frame, body[0], &theme);
        render_main(app, frame, body[1], &theme);
    }
    render_footer(app, frame, chunks[2], &theme);
    render_overlay(app, frame, area, &theme);
}

const BRAIN_LOGO: &[&str] = &[
    "░████████                       ░██           ",
    "░██    ░██                                    ",
    "░██    ░██  ░██░████  ░██████   ░██░████████  ",
    "░████████   ░███           ░██  ░██░██    ░██ ",
    "░██     ░██ ░██       ░███████  ░██░██    ░██ ",
    "░██     ░██ ░██      ░██   ░██  ░██░██    ░██ ",
    "░█████████  ░██       ░█████░██ ░██░██    ░██ ",
];

fn render_search_prompt(app: &App, frame: &mut Frame, area: Rect, theme: &Theme) {
    let logo_width = BRAIN_LOGO
        .iter()
        .map(|line| line.trim_end().chars().count())
        .max()
        .unwrap_or(0);
    let horizontal = Layout::horizontal([
        Constraint::Percentage(10),
        Constraint::Min(44),
        Constraint::Percentage(10),
    ])
    .split(area);
    let box_width = horizontal[1].width as usize;
    let show_logo = box_width >= logo_width + 2 && area.height >= 22;

    let content_height = 7 + if show_logo { 8 } else { 0 };
    let vertical = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(content_height),
        Constraint::Fill(1),
    ])
    .split(area);
    let horizontal = Layout::horizontal([
        Constraint::Percentage(10),
        Constraint::Min(44),
        Constraint::Percentage(10),
    ])
    .split(vertical[1]);
    let box_area = horizontal[1];

    let mut constraints = Vec::new();
    if show_logo {
        constraints.push(Constraint::Length(8));
    }
    constraints.extend([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Length(1),
    ]);
    let chunks = Layout::vertical(constraints).split(box_area);
    let mut index = 0;

    if show_logo {
        let mut lines = BRAIN_LOGO
            .iter()
            .map(|line| {
                let trimmed = line.trim_end();
                let padded = format!("{trimmed:<logo_width$}");
                Line::from(Span::styled(
                    padded,
                    theme.accent_style().add_modifier(Modifier::BOLD),
                ))
            })
            .collect::<Vec<_>>();
        lines.push(Line::default());
        let logo = Paragraph::new(lines).alignment(Alignment::Center);
        frame.render_widget(logo, chunks[index]);
        index += 1;
    }

    let title = Paragraph::new(Line::from(vec![
        Span::styled(
            format!("v{}", app.app_version),
            Style::default().fg(theme.muted),
        ),
        Span::styled("  ·  ", theme.border_style()),
        Span::styled(
            format!("schema {}", app.schema_version),
            Style::default().fg(theme.faint),
        ),
    ]))
    .alignment(Alignment::Center);
    frame.render_widget(title, chunks[index]);
    index += 1;

    let brain = app.active_brain.as_deref().unwrap_or("sin brain");
    let subtitle = if app.brains.is_empty() {
        "No hay brains. Crea uno con: brain create <nombre>".to_string()
    } else {
        format!("Busca en {brain}  ·  {} items", app.items.len())
    };
    let subtitle = Paragraph::new(Span::styled(
        subtitle,
        if app.brains.is_empty() {
            theme.warning_style()
        } else {
            theme.muted_style()
        },
    ))
    .alignment(Alignment::Center);
    frame.render_widget(subtitle, chunks[index]);
    index += 1;

    let empty = app.search_query.is_empty();
    let text = if empty {
        Line::from(Span::styled(
            "  Busca conocimiento, decisiones, memoria…",
            theme.faint_style(),
        ))
    } else {
        Line::from(Span::styled(
            format!("  {}", app.search_query),
            theme.text_style(),
        ))
    };
    let input_area = chunks[index];
    let input = Paragraph::new(text).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme.accent))
            .title(Span::styled(" Buscar ", theme.accent_style())),
    );
    frame.render_widget(input, input_area);
    let cursor_x = input_area.x + 2 + app.search_query.chars().count() as u16;
    let cursor_x = cursor_x.min(input_area.x + input_area.width.saturating_sub(2));
    frame.set_cursor_position((cursor_x, input_area.y + 1));
    index += 1;

    let filter = Paragraph::new(Line::from(vec![
        Span::styled("filtros  ", theme.faint_style()),
        Span::styled(app.filter.summary(), theme.muted_style()),
    ]))
    .alignment(Alignment::Center);
    frame.render_widget(filter, chunks[index]);
    index += 1;

    let hints = Paragraph::new(Line::from(vec![
        key_span("Enter", theme),
        label_span(" buscar   ", theme),
        key_span("Esc", theme),
        label_span(" salir   ", theme),
        key_span("Ctrl+K", theme),
        label_span(" comandos", theme),
    ]))
    .alignment(Alignment::Center);
    frame.render_widget(hints, chunks[index]);
}

fn key_span(text: &'static str, theme: &Theme) -> Span<'static> {
    Span::styled(
        format!(" {text} "),
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )
}

fn label_span(text: &'static str, theme: &Theme) -> Span<'static> {
    Span::styled(text, theme.faint_style())
}

fn render_header(app: &App, frame: &mut Frame, area: Rect, theme: &Theme) {
    let brain = app.active_brain.as_deref().unwrap_or("sin brain");
    let db = app.db_path.as_deref().unwrap_or("—");
    let mut line1 = vec![
        Span::styled("Brain", theme.accent_style()),
        Span::styled(
            format!("  v{}  ", app.app_version),
            Style::default().fg(theme.muted).bg(theme.surface_alt),
        ),
        Span::styled(
            format!("schema {}  ", app.schema_version),
            Style::default().fg(theme.faint),
        ),
        Span::styled(
            brain.to_string(),
            theme.text_style().add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ·  ", theme.border_style()),
        Span::styled(
            format!(
                "db {}",
                if app.db_path.is_some() {
                    "conectada"
                } else {
                    "en memoria"
                }
            ),
            if app.db_path.is_some() {
                theme.success_style()
            } else {
                theme.warning_style()
            },
        ),
    ];
    if app.read_only {
        line1.push(Span::styled(
            "  SOLO LECTURA  ",
            Style::default().fg(theme.warning).bg(theme.surface_alt),
        ));
    }

    let tabs = Section::ALL
        .iter()
        .enumerate()
        .flat_map(|(index, section)| {
            let active = *section == app.section;
            let style = if active {
                Style::default()
                    .fg(if theme.dark { theme.bg } else { theme.text })
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.muted)
            };
            [
                Span::styled(format!(" {} {} ", index + 1, section.label()), style),
                Span::raw(" "),
            ]
        })
        .collect::<Vec<_>>();

    let line3 = Line::from(vec![
        Span::styled("filtros  ", theme.faint_style()),
        Span::styled(app.filter.summary(), theme.muted_style()),
        Span::styled("   items  ", theme.faint_style()),
        Span::styled(
            app.items.len().to_string(),
            theme.text_style().add_modifier(Modifier::BOLD),
        ),
        Span::styled("   ", theme.border_style()),
        Span::styled(db, theme.faint_style()),
    ]);

    let paragraph = Paragraph::new(vec![Line::from(line1), Line::from(tabs), line3])
        .style(Style::default().bg(theme.surface).fg(theme.text));
    frame.render_widget(paragraph, area);
}

fn render_sidebar(app: &mut App, frame: &mut Frame, area: Rect, theme: &Theme) {
    let focused = app.focus == Focus::Sidebar;
    let mut items = Vec::new();
    for brain in &app.brains {
        items.push(ListItem::new(vec![
            Line::from(vec![Span::styled(
                brain.name.clone(),
                theme.text_style().add_modifier(Modifier::BOLD),
            )]),
            Line::from(vec![
                Span::styled(format!("{}  ", brain.slug), theme.muted_style()),
                Span::styled(brain.kind.as_str(), theme.faint_style()),
            ]),
        ]));
    }
    let title = format!("Brains · {}", app.brains.len());
    let list = List::new(items)
        .block(panel(&title, focused, theme))
        .highlight_style(theme.selected_style())
        .highlight_symbol("▍ ");
    let mut state = ListState::default();
    if !app.brains.is_empty() {
        state.select(Some(app.brain_index.min(app.brains.len() - 1)));
    }
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_main(app: &mut App, frame: &mut Frame, area: Rect, theme: &Theme) {
    match app.section {
        Section::Items => render_items(app, frame, area, theme),
        Section::Search => render_search(app, frame, area, theme),
        Section::Sessions => render_sessions(app, frame, area, theme),
        Section::Health => render_health(app, frame, area, theme),
    }
}

fn render_items(app: &mut App, frame: &mut Frame, area: Rect, theme: &Theme) {
    if app.items.is_empty() {
        empty_state(
            app,
            frame,
            area,
            "Sin items",
            "c captura una memoria · F cambia el filtro · A muestra archivados",
            theme,
        );
        return;
    }
    let list_width = if area.width >= 100 {
        (area.width as f32 * 0.42) as u16
    } else {
        (area.width as f32 * 0.48) as u16
    };
    let chunks =
        Layout::horizontal([Constraint::Length(list_width), Constraint::Min(30)]).split(area);
    let focused = app.focus == Focus::List;
    let title = format!("Conocimiento · {}", app.items.len());
    let items = app
        .items
        .iter()
        .map(|item| item_list_item(item, theme))
        .collect::<Vec<_>>();
    let list = List::new(items)
        .block(panel(&title, focused, theme))
        .highlight_style(theme.selected_style())
        .highlight_symbol("▍ ");
    let mut state = ListState::default();
    state.select(Some(app.item_index.min(app.items.len().saturating_sub(1))));
    frame.render_stateful_widget(list, chunks[0], &mut state);
    render_detail(app, frame, chunks[1], theme);
}

fn item_list_item(item: &KnowledgeItem, theme: &Theme) -> ListItem<'static> {
    let badges = vec![
        Span::styled(
            format!(" {} ", item.kind.as_str()),
            theme.kind_style(item.kind),
        ),
        Span::raw(" "),
        Span::styled(
            format!(" {} ", item.status.as_str()),
            theme.status_style(item.status),
        ),
        Span::raw(" "),
        Span::styled(format!("r{}", item.revision), theme.muted_style()),
    ];
    ListItem::new(vec![
        Line::from(
            vec![
                Span::styled(
                    item.title.clone(),
                    theme.text_style().add_modifier(Modifier::BOLD),
                ),
                Span::raw("  "),
            ]
            .into_iter()
            .chain(badges)
            .collect::<Vec<_>>(),
        ),
        Line::from(vec![
            Span::styled(item.slug.clone(), theme.faint_style()),
            Span::raw("  "),
            Span::styled(
                item.tags
                    .iter()
                    .map(|tag| format!("#{tag}"))
                    .collect::<Vec<_>>()
                    .join(" "),
                theme.info_style(),
            ),
        ]),
    ])
}

fn render_detail(app: &mut App, frame: &mut Frame, area: Rect, theme: &Theme) {
    let focused = app.focus == Focus::Detail;
    let block = panel("Detalle", focused, theme);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(detail) = app.detail.as_mut() else {
        frame.render_widget(
            Paragraph::new("Selecciona un item para ver su contenido").style(theme.muted_style()),
            inner,
        );
        return;
    };
    let inner_width = inner.width.saturating_sub(1) as usize;
    let mut header = Vec::new();
    header.push(Line::from(Span::styled(
        detail.item.title.clone(),
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )));
    header.push(Line::from(vec![
        Span::styled(
            detail.item.kind.as_str(),
            theme.kind_style(detail.item.kind),
        ),
        Span::styled(" · ", theme.border_style()),
        Span::styled(
            detail.item.status.as_str(),
            theme.status_style(detail.item.status),
        ),
        Span::styled(" · ", theme.border_style()),
        Span::styled(format!("r{}", detail.item.revision), theme.muted_style()),
        Span::styled(" · ", theme.border_style()),
        Span::styled(detail.item.slug.clone(), theme.faint_style()),
    ]));
    if !detail.item.tags.is_empty() {
        header.push(Line::from(
            detail
                .item
                .tags
                .iter()
                .map(|tag| Span::styled(format!(" #{tag} "), theme.info_style()))
                .collect::<Vec<_>>(),
        ));
    }
    if !detail.item.summary.is_empty() {
        header.push(Line::from(Span::styled(
            detail.item.summary.clone(),
            Style::default().bg(theme.surface_alt),
        )));
    }
    header.push(Line::default());
    header.push(Line::from(
        DetailTab::ALL
            .iter()
            .flat_map(|tab| {
                let active = *tab == detail.tab;
                [
                    Span::styled(
                        format!(" {} ", tab.label()),
                        if active {
                            Style::default()
                                .fg(theme.accent)
                                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
                        } else {
                            theme.muted_style()
                        },
                    ),
                    Span::raw(" "),
                ]
            })
            .collect::<Vec<_>>(),
    ));
    header.push(Line::from(Span::styled(
        "─".repeat(inner_width.min(60)),
        theme.border_style(),
    )));

    let mut content = Vec::new();
    match detail.tab {
        DetailTab::Content => {
            let rendered = detail.rendered(inner_width, theme);
            content.extend(rendered.lines.iter().cloned());
        }
        DetailTab::Relations => {
            if detail.relations.is_empty() {
                content.push(Line::from(Span::styled(
                    "Sin relaciones registradas",
                    theme.muted_style(),
                )));
            }
            for relation in &detail.relations {
                content.push(Line::from(vec![
                    Span::styled(relation.relation_type.as_str(), theme.info_style()),
                    Span::raw("  "),
                    Span::styled(
                        format!(
                            "{} → {}  · conf {:.2}",
                            relation.source_id, relation.target_id, relation.confidence
                        ),
                        theme.text_style(),
                    ),
                ]));
            }
        }
        DetailTab::Revisions => {
            if detail.revisions.is_empty() {
                content.push(Line::from(Span::styled(
                    "Sin revisiones",
                    theme.muted_style(),
                )));
            }
            for revision in &detail.revisions {
                content.push(Line::from(format!(
                    "r{}  {}  {}",
                    revision.revision, revision.created_at, revision.title
                )));
            }
        }
        DetailTab::Metadata => {
            content.push(Line::from(format!("id: {}", detail.item.id)));
            content.push(Line::from(format!("tipo: {}", detail.item.kind)));
            content.push(Line::from(format!("estado: {}", detail.item.status)));
            content.push(Line::from(format!("prioridad: {}", detail.item.priority)));
            content.push(Line::from(format!(
                "autor: {}",
                detail.item.author.as_deref().unwrap_or("—")
            )));
            content.push(Line::from(format!("creado: {}", detail.item.created_at)));
            content.push(Line::from(format!(
                "actualizado: {}",
                detail.item.updated_at
            )));
            if let Some(card_type) = &detail.item.card_type {
                content.push(Line::from(format!("card_type: {card_type}")));
            }
        }
    }

    let header_height = (header.len() as u16).min(inner.height);
    let chunks =
        Layout::vertical([Constraint::Length(header_height), Constraint::Min(1)]).split(inner);
    frame.render_widget(Paragraph::new(header), chunks[0]);

    let scroll = detail.scroll_y.min(content.len().saturating_sub(1) as u16);
    detail.scroll_y = scroll;
    frame.render_widget(
        Paragraph::new(content)
            .wrap(Wrap { trim: false })
            .scroll((scroll, detail.scroll_x)),
        chunks[1],
    );
}

fn render_search(app: &mut App, frame: &mut Frame, area: Rect, theme: &Theme) {
    let focused = app.focus == Focus::List;
    if app.search_results.is_empty() {
        let lines = vec![
            Line::from(Span::styled(
                format!("Sin resultados para «{}»", app.search_query.trim()),
                theme.text_style().add_modifier(Modifier::BOLD),
            )),
            Line::default(),
            Line::from(Span::styled(
                "Esc edita la consulta · n nueva búsqueda · F filtra por tipo · A archivados",
                theme.muted_style(),
            )),
        ];
        frame.render_widget(
            Paragraph::new(lines)
                .alignment(Alignment::Center)
                .block(panel("Resultados", focused, theme)),
            area,
        );
        return;
    }

    let rows = app
        .search_results
        .iter()
        .map(|hit| {
            Row::new(vec![
                Cell::from(format!("{:.2}", hit.score)).style(theme.muted_style()),
                Cell::from(hit.kind.as_str()).style(theme.kind_style(hit.kind)),
                Cell::from(hit.title.clone())
                    .style(theme.text_style().add_modifier(Modifier::BOLD)),
                Cell::from(hit.snippet.clone()).style(theme.faint_style()),
            ])
        })
        .collect::<Vec<_>>();
    let header = Row::new(vec!["Score", "Tipo", "Título", "Fragmento"]).style(
        Style::default()
            .fg(theme.muted)
            .add_modifier(Modifier::BOLD),
    );
    let title = format!(
        "Resultados · {} · {} · {}",
        app.search_query.trim(),
        app.search_results.len(),
        app.filter.summary()
    );
    let table = Table::new(
        rows,
        [
            Constraint::Length(7),
            Constraint::Length(12),
            Constraint::Fill(2),
            Constraint::Fill(3),
        ],
    )
    .header(header)
    .block(panel(&title, focused, theme))
    .row_highlight_style(theme.selected_style())
    .highlight_symbol("▍ ")
    .column_spacing(1);
    let mut state = TableState::default();
    state.select(Some(
        app.search_index
            .min(app.search_results.len().saturating_sub(1)),
    ));
    frame.render_stateful_widget(table, area, &mut state);

    let selected_id = app
        .search_results
        .get(app.search_index)
        .map(|hit| hit.id.clone());
    let matches_selection = match (&selected_id, &app.detail) {
        (Some(id), Some(detail)) => detail.item.id == *id,
        _ => false,
    };
    if app.focus == Focus::Detail && matches_selection {
        let popup_area = centered(area, 88, 86);
        frame.render_widget(Clear, popup_area);
        render_detail(app, frame, popup_area, theme);
    }
}

fn centered(area: Rect, percent_x: u16, percent_y: u16) -> Rect {
    let vertical = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(area);
    let horizontal = Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(vertical[1]);
    horizontal[1]
}

fn render_sessions(app: &mut App, frame: &mut Frame, area: Rect, theme: &Theme) {
    if app.sessions.is_empty() {
        empty_state(
            app,
            frame,
            area,
            "Sin sesiones",
            "Las sesiones se crean desde el CLI o los agentes",
            theme,
        );
        return;
    }
    let chunks = Layout::horizontal([Constraint::Percentage(45), Constraint::Min(30)]).split(area);
    let items = app
        .sessions
        .iter()
        .map(|session| {
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(
                        session.goal.clone(),
                        Style::default().add_modifier(Modifier::BOLD),
                    ),
                    Span::raw("  "),
                    Span::styled(session.status.as_str().to_string(), Style::default()),
                ]),
                Line::from(Span::styled(
                    format!(
                        "{} · {}",
                        session.started_at,
                        session.agent.as_deref().unwrap_or("—")
                    ),
                    Style::default(),
                )),
            ])
        })
        .collect::<Vec<_>>();
    let list = List::new(items)
        .block(panel(
            &format!("Sesiones · {}", app.sessions.len()),
            app.focus == Focus::List,
            theme,
        ))
        .highlight_style(theme.selected_style())
        .highlight_symbol("▍ ");
    let mut state = ListState::default();
    state.select(Some(app.session_index.min(app.sessions.len() - 1)));
    frame.render_stateful_widget(list, chunks[0], &mut state);

    let focused = app.focus == Focus::Detail;
    let mut lines = Vec::new();
    if let Some(detail) = app.session_detail.as_ref() {
        lines.push(Line::from(Span::styled(
            detail.session.goal.clone(),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(format!(
            "{} · inicio {} · cierre {}",
            detail.session.status,
            detail.session.started_at,
            detail.session.closed_at.as_deref().unwrap_or("—")
        )));
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            "Eventos",
            theme.muted_style().add_modifier(Modifier::BOLD),
        )));
        for event in &detail.events {
            lines.push(Line::from(format!(
                "#{} {}  {}",
                event.seq, event.kind, event.created_at
            )));
        }
        if !detail.summaries.is_empty() {
            lines.push(Line::default());
            lines.push(Line::from(Span::styled(
                "Resumen",
                theme.muted_style().add_modifier(Modifier::BOLD),
            )));
            for summary in &detail.summaries {
                lines.push(Line::from(format!("Objetivo: {}", summary.goal)));
                lines.push(Line::from(format!("Hecho: {}", summary.done.join("; "))));
                lines.push(Line::from(format!(
                    "Pendiente: {}",
                    summary.pending.join("; ")
                )));
                lines.push(Line::from(format!("Notas: {}", summary.notes)));
            }
        }
    } else {
        lines.push(Line::from(Span::styled(
            "Pulsa Enter para abrir una sesión",
            theme.muted_style(),
        )));
    }
    let scroll = app
        .session_detail
        .as_ref()
        .map(|detail| detail.scroll)
        .unwrap_or(0);
    frame.render_widget(
        Paragraph::new(lines)
            .block(panel("Sesión", focused, theme))
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        chunks[1],
    );
}

fn render_health(app: &App, frame: &mut Frame, area: Rect, theme: &Theme) {
    let mut lines = Vec::new();
    if let Some(report) = &app.health {
        let status_style = if report.status == "ok" || report.status == "healthy" {
            theme.success_style()
        } else {
            theme.warning_style()
        };
        lines.push(Line::from(vec![
            Span::styled("Estado  ", theme.muted_style()),
            Span::styled(
                report.status.clone(),
                status_style.add_modifier(Modifier::BOLD),
            ),
        ]));
        lines.push(Line::from(format!(
            "Inicio {} · fin {}",
            report.started_at,
            report.finished_at.as_deref().unwrap_or("—")
        )));
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            "Hallazgos",
            theme.muted_style().add_modifier(Modifier::BOLD),
        )));
        if report.findings.is_empty() {
            lines.push(Line::from(Span::styled(
                "Sin hallazgos",
                theme.success_style(),
            )));
        }
        for finding in &report.findings {
            lines.push(Line::from(vec![
                Span::styled(format!("{}  ", finding.severity), theme.warning_style()),
                Span::styled(finding.message.clone(), theme.text_style()),
            ]));
        }
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            "Estadísticas",
            theme.muted_style().add_modifier(Modifier::BOLD),
        )));
        for line in serde_json::to_string_pretty(&report.stats)
            .unwrap_or_else(|_| "{}".into())
            .lines()
            .take(30)
        {
            lines.push(Line::from(Span::styled(
                line.to_string(),
                theme.faint_style(),
            )));
        }
    } else {
        lines.push(Line::from(Span::styled(
            "Sin informe. Pulsa D para ejecutar doctor.",
            theme.muted_style(),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .block(panel("Salud", app.focus == Focus::Detail, theme))
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn render_footer(app: &App, frame: &mut Frame, area: Rect, theme: &Theme) {
    let toast_style = match app.toast.1 {
        ToastKind::Info => theme.info_style(),
        ToastKind::Success => theme.success_style(),
        ToastKind::Warning => theme.warning_style(),
        ToastKind::Error => theme.error_style(),
    };
    let busy = if app.busy { "  ·  trabajando…" } else { "" };
    let status = Line::from(vec![
        Span::styled(app.toast.0.clone(), toast_style),
        Span::styled(busy, theme.faint_style()),
        Span::styled(
            if app.read_only {
                "  ·  SOLO LECTURA"
            } else {
                ""
            },
            theme.warning_style(),
        ),
    ]);
    let hints = match (app.section, app.focus) {
        (_, Focus::Sidebar) => "↑↓ brain · Enter abrir · Tab foco · ? ayuda · q salir",
        (Section::Items, Focus::Detail) => {
            "j/k scroll · h/l horizontal · [/] pestaña · e editar · Esc lista · ? ayuda"
        }
        (Section::Items, _) => {
            "j/k mover · Enter detalle · c capturar · e editar · T tags · a archivar · / buscar · t tema"
        }
        (Section::Search, _) if app.search_input => {
            "escribe · Enter buscar · Esc salir · F filtro · A archivados"
        }
        (Section::Search, _) => "j/k mover · Enter abrir · / o Esc editar · n nueva · q salir",
        (Section::Sessions, _) => "j/k mover · Enter abrir · R recargar · 1 conocimiento",
        (Section::Health, _) => "D ejecutar doctor · R recargar · 1 conocimiento",
    };
    frame.render_widget(
        Paragraph::new(vec![
            status,
            Line::from(Span::styled(hints, theme.faint_style())),
        ])
        .style(Style::default().bg(theme.surface)),
        area,
    );
}

fn render_overlay(app: &mut App, frame: &mut Frame, area: Rect, theme: &Theme) {
    match app.overlay.clone() {
        Overlay::None => {}
        Overlay::Help => {
            let lines = help_lines(theme);
            popup(frame, area, 70, 70, "Ayuda y atajos", theme, lines);
        }
        Overlay::Palette(palette) => {
            let entries = app.palette_entries(&palette.query);
            let mut lines = vec![Line::from(vec![
                Span::styled("  > ", theme.accent_style()),
                Span::styled(palette.query.clone(), theme.text_style()),
                Span::styled("▏", theme.accent_style()),
            ])];
            lines.push(Line::default());
            for (index, spec) in entries.iter().take(14).enumerate() {
                let selected = index == palette.index;
                let style = if selected {
                    theme.selected_style()
                } else {
                    theme.text_style()
                };
                lines.push(Line::from(vec![
                    Span::styled(format!(" {:<34}", spec.label), style),
                    Span::styled(
                        format!("{:<10}", spec.keys),
                        if selected { style } else { theme.muted_style() },
                    ),
                    Span::styled(
                        spec.category,
                        if selected { style } else { theme.faint_style() },
                    ),
                ]));
            }
            popup(frame, area, 70, 60, "Paleta de comandos", theme, lines);
        }
        Overlay::Confirm(confirm) => {
            let lines = vec![
                Line::from(Span::styled(
                    format!("Vas a archivar «{}»", confirm.title),
                    theme.text_style(),
                )),
                Line::default(),
                Line::from(Span::styled(
                    "El item dejará de aparecer en las listas activas.",
                    theme.muted_style(),
                )),
                Line::default(),
                Line::from(vec![
                    Span::styled(" y ", theme.success_style()),
                    Span::styled("confirmar    ", theme.muted_style()),
                    Span::styled(" n ", theme.error_style()),
                    Span::styled("cancelar", theme.muted_style()),
                ]),
            ];
            popup(frame, area, 56, 36, "Confirmar archivado", theme, lines);
        }
        Overlay::Form(form) => render_form(app, frame, area, theme, &form),
        Overlay::Error(error) => {
            let lines = vec![
                Line::from(Span::styled(error, theme.error_style())),
                Line::default(),
                Line::from(Span::styled(
                    "Pulsa cualquier tecla para cerrar",
                    theme.muted_style(),
                )),
            ];
            popup(frame, area, 60, 30, "Error", theme, lines);
        }
    }
}

fn render_form(app: &App, frame: &mut Frame, area: Rect, theme: &Theme, form: &FormState) {
    let mut lines = Vec::new();
    for (index, field) in form.fields.iter().enumerate() {
        let current = index == form.focus;
        let label_style = if current {
            theme.accent_style()
        } else {
            theme.muted_style()
        };
        lines.push(Line::from(Span::styled(
            format!("{}{}", if current { "▸ " } else { "  " }, field.label),
            label_style,
        )));
        let value_lines = field.value.lines().take(10).collect::<Vec<_>>();
        if value_lines.is_empty() {
            lines.push(Line::from(Span::styled("  ", theme.faint_style())));
        } else {
            for line in value_lines {
                lines.push(Line::from(Span::styled(
                    format!("  {line}"),
                    theme.text_style(),
                )));
            }
        }
    }
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        "Tab campo · Ctrl+T tipo · Ctrl+S guardar · Esc cancelar",
        theme.faint_style(),
    )));
    let title = form.title();
    let _ = app;
    popup(frame, area, 80, 80, &title, theme, lines);
}

fn help_lines(theme: &Theme) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for spec in crate::keymap::ACTIONS {
        lines.push(Line::from(vec![
            Span::styled(format!("  {:<12}", spec.keys), theme.accent_style()),
            Span::styled(format!("{:<38}", spec.label), theme.text_style()),
            Span::styled(spec.category, theme.faint_style()),
        ]));
    }
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        "Esc o ? cierra esta ayuda",
        theme.muted_style(),
    )));
    lines
}

fn popup(
    frame: &mut Frame,
    area: Rect,
    percent_x: u16,
    percent_y: u16,
    title: &str,
    theme: &Theme,
    lines: Vec<Line<'static>>,
) {
    let vertical = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(area);
    let horizontal = Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(vertical[1]);
    let popup_area = horizontal[1];
    frame.render_widget(Clear, popup_area);
    frame.render_widget(
        Paragraph::new(lines)
            .block(panel(title, true, theme))
            .wrap(Wrap { trim: false }),
        popup_area,
    );
}

fn empty_state(_app: &App, frame: &mut Frame, area: Rect, title: &str, hint: &str, theme: &Theme) {
    let lines = vec![
        Line::from(Span::styled(
            title,
            theme.text_style().add_modifier(Modifier::BOLD),
        )),
        Line::default(),
        Line::from(Span::styled(hint, theme.muted_style())),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .block(panel("Brain", true, theme)),
        area,
    );
}

fn panel(title: &str, focused: bool, theme: &Theme) -> Block<'static> {
    let border_style = if focused {
        Style::default().fg(theme.accent)
    } else {
        theme.border_style()
    };
    Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(Span::styled(
            format!(" {title} "),
            if focused {
                theme.accent_style()
            } else {
                theme.muted_style()
            },
        ))
        .style(Style::default().bg(theme.surface).fg(theme.text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Overlay};
    use crate::event::{AppEvent, Cmd};
    use crate::theme::{Theme, ThemePreference};
    use ratatui::{Terminal, backend::TestBackend};
    use std::sync::mpsc::channel;

    fn app() -> App {
        let (cmd_tx, _cmd_rx) = channel::<Cmd>();
        let (_event_tx, event_rx) = channel::<AppEvent>();
        App::new(
            cmd_tx,
            event_rx,
            Theme::resolve(ThemePreference::Dark),
            false,
            None,
        )
    }

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn renders_version_schema_and_sections() {
        let mut app = app();
        app.section = Section::Items;
        app.search_input = false;
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal.draw(|frame| render(&mut app, frame)).unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
        assert!(text.contains("schema"));
        assert!(text.contains("Conocimiento"));
        assert!(text.contains("Buscar"));
        assert!(text.contains("Salud"));
    }

    #[test]
    fn renders_search_prompt_first() {
        let mut app = app();
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|frame| render(&mut app, frame)).unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains("Busca conocimiento"));
        assert!(text.contains("████"));
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
        assert!(text.contains("Enter"));
    }

    #[test]
    fn renders_small_terminal_without_panic() {
        let mut app = app();
        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
        terminal.draw(|frame| render(&mut app, frame)).unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn overlays_render_on_top() {
        let mut app = app();
        app.overlay = Overlay::Help;
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|frame| render(&mut app, frame)).unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains("Ayuda y atajos"));
        assert!(text.contains("Paleta de comandos"));
    }
}
