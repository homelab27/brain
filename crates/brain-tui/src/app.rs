//! Estado y reducer de la TUI.

use std::sync::mpsc::{Receiver, Sender};

use brain_core::{
    Brain, DoctorReport, ItemStatus, KnowledgeItem, KnowledgeRelation, KnowledgeRevision,
    KnowledgeType, Session, SessionEvent, SessionSummary,
};
use brain_storage::{SearchHit, SearchOptions};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::event::{AppEvent, CaptureForm, CaptureKind, Cmd, EditPatch, ItemFilter};
use crate::keymap::{self, Action};
use crate::markdown::{self, MdDocument, RenderedDoc};
use crate::theme::{Theme, ThemePreference};
use crate::views;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Items,
    Search,
    Sessions,
    Health,
}

impl Section {
    pub const ALL: [Section; 4] = [Self::Items, Self::Search, Self::Sessions, Self::Health];

    pub fn label(self) -> &'static str {
        match self {
            Self::Items => "Conocimiento",
            Self::Search => "Buscar",
            Self::Sessions => "Sesiones",
            Self::Health => "Salud",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    List,
    Detail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Content,
    Relations,
    Revisions,
    Metadata,
}

impl DetailTab {
    pub const ALL: [DetailTab; 4] = [
        Self::Content,
        Self::Relations,
        Self::Revisions,
        Self::Metadata,
    ];

    pub fn next(self) -> Self {
        match self {
            Self::Content => Self::Relations,
            Self::Relations => Self::Revisions,
            Self::Revisions => Self::Metadata,
            Self::Metadata => Self::Content,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Content => Self::Metadata,
            Self::Relations => Self::Content,
            Self::Revisions => Self::Relations,
            Self::Metadata => Self::Revisions,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Content => "Contenido",
            Self::Relations => "Relaciones",
            Self::Revisions => "Revisiones",
            Self::Metadata => "Metadatos",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct DetailState {
    pub item: KnowledgeItem,
    pub document: MdDocument,
    pub rendered: Option<(usize, bool, RenderedDoc)>,
    pub tab: DetailTab,
    pub scroll_y: u16,
    pub scroll_x: u16,
    pub relations: Vec<KnowledgeRelation>,
    pub revisions: Vec<KnowledgeRevision>,
}

impl DetailState {
    fn new(item: KnowledgeItem) -> Self {
        let document = markdown::parse(&item.content);
        Self {
            item,
            document,
            rendered: None,
            tab: DetailTab::Content,
            scroll_y: 0,
            scroll_x: 0,
            relations: Vec::new(),
            revisions: Vec::new(),
        }
    }

    pub fn rendered(&mut self, width: usize, theme: &Theme) -> &RenderedDoc {
        let key = (width, theme.dark);
        let stale = match &self.rendered {
            Some((current_width, current_dark, _)) => {
                *current_width != key.0 || *current_dark != key.1
            }
            None => true,
        };
        if stale {
            self.rendered = Some((
                width,
                theme.dark,
                markdown::render(&self.document, theme, width),
            ));
        }
        &self.rendered.as_ref().expect("render recién calculado").2
    }
}

#[derive(Debug, Clone)]
pub struct SessionDetailState {
    pub session: Session,
    pub events: Vec<SessionEvent>,
    pub summaries: Vec<SessionSummary>,
    pub scroll: u16,
}

#[derive(Debug, Clone)]
pub struct PaletteState {
    pub query: String,
    pub index: usize,
}

#[derive(Debug, Clone)]
pub struct ConfirmState {
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub label: &'static str,
    pub value: String,
    pub cursor: usize,
    pub multiline: bool,
}

impl Field {
    fn new(label: &'static str, value: impl Into<String>, multiline: bool) -> Self {
        let value = value.into();
        let cursor = value.len();
        Self {
            label,
            value,
            cursor,
            multiline,
        }
    }

    fn insert(&mut self, ch: char) {
        self.value.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
    }

    fn backspace(&mut self) {
        if let Some((index, _)) = self.value[..self.cursor].char_indices().next_back() {
            self.value.remove(index);
            self.cursor = index;
        }
    }

    fn left(&mut self) {
        if let Some((index, _)) = self.value[..self.cursor].char_indices().next_back() {
            self.cursor = index;
        }
    }

    fn right(&mut self) {
        if let Some(ch) = self.value[self.cursor..].chars().next() {
            self.cursor += ch.len_utf8();
        }
    }

    fn home(&mut self) {
        self.cursor = self.value[..self.cursor]
            .rfind('\n')
            .map(|index| index + 1)
            .unwrap_or(0);
    }

    fn end(&mut self) {
        self.cursor = self.value[self.cursor..]
            .find('\n')
            .map(|index| self.cursor + index)
            .unwrap_or(self.value.len());
    }
}

#[derive(Debug, Clone)]
pub enum FormKind {
    Capture(CaptureKind),
    Edit,
    Tags,
}

#[derive(Debug, Clone)]
pub struct FormState {
    pub kind: FormKind,
    pub fields: Vec<Field>,
    pub focus: usize,
    pub error: Option<String>,
}

impl FormState {
    pub fn title(&self) -> String {
        match self.kind {
            FormKind::Capture(kind) => format!("Capturar · {}", kind.label()),
            FormKind::Edit => "Editar item".into(),
            FormKind::Tags => "Etiquetas".into(),
        }
    }

    fn current(&mut self) -> Option<&mut Field> {
        self.fields.get_mut(self.focus)
    }

    fn next(&mut self) {
        if !self.fields.is_empty() {
            self.focus = (self.focus + 1) % self.fields.len();
        }
    }

    fn prev(&mut self) {
        if !self.fields.is_empty() {
            self.focus = (self.focus + self.fields.len() - 1) % self.fields.len();
        }
    }

    fn value(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map(|field| field.value.as_str())
            .unwrap_or("")
    }
}

#[derive(Debug, Clone)]
pub enum Overlay {
    None,
    Help,
    Palette(PaletteState),
    Confirm(ConfirmState),
    Form(FormState),
    Error(String),
}

pub struct App {
    pub tx: Sender<Cmd>,
    pub rx: Receiver<AppEvent>,
    pub app_version: &'static str,
    pub schema_version: u32,
    pub db_path: Option<String>,
    pub theme: Theme,
    pub read_only: bool,
    pub brains: Vec<Brain>,
    pub brain_index: usize,
    pub active_brain: Option<String>,
    pub items: Vec<KnowledgeItem>,
    pub item_index: usize,
    pub section: Section,
    pub focus: Focus,
    pub overlay: Overlay,
    pub detail: Option<DetailState>,
    pub search_query: String,
    pub search_input: bool,
    pub search_results: Vec<SearchHit>,
    pub search_index: usize,
    pub filter: ItemFilter,
    pub sessions: Vec<Session>,
    pub session_index: usize,
    pub session_detail: Option<SessionDetailState>,
    pub health: Option<DoctorReport>,
    pub toast: (String, ToastKind),
    pub busy: bool,
    pub should_quit: bool,
    pub dirty: bool,
    pub include_archived: bool,
    items_generation: u64,
    search_generation: u64,
    detail_generation: u64,
    sessions_generation: u64,
    doctor_generation: u64,
}

impl App {
    pub fn new(
        tx: Sender<Cmd>,
        rx: Receiver<AppEvent>,
        theme: Theme,
        read_only: bool,
        default_brain: Option<String>,
    ) -> Self {
        let app = Self {
            tx,
            rx,
            app_version: env!("CARGO_PKG_VERSION"),
            schema_version: brain_core::SCHEMA_VERSION,
            db_path: None,
            theme,
            read_only,
            brains: Vec::new(),
            brain_index: 0,
            active_brain: None,
            items: Vec::new(),
            item_index: 0,
            section: Section::Search,
            focus: Focus::List,
            overlay: Overlay::None,
            detail: None,
            search_query: String::new(),
            search_input: true,
            search_results: Vec::new(),
            search_index: 0,
            filter: ItemFilter::default(),
            sessions: Vec::new(),
            session_index: 0,
            session_detail: None,
            health: None,
            toast: ("Cargando…".into(), ToastKind::Info),
            busy: true,
            should_quit: false,
            dirty: true,
            include_archived: false,
            items_generation: 0,
            search_generation: 0,
            detail_generation: 0,
            sessions_generation: 0,
            doctor_generation: 0,
        };
        app.send(Cmd::Bootstrap { default_brain });
        app
    }

    fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    fn toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.toast = (message.into(), kind);
        self.dirty = true;
    }

    pub fn tick(&mut self) {}

    pub fn update(&mut self, event: AppEvent) {
        match event {
            AppEvent::Bootstrapped {
                brains,
                default_brain,
                db_path,
            } => {
                self.db_path = db_path;
                self.brains = brains;
                if self.brains.is_empty() {
                    self.busy = false;
                    self.toast(
                        "No hay brains. Crea uno con: brain create <nombre>",
                        ToastKind::Warning,
                    );
                    return;
                }
                let index = default_brain
                    .as_deref()
                    .and_then(|key| {
                        self.brains
                            .iter()
                            .position(|brain| brain.slug == key || brain.id == key)
                    })
                    .unwrap_or(0);
                self.brain_index = index;
                self.active_brain = Some(self.brains[index].slug.clone());
                self.busy = false;
                self.load_items();
            }
            AppEvent::Items {
                generation,
                brain,
                items,
            } => {
                if generation != self.items_generation || Some(brain) != self.active_brain {
                    return;
                }
                self.busy = false;
                self.items = items;
                self.item_index = self.item_index.min(self.items.len().saturating_sub(1));
                self.toast(format!("{} items", self.items.len()), ToastKind::Info);
                self.sync_detail();
            }
            AppEvent::Item { generation, item } => {
                if generation != self.detail_generation {
                    return;
                }
                self.detail = Some(DetailState::new(*item));
                self.dirty = true;
            }
            AppEvent::Search {
                generation,
                brain,
                hits,
            } => {
                if generation != self.search_generation || Some(brain) != self.active_brain {
                    return;
                }
                self.busy = false;
                self.search_results = hits;
                self.search_index = 0;
                self.toast(
                    format!("{} resultados", self.search_results.len()),
                    ToastKind::Info,
                );
            }
            AppEvent::Sessions {
                generation,
                brain,
                sessions,
            } => {
                if generation != self.sessions_generation || Some(brain) != self.active_brain {
                    return;
                }
                self.busy = false;
                self.sessions = sessions;
                self.session_index = self
                    .session_index
                    .min(self.sessions.len().saturating_sub(1));
                self.toast(format!("{} sesiones", self.sessions.len()), ToastKind::Info);
            }
            AppEvent::SessionDetail {
                generation,
                session,
                events,
                summaries,
            } => {
                if generation != self.detail_generation {
                    return;
                }
                self.session_detail = Some(SessionDetailState {
                    session: *session,
                    events,
                    summaries,
                    scroll: 0,
                });
                self.dirty = true;
            }
            AppEvent::Relations {
                generation,
                relations,
            } => {
                if generation == self.detail_generation
                    && let Some(detail) = self.detail.as_mut()
                {
                    detail.relations = relations;
                    self.dirty = true;
                }
            }
            AppEvent::Revisions {
                generation,
                revisions,
            } => {
                if generation == self.detail_generation
                    && let Some(detail) = self.detail.as_mut()
                {
                    detail.revisions = revisions;
                    self.dirty = true;
                }
            }
            AppEvent::ItemCreated(item) => {
                self.overlay = Overlay::None;
                self.toast(format!("Creado: {}", item.title), ToastKind::Success);
                self.load_items();
                self.request_item(&item.id);
            }
            AppEvent::ItemUpdated(item) => {
                self.overlay = Overlay::None;
                self.toast(format!("Actualizado: {}", item.title), ToastKind::Success);
                if let Some(index) = self.items.iter().position(|entry| entry.id == item.id) {
                    self.items[index] = (*item).clone();
                }
                self.detail = Some(DetailState::new(*item));
            }
            AppEvent::TagsChanged { key, tags } => {
                self.overlay = Overlay::None;
                self.toast(
                    format!("Etiquetas: {}", tags.join(", ")),
                    ToastKind::Success,
                );
                if let Some(detail) = self.detail.as_mut()
                    && detail.item.id == key
                {
                    detail.item.tags = tags;
                }
                if let Some(item) = self.items.iter_mut().find(|item| item.id == key) {
                    item.tags = self
                        .detail
                        .as_ref()
                        .map(|detail| detail.item.tags.clone())
                        .unwrap_or_default();
                }
            }
            AppEvent::ItemArchived { key } => {
                self.overlay = Overlay::None;
                self.toast("Item archivado", ToastKind::Success);
                self.items.retain(|item| item.id != key);
                self.detail = None;
                self.focus = Focus::List;
            }
            AppEvent::Doctor { generation, report } => {
                if generation != self.doctor_generation {
                    return;
                }
                self.busy = false;
                self.health = Some(*report);
                self.section = Section::Health;
                self.toast("Informe de salud actualizado", ToastKind::Success);
            }
            AppEvent::DoctorMissing { generation } => {
                if generation != self.doctor_generation {
                    return;
                }
                self.busy = false;
                self.section = Section::Health;
                self.toast(
                    "Sin informe de doctor; pulsa D para ejecutarlo",
                    ToastKind::Warning,
                );
            }
            AppEvent::Error(error) => {
                self.busy = false;
                self.overlay = Overlay::Error(error.clone());
                self.toast(error, ToastKind::Error);
            }
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind != ratatui::crossterm::event::KeyEventKind::Press {
            return;
        }
        self.dirty = true;
        match self.overlay.clone() {
            Overlay::Help => {
                if matches!(
                    key.code,
                    KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')
                ) {
                    self.overlay = Overlay::None;
                }
            }
            Overlay::Error(_) => {
                self.overlay = Overlay::None;
            }
            Overlay::Confirm(confirm) => match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') => {
                    if let Some(brain) = self.active_brain.clone() {
                        self.send(Cmd::ArchiveItem {
                            brain,
                            key: confirm.key,
                        });
                    }
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.overlay = Overlay::None;
                }
                _ => {}
            },
            Overlay::Palette(mut palette) => match key.code {
                KeyCode::Esc => self.overlay = Overlay::None,
                KeyCode::Up => palette.index = palette.index.saturating_sub(1),
                KeyCode::Down => {
                    let total = self.filtered_palette(&palette.query).len();
                    if palette.index + 1 < total {
                        palette.index += 1;
                    }
                }
                KeyCode::Backspace => {
                    palette.query.pop();
                    palette.index = 0;
                }
                KeyCode::Char(ch) => {
                    palette.query.push(ch);
                    palette.index = 0;
                }
                KeyCode::Enter => {
                    if let Some(action) = self
                        .filtered_palette(&palette.query)
                        .get(palette.index)
                        .map(|spec| spec.action)
                    {
                        self.overlay = Overlay::None;
                        self.execute(action);
                    }
                }
                _ => {}
            },
            Overlay::Form(mut form) => {
                self.handle_form_key(&mut form, key);
                if matches!(self.overlay, Overlay::Form(_)) {
                    self.overlay = Overlay::Form(form);
                }
            }
            Overlay::None => self.handle_key(key),
        }
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if self.search_input {
            match key.code {
                KeyCode::Esc => {
                    if self.search_query.trim().is_empty() && self.search_results.is_empty() {
                        self.should_quit = true;
                    } else {
                        self.search_input = false;
                    }
                }
                KeyCode::Enter => {
                    self.search_input = false;
                    self.run_search();
                }
                KeyCode::Backspace => {
                    self.search_query.pop();
                }
                KeyCode::Char('k') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.overlay = Overlay::Palette(PaletteState {
                        query: String::new(),
                        index: 0,
                    });
                }
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.should_quit = true;
                }
                KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.search_query.push(ch);
                }
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true
            }
            KeyCode::Char('k') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.overlay = Overlay::Palette(PaletteState {
                    query: String::new(),
                    index: 0,
                })
            }
            KeyCode::Char(':') => {
                self.overlay = Overlay::Palette(PaletteState {
                    query: String::new(),
                    index: 0,
                })
            }
            KeyCode::Char('?') => self.overlay = Overlay::Help,
            KeyCode::Char('t') => {
                self.theme.toggle();
                self.toast(
                    format!("Tema: {}", self.theme.preference.label()),
                    ToastKind::Info,
                );
            }
            KeyCode::Char('1') => self.switch_section(Section::Items),
            KeyCode::Char('2') => self.switch_section(Section::Search),
            KeyCode::Char('3') => self.switch_section(Section::Sessions),
            KeyCode::Char('4') => self.switch_section(Section::Health),
            KeyCode::Char('/') => {
                self.section = Section::Search;
                self.focus = Focus::List;
                self.search_input = true;
            }
            KeyCode::Tab => self.cycle_focus(false),
            KeyCode::BackTab => self.cycle_focus(true),
            KeyCode::Esc => {
                if self.focus == Focus::Detail {
                    self.focus = Focus::List;
                } else if self.section == Section::Search {
                    self.search_input = true;
                } else if self.focus != Focus::List {
                    self.focus = Focus::List;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Char('g') => self.home(),
            KeyCode::Char('G') => self.end(),
            KeyCode::PageDown => self.page(1),
            KeyCode::PageUp => self.page(-1),
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => self.page(1),
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => self.page(-1),
            KeyCode::Char('h') if self.focus == Focus::Detail => {
                if let Some(detail) = self.detail.as_mut() {
                    detail.scroll_x = detail.scroll_x.saturating_sub(2);
                }
            }
            KeyCode::Char('l') if self.focus == Focus::Detail => {
                if let Some(detail) = self.detail.as_mut() {
                    detail.scroll_x = detail.scroll_x.saturating_add(2);
                }
            }
            KeyCode::Char('[') => self.change_tab(false),
            KeyCode::Char(']') => self.change_tab(true),
            KeyCode::Char('n') if self.section == Section::Search => {
                self.search_query.clear();
                self.search_results.clear();
                self.search_index = 0;
                self.search_input = true;
            }
            KeyCode::Char('n') => self.move_selection(1),
            KeyCode::Char('N') => self.move_selection(-1),
            KeyCode::Enter => self.on_enter(),
            KeyCode::Char('R') => self.reload(),
            KeyCode::Char('A') => {
                self.include_archived = !self.include_archived;
                self.filter.include_archived = self.include_archived;
                self.load_items();
            }
            KeyCode::Char('F') => {
                self.filter.kind = match self.filter.kind {
                    None => Some(KnowledgeType::Memory),
                    Some(KnowledgeType::Memory) => Some(KnowledgeType::Decision),
                    Some(KnowledgeType::Decision) => Some(KnowledgeType::Discovery),
                    Some(KnowledgeType::Discovery) => Some(KnowledgeType::Correction),
                    Some(KnowledgeType::Correction) => Some(KnowledgeType::Wiki),
                    _ => None,
                };
                self.load_items();
            }
            KeyCode::Char('s') => {
                self.filter.status = match self.filter.status {
                    None => Some(ItemStatus::Active),
                    Some(ItemStatus::Active) => Some(ItemStatus::Verified),
                    Some(ItemStatus::Verified) => Some(ItemStatus::Draft),
                    _ => None,
                };
                self.load_items();
            }
            KeyCode::Char('c') => self.open_capture(),
            KeyCode::Char('e') => self.open_edit(),
            KeyCode::Char('T') => self.open_tags(),
            KeyCode::Char('a') => self.open_archive(),
            KeyCode::Char('D') => self.run_doctor(),
            _ => {}
        }
    }

    fn switch_section(&mut self, section: Section) {
        self.section = section;
        self.focus = Focus::List;
        self.search_input = section == Section::Search;
        match section {
            Section::Sessions if self.sessions.is_empty() => self.load_sessions(),
            Section::Health if self.health.is_none() => self.load_doctor(),
            _ => {}
        }
    }

    fn cycle_focus(&mut self, reverse: bool) {
        let order = [Focus::Sidebar, Focus::List, Focus::Detail];
        let current = order
            .iter()
            .position(|focus| *focus == self.focus)
            .unwrap_or(1);
        let next = if reverse {
            (current + order.len() - 1) % order.len()
        } else {
            (current + 1) % order.len()
        };
        self.focus = order[next];
    }

    fn move_selection(&mut self, delta: i32) {
        if self.focus == Focus::Detail {
            if let Some(detail) = self.detail.as_mut() {
                detail.scroll_y = if delta < 0 {
                    detail.scroll_y.saturating_sub(3)
                } else {
                    detail.scroll_y.saturating_add(3)
                };
            }
            if let Some(session) = self.session_detail.as_mut() {
                session.scroll = if delta < 0 {
                    session.scroll.saturating_sub(3)
                } else {
                    session.scroll.saturating_add(3)
                };
            }
            return;
        }
        match self.focus {
            Focus::Sidebar => {
                if delta < 0 {
                    self.brain_index = self.brain_index.saturating_sub(1);
                } else if self.brain_index + 1 < self.brains.len() {
                    self.brain_index += 1;
                }
                self.active_brain = self
                    .brains
                    .get(self.brain_index)
                    .map(|brain| brain.slug.clone());
                self.load_items();
            }
            _ => match self.section {
                Section::Items => {
                    if delta < 0 {
                        self.item_index = self.item_index.saturating_sub(1);
                    } else if self.item_index + 1 < self.items.len() {
                        self.item_index += 1;
                    }
                    self.sync_detail();
                }
                Section::Search => {
                    if delta < 0 {
                        self.search_index = self.search_index.saturating_sub(1);
                    } else if self.search_index + 1 < self.search_results.len() {
                        self.search_index += 1;
                    }
                }
                Section::Sessions => {
                    if delta < 0 {
                        self.session_index = self.session_index.saturating_sub(1);
                    } else if self.session_index + 1 < self.sessions.len() {
                        self.session_index += 1;
                    }
                }
                Section::Health => {}
            },
        }
    }

    fn home(&mut self) {
        if self.focus == Focus::Detail {
            if let Some(detail) = self.detail.as_mut() {
                detail.scroll_y = 0;
                detail.scroll_x = 0;
            }
        } else {
            match self.section {
                Section::Items => self.item_index = 0,
                Section::Search => self.search_index = 0,
                Section::Sessions => self.session_index = 0,
                Section::Health => {}
            }
            if self.section == Section::Items {
                self.sync_detail();
            }
        }
    }

    fn end(&mut self) {
        if self.focus == Focus::Detail {
            if let Some(detail) = self.detail.as_mut() {
                detail.scroll_y = 65_000;
            }
        } else {
            match self.section {
                Section::Items => self.item_index = self.items.len().saturating_sub(1),
                Section::Search => self.search_index = self.search_results.len().saturating_sub(1),
                Section::Sessions => self.session_index = self.sessions.len().saturating_sub(1),
                Section::Health => {}
            }
            if self.section == Section::Items {
                self.sync_detail();
            }
        }
    }

    fn page(&mut self, direction: i32) {
        for _ in 0..10 {
            self.move_selection(direction);
        }
    }

    fn change_tab(&mut self, forward: bool) {
        let Some(detail) = self.detail.as_mut() else {
            return;
        };
        detail.tab = if forward {
            detail.tab.next()
        } else {
            detail.tab.prev()
        };
        detail.scroll_y = 0;
        detail.scroll_x = 0;
        let load_relations = detail.tab == DetailTab::Relations && detail.relations.is_empty();
        let load_revisions = detail.tab == DetailTab::Revisions && detail.revisions.is_empty();
        if load_relations {
            self.load_relations();
        }
        if load_revisions {
            self.load_revisions();
        }
    }

    fn on_enter(&mut self) {
        match self.section {
            Section::Items => {
                if self.focus == Focus::Sidebar {
                    self.focus = Focus::List;
                    self.load_items();
                } else if self.detail.is_some() {
                    self.focus = Focus::Detail;
                }
            }
            Section::Search => {
                let key = self
                    .search_results
                    .get(self.search_index)
                    .map(|hit| hit.id.clone());
                if let Some(key) = key {
                    self.request_item(&key);
                    self.focus = Focus::Detail;
                }
            }
            Section::Sessions => {
                let id = self
                    .sessions
                    .get(self.session_index)
                    .map(|session| session.id.clone());
                if let Some(id) = id {
                    self.load_session_detail(&id);
                    self.focus = Focus::Detail;
                }
            }
            Section::Health => {}
        }
    }

    fn sync_detail(&mut self) {
        let key = self
            .items
            .get(self.item_index)
            .map(|item| (item.id.clone(), item.revision));
        let Some((key, _)) = key else {
            return;
        };
        if self
            .detail
            .as_ref()
            .map(|detail| detail.item.id == key)
            .unwrap_or(false)
        {
            return;
        }
        self.request_item(&key);
    }

    fn request_item(&mut self, key: &str) {
        let Some(brain) = self.active_brain.clone() else {
            return;
        };
        self.detail_generation = self.detail_generation.wrapping_add(1);
        self.send(Cmd::GetItem {
            brain,
            key: key.to_string(),
            generation: self.detail_generation,
        });
    }

    fn load_items(&mut self) {
        let Some(brain) = self.active_brain.clone() else {
            return;
        };
        self.items_generation = self.items_generation.wrapping_add(1);
        self.busy = true;
        self.send(Cmd::LoadItems {
            brain,
            filter: self.filter.clone(),
            generation: self.items_generation,
        });
    }

    fn load_sessions(&mut self) {
        let Some(brain) = self.active_brain.clone() else {
            return;
        };
        self.sessions_generation = self.sessions_generation.wrapping_add(1);
        self.busy = true;
        self.send(Cmd::LoadSessions {
            brain,
            generation: self.sessions_generation,
        });
    }

    fn load_session_detail(&mut self, id: &str) {
        self.detail_generation = self.detail_generation.wrapping_add(1);
        self.send(Cmd::LoadSessionDetail {
            session_id: id.to_string(),
            generation: self.detail_generation,
        });
    }

    fn load_relations(&mut self) {
        let (Some(brain), Some(detail)) = (self.active_brain.clone(), self.detail.as_ref()) else {
            return;
        };
        let key = detail.item.id.clone();
        self.send(Cmd::LoadRelations {
            brain,
            key,
            generation: self.detail_generation,
        });
    }

    fn load_revisions(&mut self) {
        let (Some(brain), Some(detail)) = (self.active_brain.clone(), self.detail.as_ref()) else {
            return;
        };
        let key = detail.item.id.clone();
        self.send(Cmd::LoadRevisions {
            brain,
            key,
            generation: self.detail_generation,
        });
    }

    fn load_doctor(&mut self) {
        let Some(brain) = self.active_brain.clone() else {
            return;
        };
        self.doctor_generation = self.doctor_generation.wrapping_add(1);
        self.busy = true;
        self.send(Cmd::LoadDoctor {
            brain,
            generation: self.doctor_generation,
        });
    }

    fn run_search(&mut self) {
        let Some(brain) = self.active_brain.clone() else {
            return;
        };
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            self.search_results.clear();
            self.search_input = true;
            self.toast("Escribe una consulta y pulsa Enter", ToastKind::Warning);
            return;
        }
        self.search_generation = self.search_generation.wrapping_add(1);
        self.busy = true;
        self.send(Cmd::Search {
            brain,
            query,
            options: SearchOptions {
                kind: self.filter.kind,
                status: self.filter.status,
                tags: self.filter.tag.iter().cloned().collect(),
                limit: 100,
            },
            generation: self.search_generation,
        });
    }

    pub fn reload(&mut self) {
        match self.section {
            Section::Items => self.load_items(),
            Section::Search => self.run_search(),
            Section::Sessions => self.load_sessions(),
            Section::Health => self.load_doctor(),
        }
    }

    fn run_doctor(&mut self) {
        if self.read_only {
            self.blocked(Action::RunDoctor);
            return;
        }
        let Some(brain) = self.active_brain.clone() else {
            return;
        };
        self.doctor_generation = self.doctor_generation.wrapping_add(1);
        self.busy = true;
        self.send(Cmd::RunDoctor {
            brain,
            generation: self.doctor_generation,
        });
    }

    fn blocked(&mut self, action: Action) {
        self.toast(
            format!("{} bloqueado: TUI en solo lectura", keymap::label(action)),
            ToastKind::Warning,
        );
    }

    fn open_capture(&mut self) {
        if self.read_only {
            self.blocked(Action::Capture);
            return;
        }
        let form = FormState {
            kind: FormKind::Capture(CaptureKind::Memory),
            fields: capture_fields(CaptureKind::Memory, None),
            focus: 0,
            error: None,
        };
        self.overlay = Overlay::Form(form);
    }

    fn open_edit(&mut self) {
        if self.read_only {
            self.blocked(Action::Edit);
            return;
        }
        let Some(detail) = self.detail.as_ref() else {
            self.toast("Abre un item para editarlo", ToastKind::Warning);
            return;
        };
        let item = detail.item.clone();
        self.overlay = Overlay::Form(FormState {
            kind: FormKind::Edit,
            fields: vec![
                Field::new("Título", item.title, false),
                Field::new("Resumen", item.summary, false),
                Field::new("Contenido", item.content, true),
            ],
            focus: 0,
            error: None,
        });
    }

    fn open_tags(&mut self) {
        if self.read_only {
            self.blocked(Action::Tags);
            return;
        }
        if self.detail.is_none() {
            self.toast("Abre un item para etiquetarlo", ToastKind::Warning);
            return;
        }
        self.overlay = Overlay::Form(FormState {
            kind: FormKind::Tags,
            fields: vec![
                Field::new("Añadir (coma)", String::new(), false),
                Field::new("Quitar (coma)", String::new(), false),
            ],
            focus: 0,
            error: None,
        });
    }

    fn open_archive(&mut self) {
        if self.read_only {
            self.blocked(Action::Archive);
            return;
        }
        let Some(detail) = self.detail.as_ref() else {
            return;
        };
        self.overlay = Overlay::Confirm(ConfirmState {
            key: detail.item.id.clone(),
            title: detail.item.title.clone(),
        });
    }

    fn handle_form_key(&mut self, form: &mut FormState, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.overlay = Overlay::None,
            KeyCode::Tab => form.next(),
            KeyCode::BackTab => form.prev(),
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.submit_form(form)
            }
            KeyCode::Enter if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.submit_form(form)
            }
            KeyCode::Char('k') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.overlay = Overlay::None
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.overlay = Overlay::None
            }
            KeyCode::Char('t') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                if let FormKind::Capture(kind) = form.kind {
                    let next = kind.next();
                    let previous = form.fields.clone();
                    form.fields = capture_fields(next, None);
                    for (target, source) in form.fields.iter_mut().zip(previous.iter()) {
                        if target.label == source.label {
                            target.value = source.value.clone();
                            target.cursor = target.value.len();
                        }
                    }
                    form.kind = FormKind::Capture(next);
                    form.focus = form.focus.min(form.fields.len().saturating_sub(1));
                }
            }
            KeyCode::Enter => {
                if let Some(field) = form.current() {
                    if field.multiline {
                        field.insert('\n');
                    } else {
                        form.next();
                    }
                }
            }
            KeyCode::Backspace => {
                if let Some(field) = form.current() {
                    field.backspace();
                }
            }
            KeyCode::Left => {
                if let Some(field) = form.current() {
                    field.left();
                }
            }
            KeyCode::Right => {
                if let Some(field) = form.current() {
                    field.right();
                }
            }
            KeyCode::Home => {
                if let Some(field) = form.current() {
                    field.home();
                }
            }
            KeyCode::End => {
                if let Some(field) = form.current() {
                    field.end();
                }
            }
            KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                if let Some(field) = form.current() {
                    field.insert(ch);
                }
            }
            _ => {}
        }
    }

    fn submit_form(&mut self, form: &FormState) {
        let Some(brain) = self.active_brain.clone() else {
            return;
        };
        match &form.kind {
            FormKind::Capture(kind) => {
                let base = match kind {
                    CaptureKind::Decision => CaptureForm {
                        rationale: form.value(4).into(),
                        alternatives: form.value(5).into(),
                        consequences: form.value(6).into(),
                        ..Default::default()
                    },
                    CaptureKind::Discovery => CaptureForm {
                        evidence: form.value(4).into(),
                        confidence: form.value(5).into(),
                        ..Default::default()
                    },
                    CaptureKind::Correction => CaptureForm {
                        context: form.value(4).into(),
                        solution: form.value(5).into(),
                        prevents: form.value(6).into(),
                        ..Default::default()
                    },
                    CaptureKind::Memory => CaptureForm::default(),
                };
                let capture = CaptureForm {
                    kind: *kind,
                    title: form.value(0).into(),
                    summary: form.value(1).into(),
                    content: form.value(2).into(),
                    tags: form.value(3).into(),
                    ..base
                };
                self.send(Cmd::CreateItem {
                    brain,
                    form: capture,
                });
                self.busy = true;
            }
            FormKind::Edit => {
                let Some(detail) = self.detail.as_ref() else {
                    return;
                };
                self.send(Cmd::UpdateItem {
                    brain,
                    key: detail.item.id.clone(),
                    patch: EditPatch {
                        title: form.value(0).into(),
                        summary: form.value(1).into(),
                        content: form.value(2).into(),
                        expected_revision: detail.item.revision,
                    },
                });
                self.busy = true;
            }
            FormKind::Tags => {
                let Some(detail) = self.detail.as_ref() else {
                    return;
                };
                let add = crate::worker::split_tags(form.value(0));
                let remove = crate::worker::split_tags(form.value(1));
                let key = detail.item.id.clone();
                if !add.is_empty() {
                    self.send(Cmd::AddTags {
                        brain: brain.clone(),
                        key: key.clone(),
                        tags: add,
                    });
                }
                if !remove.is_empty() {
                    self.send(Cmd::RemoveTags {
                        brain,
                        key,
                        tags: remove,
                    });
                }
                self.busy = true;
            }
        }
    }

    fn filtered_palette(&self, query: &str) -> Vec<&'static keymap::ActionSpec> {
        let query = query.trim().to_lowercase();
        keymap::palette_entries()
            .iter()
            .filter(|spec| !self.read_only || !spec.write)
            .filter(|spec| {
                query.is_empty()
                    || spec.label.to_lowercase().contains(&query)
                    || spec.category.to_lowercase().contains(&query)
            })
            .collect()
    }

    fn execute(&mut self, action: Action) {
        match action {
            Action::Quit => self.should_quit = true,
            Action::Help => self.overlay = Overlay::Help,
            Action::Palette => {
                self.overlay = Overlay::Palette(PaletteState {
                    query: String::new(),
                    index: 0,
                })
            }
            Action::Theme => self.theme.toggle(),
            Action::SectionItems => self.switch_section(Section::Items),
            Action::SectionSearch => self.switch_section(Section::Search),
            Action::SectionSessions => self.switch_section(Section::Sessions),
            Action::SectionHealth => self.switch_section(Section::Health),
            Action::Search => {
                self.section = Section::Search;
                self.search_input = true;
            }
            Action::Capture => self.open_capture(),
            Action::Edit => self.open_edit(),
            Action::Tags => self.open_tags(),
            Action::Archive => self.open_archive(),
            Action::Reload => self.reload(),
            Action::NextTab => self.change_tab(true),
            Action::PrevTab => self.change_tab(false),
            Action::NextItem => self.move_selection(1),
            Action::PrevItem => self.move_selection(-1),
            Action::ToggleArchived => {
                self.include_archived = !self.include_archived;
                self.filter.include_archived = self.include_archived;
                self.load_items();
            }
            Action::RunDoctor => self.run_doctor(),
        }
    }

    pub fn palette_entries(&self, query: &str) -> Vec<&'static keymap::ActionSpec> {
        self.filtered_palette(query)
    }

    pub fn render(&mut self, frame: &mut ratatui::Frame) {
        views::render(self, frame);
    }

    pub fn set_theme_preference(&mut self, preference: ThemePreference) {
        self.theme = Theme::resolve(preference);
    }
}

fn capture_fields(kind: CaptureKind, _item: Option<&KnowledgeItem>) -> Vec<Field> {
    let mut fields = vec![
        Field::new("Título", "", false),
        Field::new("Resumen", "", false),
        Field::new("Contenido (Markdown)", "", true),
        Field::new("Tags (coma)", "", false),
    ];
    match kind {
        CaptureKind::Memory => {}
        CaptureKind::Decision => {
            fields.push(Field::new("Racional", "", true));
            fields.push(Field::new("Alternativas (una por línea)", "", true));
            fields.push(Field::new("Consecuencias", "", true));
        }
        CaptureKind::Discovery => {
            fields.push(Field::new("Evidencia", "", true));
            fields.push(Field::new("Confianza (0-1)", "0.5", false));
        }
        CaptureKind::Correction => {
            fields.push(Field::new("Contexto", "", true));
            fields.push(Field::new("Solución", "", true));
            fields.push(Field::new("Previene", "", true));
        }
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemePreference;
    use std::sync::mpsc::channel;

    fn channels() -> (
        std::sync::mpsc::Sender<Cmd>,
        std::sync::mpsc::Receiver<AppEvent>,
    ) {
        let (cmd_tx, _cmd_rx) = channel::<Cmd>();
        let (_event_tx, event_rx) = channel::<AppEvent>();
        (cmd_tx, event_rx)
    }

    fn app() -> App {
        let (tx, rx) = channels();
        App::new(tx, rx, Theme::resolve(ThemePreference::Dark), false, None)
    }

    #[test]
    fn starts_in_search_prompt() {
        let app = app();
        assert_eq!(app.section, Section::Search);
        assert!(app.search_input);
        assert_eq!(app.focus, Focus::List);
        assert_eq!(app.app_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(app.schema_version, brain_core::SCHEMA_VERSION);
    }

    #[test]
    fn read_only_blocks_capture_until_cleared() {
        let (tx, rx) = channels();
        let mut app = App::new(tx, rx, Theme::resolve(ThemePreference::Dark), true, None);
        app.section = Section::Items;
        app.search_input = false;
        app.on_key(KeyEvent::from(KeyCode::Char('c')));
        assert!(matches!(app.overlay, Overlay::None));
        assert!(app.toast.0.contains("solo lectura"));
    }

    #[test]
    fn theme_toggle_changes_theme() {
        let mut app = app();
        app.search_input = false;
        let before = app.theme.dark;
        app.on_key(KeyEvent::from(KeyCode::Char('t')));
        assert_ne!(before, app.theme.dark);
    }

    #[test]
    fn search_prompt_accepts_typing_and_enter() {
        let (cmd_tx, cmd_rx) = channel::<Cmd>();
        let (_event_tx, event_rx) = channel::<AppEvent>();
        let mut app = App::new(
            cmd_tx,
            event_rx,
            Theme::resolve(ThemePreference::Dark),
            false,
            Some("demo".into()),
        );
        app.active_brain = Some("demo".into());
        for ch in "rust".chars() {
            app.on_key(KeyEvent::from(KeyCode::Char(ch)));
        }
        assert_eq!(app.search_query, "rust");
        assert!(app.search_input);
        app.on_key(KeyEvent::from(KeyCode::Enter));
        assert!(!app.search_input);
        let mut searched = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            if let Cmd::Search { query, .. } = cmd {
                assert_eq!(query, "rust");
                searched = true;
            }
        }
        assert!(searched);
    }

    #[test]
    fn bootstraps_worker_and_renders_markdown() {
        let storage = brain_storage::Storage::open_in_memory().unwrap();
        storage
            .create_brain(brain_storage::NewBrain {
                name: "Demo",
                description: "",
                kind: brain_core::BrainKind::Project,
                slug: Some("demo"),
            })
            .unwrap();
        storage
            .create_item(
                "demo",
                brain_storage::NewItem {
                    id: None,
                    kind: brain_core::KnowledgeType::Wiki,
                    card_type: None,
                    title: "Guía de prueba",
                    summary: "Resumen",
                    content: "# Hola\n\nTexto **fuerte**.\n\n```rust\nfn main() {}\n```\n",
                    slug: None,
                    status: None,
                    priority: None,
                    scope: None,
                    author: None,
                    source: brain_core::ItemSource::Manual,
                    tags: vec!["demo".into()],
                    metadata: serde_json::json!({}),
                    details: brain_storage::ItemDetails::None,
                    allow_duplicate: true,
                },
            )
            .unwrap();

        let (event_tx, event_rx) = channel::<AppEvent>();
        let cmd_tx = crate::worker::spawn(storage, event_tx);
        let mut app = App::new(
            cmd_tx,
            event_rx,
            Theme::resolve(ThemePreference::Dark),
            false,
            Some("demo".into()),
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while app.detail.is_none() && std::time::Instant::now() < deadline {
            if let Ok(event) = app.rx.recv_timeout(std::time::Duration::from_millis(100)) {
                app.update(event);
            }
        }
        let detail = app.detail.as_ref().expect("detalle cargado");
        assert_eq!(detail.item.title, "Guía de prueba");

        app.search_input = false;
        app.section = Section::Items;
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
        terminal.draw(|frame| app.render(frame)).unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(text.contains("Guía de prueba"));
        assert!(text.contains("Hola"));
    }
}
