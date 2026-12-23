//! Almacenamiento markdown-first de Brain: fuente de verdad en ficheros.

pub mod legacy;
pub mod page;
pub mod repo;

pub use legacy::{ExportReport, export_legacy};
pub use page::{
    PAGE_STATUSES, PAGE_TYPES, Page, Relation, iso_from_unix, now_iso, parse_page, render_page,
};
pub use repo::{
    BrainMeta, BrainRepo, BrainStore, CommitInfo, DoctorFinding, FixAction, ImportReport,
    ImportedPage, PageFilter, PageSummary, SearchHit, SearchOptions, SyncReport,
    extract_wiki_links, init_brain_dir,
};
