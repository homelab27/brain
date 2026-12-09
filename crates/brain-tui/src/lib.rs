//! TUI de Brain basada en Ratatui.

use anyhow::Result;
use brain_core::{Brain, KnowledgeItem, Session};
use brain_storage::{SearchHit, SearchOptions, Storage};
use ratatui::{
    Frame,
    crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind},
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Brains,
    Items,
    Detail,
    Search,
    Sessions,
}

pub struct App {
    storage: Storage,
    pub brains: Vec<Brain>,
    pub brain_index: usize,
    pub items: Vec<KnowledgeItem>,
    pub item_index: usize,
    pub view: View,
    pub detail: Option<KnowledgeItem>,
    pub query: String,
    pub search_results: Vec<SearchHit>,
    pub search_index: usize,
    pub search_input: bool,
    pub sessions: Vec<Session>,
    pub status: String,
    pub should_quit: bool,
}

impl App {
    pub fn new(storage: Storage, default_brain: Option<&str>) -> Result<Self> {
        let brains = storage.list_brains(true)?;
        let mut app = Self {
            storage,
            brains,
            brain_index: 0,
            items: Vec::new(),
            item_index: 0,
            view: View::Brains,
            detail: None,
            query: String::new(),
            search_results: Vec::new(),
            search_index: 0,
            search_input: false,
            sessions: Vec::new(),
            status: "selecciona un brain".into(),
            should_quit: false,
        };
        if app.brains.is_empty() {
            app.status = "no hay brains; crea uno con: brain create <nombre>".into();
            return Ok(app);
        }
        if let Some(key) = default_brain {
            match app
                .brains
                .iter()
                .position(|brain| brain.slug == key || brain.id == key)
            {
                Some(index) => {
                    app.brain_index = index;
                    app.view = View::Items;
                    app.load_items()?;
                }
                None => app.status = format!("brain '{key}' no encontrado"),
            }
        }
        Ok(app)
    }

    pub fn selected_brain(&self) -> Option<&Brain> {
        self.brains.get(self.brain_index)
    }

    fn brain_key(&self) -> Option<String> {
        self.selected_brain().map(|brain| brain.slug.clone())
    }

    pub fn load_items(&mut self) -> Result<()> {
        if let Some(key) = self.brain_key() {
            self.items = self.storage.list_items(&key, None, None, true, 200)?;
            self.item_index = self.item_index.min(self.items.len().saturating_sub(1));
            self.status = format!("{} items", self.items.len());
        } else {
            self.items.clear();
        }
        Ok(())
    }

    pub fn run_search(&mut self) -> Result<()> {
        let Some(key) = self.brain_key() else {
            self.status = "sin brain seleccionado".into();
            return Ok(());
        };
        self.search_results = self.storage.search_items(
            &key,
            &self.query,
            SearchOptions {
                limit: 50,
                ..SearchOptions::default()
            },
        )?;
        self.search_index = 0;
        self.view = View::Search;
        self.status = format!("{} resultados", self.search_results.len());
        Ok(())
    }

    pub fn load_sessions(&mut self) -> Result<()> {
        let Some(key) = self.brain_key() else {
            return Ok(());
        };
        self.sessions = self.storage.list_sessions(&key, None, 50)?;
        self.view = View::Sessions;
        self.status = format!("{} sesiones", self.sessions.len());
        Ok(())
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        if self.search_input {
            match key.code {
                KeyCode::Esc => self.search_input = false,
                KeyCode::Enter => {
                    if self.query.trim().is_empty() {
                        self.status = "consulta vacía".into();
                    } else {
                        if let Err(error) = self.run_search() {
                            self.status = error.to_string();
                        }
                        self.search_input = false;
                    }
                }
                KeyCode::Backspace => {
                    self.query.pop();
                }
                KeyCode::Char(ch) => self.query.push(ch),
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc => match self.view {
                View::Brains => {}
                View::Items => {
                    self.view = View::Brains;
                    self.detail = None;
                    self.status = "selecciona un brain".into();
                }
                View::Detail | View::Search | View::Sessions => {
                    self.view = View::Items;
                    self.detail = None;
                }
            },
            KeyCode::Up | KeyCode::Char('k') => self.move_up(),
            KeyCode::Down | KeyCode::Char('j') => self.move_down(),
            KeyCode::Enter => {
                if let Err(error) = self.on_enter() {
                    self.status = error.to_string();
                }
            }
            KeyCode::Char('/') => {
                self.query.clear();
                self.search_input = true;
                self.status = "búsqueda: escribe y pulsa Enter".into();
            }
            KeyCode::Char('s') => {
                if let Err(error) = self.load_sessions() {
                    self.status = error.to_string();
                }
            }
            KeyCode::Char('r') => {
                if let Err(error) = self.load_items() {
                    self.status = error.to_string();
                }
            }
            _ => {}
        }
    }

    fn move_up(&mut self) {
        match self.view {
            View::Brains => self.brain_index = self.brain_index.saturating_sub(1),
            View::Search => self.search_index = self.search_index.saturating_sub(1),
            View::Items | View::Detail | View::Sessions => {
                self.item_index = self.item_index.saturating_sub(1);
            }
        }
    }

    fn move_down(&mut self) {
        match self.view {
            View::Brains => {
                if self.brain_index + 1 < self.brains.len() {
                    self.brain_index += 1;
                }
            }
            View::Search => {
                if self.search_index + 1 < self.search_results.len() {
                    self.search_index += 1;
                }
            }
            View::Items | View::Detail | View::Sessions => {
                if self.item_index + 1 < self.items.len() {
                    self.item_index += 1;
                }
            }
        }
    }

    fn on_enter(&mut self) -> Result<()> {
        match self.view {
            View::Brains => {
                self.view = View::Items;
                self.item_index = 0;
                self.load_items()?;
            }
            View::Items => {
                if let Some(item) = self.items.get(self.item_index).cloned() {
                    self.detail = Some(item);
                    self.view = View::Detail;
                }
            }
            View::Search => {
                if let (Some(hit), Some(brain)) =
                    (self.search_results.get(self.search_index), self.brain_key())
                {
                    self.detail = Some(self.storage.get_item(&brain, &hit.id)?);
                    self.view = View::Detail;
                }
            }
            View::Detail | View::Sessions => {
                self.view = View::Items;
                self.detail = None;
            }
        }
        Ok(())
    }

    pub fn render(&self, frame: &mut Frame) {
        let chunks = Layout::vertical([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(frame.area());

        let brain_name = self
            .selected_brain()
            .map(|brain| format!("{} ({})", brain.name, brain.slug))
            .unwrap_or_else(|| "sin brain".into());
        let header = Paragraph::new(Line::from(vec![
            Span::styled(
                "Brain",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("  {brain_name}  |  {:?}", self.view)),
        ]))
        .block(Block::default().borders(Borders::ALL));
        frame.render_widget(header, chunks[0]);

        let body = Layout::horizontal([Constraint::Percentage(28), Constraint::Percentage(72)])
            .split(chunks[1]);

        let brains: Vec<ListItem> = self
            .brains
            .iter()
            .map(|brain| ListItem::new(format!("{} [{}]", brain.name, brain.slug)))
            .collect();
        let mut brain_state = ListState::default();
        brain_state.select(Some(self.brain_index));
        let brain_list = List::new(brains)
            .block(Block::default().title("Brains").borders(Borders::ALL))
            .highlight_style(Style::default().bg(Color::DarkGray))
            .highlight_symbol("> ");
        frame.render_stateful_widget(brain_list, body[0], &mut brain_state);

        match self.view {
            View::Detail => self.render_detail(frame, body[1]),
            View::Search => self.render_search(frame, body[1]),
            View::Sessions => self.render_sessions(frame, body[1]),
            _ => self.render_items(frame, body[1]),
        }

        let help = if self.search_input {
            "Enter buscar · Esc cancelar"
        } else {
            "↑↓ mover · Enter abrir · / buscar · s sesiones · r recargar · Esc atrás · q salir"
        };
        let footer = Paragraph::new(Line::from(vec![
            Span::styled(&self.status, Style::default().fg(Color::Yellow)),
            Span::raw("  |  "),
            Span::raw(help),
        ]));
        frame.render_widget(footer, chunks[2]);
    }

    fn render_items(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        let items: Vec<ListItem> = self
            .items
            .iter()
            .map(|item| {
                ListItem::new(format!(
                    "{:<24} {:<32} {}",
                    item.slug,
                    item.title,
                    item.status.as_str()
                ))
            })
            .collect();
        let mut state = ListState::default();
        state.select(Some(self.item_index));
        let list = List::new(items)
            .block(Block::default().title("Conocimiento").borders(Borders::ALL))
            .highlight_style(Style::default().bg(Color::DarkGray))
            .highlight_symbol("> ");
        frame.render_stateful_widget(list, area, &mut state);
    }

    fn render_detail(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        let Some(item) = &self.detail else {
            return;
        };
        let mut lines = vec![
            Line::from(Span::styled(
                item.title.clone(),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(format!(
                "{} · {} · r{} · {}",
                item.kind, item.status, item.revision, item.slug
            )),
        ];
        if let Some(card_type) = &item.card_type {
            lines.push(Line::from(format!("card_type: {card_type}")));
        }
        if !item.tags.is_empty() {
            lines.push(Line::from(format!("tags: {}", item.tags.join(", "))));
        }
        if !item.summary.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(item.summary.clone()));
        }
        lines.push(Line::from(""));
        for line in item.content.lines() {
            lines.push(Line::from(line.to_string()));
        }
        let paragraph = Paragraph::new(lines)
            .block(Block::default().title("Detalle").borders(Borders::ALL))
            .wrap(Wrap { trim: false });
        frame.render_widget(paragraph, area);
    }

    fn render_search(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        if self.search_input {
            let paragraph = Paragraph::new(format!("Buscar: {}_", self.query))
                .block(Block::default().title("Búsqueda").borders(Borders::ALL));
            frame.render_widget(paragraph, area);
            return;
        }
        let items: Vec<ListItem> = self
            .search_results
            .iter()
            .map(|hit| {
                ListItem::new(vec![
                    Line::from(format!(
                        "{:.3}  {:<12} {:<24} {}",
                        hit.score,
                        hit.kind.as_str(),
                        hit.slug,
                        hit.title
                    )),
                    Line::from(format!("    {}", hit.snippet)),
                ])
            })
            .collect();
        let mut state = ListState::default();
        state.select(Some(self.search_index));
        let list = List::new(items)
            .block(Block::default().title("Resultados").borders(Borders::ALL))
            .highlight_style(Style::default().bg(Color::DarkGray))
            .highlight_symbol("> ");
        frame.render_stateful_widget(list, area, &mut state);
    }

    fn render_sessions(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        let items: Vec<ListItem> = self
            .sessions
            .iter()
            .map(|session| {
                ListItem::new(format!(
                    "{:<8} {:<24} {}",
                    session.status, session.started_at, session.goal
                ))
            })
            .collect();
        let list = List::new(items).block(Block::default().title("Sesiones").borders(Borders::ALL));
        frame.render_widget(list, area);
    }
}

pub fn run(storage: Storage, default_brain: Option<&str>) -> Result<()> {
    let mut terminal = ratatui::init();
    let result = (|| {
        let mut app = App::new(storage, default_brain)?;
        loop {
            terminal.draw(|frame| app.render(frame))?;
            if app.should_quit {
                return Ok(());
            }
            if let Event::Key(key) = event::read()? {
                app.on_key(key);
            }
        }
    })();
    ratatui::restore();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use brain_core::KnowledgeType;
    use brain_storage::{NewBrain, NewItem};
    use ratatui::crossterm::event::KeyModifiers;

    fn storage() -> Storage {
        let storage = Storage::open_in_memory().unwrap();
        storage.create_brain(NewBrain::new("Demo")).unwrap();
        storage
            .create_item(
                "demo",
                NewItem::new(KnowledgeType::Memory, "Memoria", "contenido BM25"),
            )
            .unwrap();
        storage
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn navigates_and_searches() {
        let mut app = App::new(storage(), Some("demo")).unwrap();
        assert_eq!(app.view, View::Items);
        assert_eq!(app.items.len(), 1);

        app.on_key(key(KeyCode::Char('/')));
        for ch in "BM25".chars() {
            app.on_key(key(KeyCode::Char(ch)));
        }
        app.on_key(key(KeyCode::Enter));
        assert_eq!(app.view, View::Search);
        assert_eq!(app.search_results.len(), 1);

        app.on_key(key(KeyCode::Enter));
        assert_eq!(app.view, View::Detail);
        assert!(app.detail.is_some());

        app.on_key(key(KeyCode::Char('q')));
        assert!(app.should_quit);
    }

    #[test]
    fn escape_returns_to_brain_list_and_allows_switching() {
        let storage = storage();
        storage.create_brain(NewBrain::new("Otro")).unwrap();
        storage
            .create_item(
                "otro",
                NewItem::new(KnowledgeType::Memory, "Otra memoria", "contenido"),
            )
            .unwrap();

        let mut app = App::new(storage, Some("demo")).unwrap();
        assert_eq!(app.view, View::Items);

        app.on_key(key(KeyCode::Esc));
        assert_eq!(app.view, View::Brains);

        let other = app
            .brains
            .iter()
            .position(|brain| brain.slug == "otro")
            .unwrap();
        while app.brain_index < other {
            app.on_key(key(KeyCode::Down));
        }
        app.on_key(key(KeyCode::Enter));
        assert_eq!(app.view, View::Items);
        assert_eq!(app.selected_brain().unwrap().slug, "otro");
        assert_eq!(app.items.len(), 1);
    }

    #[test]
    fn missing_default_brain_reports_status() {
        let app = App::new(storage(), Some("missing")).unwrap();
        assert_eq!(app.view, View::Brains);
        assert!(app.status.contains("no encontrado"));
    }
}
