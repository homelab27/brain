//! Comandos y eventos entre la UI y el worker de almacenamiento.

use brain_core::{
    Brain, DoctorReport, ItemStatus, KnowledgeItem, KnowledgeRelation, KnowledgeRevision,
    KnowledgeType, Session, SessionEvent, SessionSummary,
};
use brain_storage::{SearchHit, SearchOptions};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptureKind {
    #[default]
    Memory,
    Decision,
    Discovery,
    Correction,
}

impl CaptureKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Memory => "Memoria",
            Self::Decision => "Decisión",
            Self::Discovery => "Descubrimiento",
            Self::Correction => "Corrección",
        }
    }

    pub fn knowledge_type(self) -> KnowledgeType {
        match self {
            Self::Memory => KnowledgeType::Memory,
            Self::Decision => KnowledgeType::Decision,
            Self::Discovery => KnowledgeType::Discovery,
            Self::Correction => KnowledgeType::Correction,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Memory => Self::Decision,
            Self::Decision => Self::Discovery,
            Self::Discovery => Self::Correction,
            Self::Correction => Self::Memory,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CaptureForm {
    pub kind: CaptureKind,
    pub title: String,
    pub summary: String,
    pub content: String,
    pub tags: String,
    pub rationale: String,
    pub alternatives: String,
    pub consequences: String,
    pub evidence: String,
    pub confidence: String,
    pub context: String,
    pub solution: String,
    pub prevents: String,
}

#[derive(Debug, Clone, Default)]
pub struct EditPatch {
    pub title: String,
    pub summary: String,
    pub content: String,
    pub expected_revision: u32,
}

#[derive(Debug, Clone, Default)]
pub struct ItemFilter {
    pub kind: Option<KnowledgeType>,
    pub status: Option<ItemStatus>,
    pub tag: Option<String>,
    pub include_archived: bool,
}

impl ItemFilter {
    pub fn summary(&self) -> String {
        let kind = self.kind.map(|kind| kind.as_str()).unwrap_or("todo");
        let status = if self.include_archived {
            "todos"
        } else {
            self.status
                .map(|status| status.as_str())
                .unwrap_or("activos")
        };
        let tag = self.tag.as_deref().filter(|tag| !tag.is_empty());
        match tag {
            Some(tag) => format!("{kind} · {status} · #{tag}"),
            None => format!("{kind} · {status}"),
        }
    }
}

pub enum Cmd {
    Bootstrap {
        default_brain: Option<String>,
    },
    LoadItems {
        brain: String,
        filter: ItemFilter,
        generation: u64,
    },
    GetItem {
        brain: String,
        key: String,
        generation: u64,
    },
    Search {
        brain: String,
        query: String,
        options: SearchOptions,
        generation: u64,
    },
    LoadSessions {
        brain: String,
        generation: u64,
    },
    LoadSessionDetail {
        session_id: String,
        generation: u64,
    },
    LoadRelations {
        brain: String,
        key: String,
        generation: u64,
    },
    LoadRevisions {
        brain: String,
        key: String,
        generation: u64,
    },
    CreateItem {
        brain: String,
        form: CaptureForm,
    },
    UpdateItem {
        brain: String,
        key: String,
        patch: EditPatch,
    },
    AddTags {
        brain: String,
        key: String,
        tags: Vec<String>,
    },
    RemoveTags {
        brain: String,
        key: String,
        tags: Vec<String>,
    },
    ArchiveItem {
        brain: String,
        key: String,
    },
    LoadDoctor {
        brain: String,
        generation: u64,
    },
    RunDoctor {
        brain: String,
        generation: u64,
    },
}

pub enum AppEvent {
    Bootstrapped {
        brains: Vec<Brain>,
        default_brain: Option<String>,
        db_path: Option<String>,
    },
    Items {
        generation: u64,
        brain: String,
        items: Vec<KnowledgeItem>,
    },
    Item {
        generation: u64,
        item: Box<KnowledgeItem>,
    },
    Search {
        generation: u64,
        brain: String,
        hits: Vec<SearchHit>,
    },
    Sessions {
        generation: u64,
        brain: String,
        sessions: Vec<Session>,
    },
    SessionDetail {
        generation: u64,
        session: Box<Session>,
        events: Vec<SessionEvent>,
        summaries: Vec<SessionSummary>,
    },
    Relations {
        generation: u64,
        relations: Vec<KnowledgeRelation>,
    },
    Revisions {
        generation: u64,
        revisions: Vec<KnowledgeRevision>,
    },
    ItemCreated(Box<KnowledgeItem>),
    ItemUpdated(Box<KnowledgeItem>),
    TagsChanged {
        key: String,
        tags: Vec<String>,
    },
    ItemArchived {
        key: String,
    },
    Doctor {
        generation: u64,
        report: Box<DoctorReport>,
    },
    DoctorMissing {
        generation: u64,
    },
    Error(String),
}
