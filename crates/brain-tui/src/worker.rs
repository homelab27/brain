//! Hilo dueño de `Storage`.
//!
//! La UI nunca toca SQLite: envía `Cmd` y recibe `AppEvent`.

use std::sync::mpsc::{Receiver, Sender};
use std::thread;

use brain_core::{ItemSource, new_id};
use brain_storage::Storage;
use serde_json::json;

use crate::event::{AppEvent, CaptureForm, Cmd, EditPatch};

pub fn spawn(storage: Storage, tx: Sender<AppEvent>) -> Sender<Cmd> {
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
    thread::Builder::new()
        .name("brain-tui-worker".into())
        .spawn(move || run(storage, cmd_rx, tx))
        .expect("no se pudo lanzar el worker de la TUI");
    cmd_tx
}

fn run(storage: Storage, rx: Receiver<Cmd>, tx: Sender<AppEvent>) {
    while let Ok(cmd) = rx.recv() {
        let result = handle(&storage, cmd);
        match result {
            Ok(events) => {
                for event in events {
                    if tx.send(event).is_err() {
                        return;
                    }
                }
            }
            Err(error) => {
                if tx.send(AppEvent::Error(error)).is_err() {
                    return;
                }
            }
        }
    }
}

fn handle(storage: &Storage, cmd: Cmd) -> Result<Vec<AppEvent>, String> {
    match cmd {
        Cmd::Bootstrap { default_brain } => {
            let brains = storage.list_brains(true).map_err(|e| e.to_string())?;
            let db_path = storage.path().map(|path| path.display().to_string());
            Ok(vec![AppEvent::Bootstrapped {
                brains,
                default_brain,
                db_path,
            }])
        }
        Cmd::LoadItems {
            brain,
            filter,
            generation,
        } => {
            let items = storage
                .list_items(
                    &brain,
                    filter.kind,
                    filter.status,
                    filter.include_archived,
                    500,
                )
                .map_err(|e| e.to_string())?;
            let items = match filter.tag.as_deref().filter(|tag| !tag.trim().is_empty()) {
                Some(tag) => {
                    let wanted = tag.trim().to_lowercase();
                    items
                        .into_iter()
                        .filter(|item| {
                            item.tags
                                .iter()
                                .any(|tag| tag.eq_ignore_ascii_case(&wanted))
                        })
                        .collect()
                }
                None => items,
            };
            Ok(vec![AppEvent::Items {
                generation,
                brain,
                items,
            }])
        }
        Cmd::GetItem {
            brain,
            key,
            generation,
        } => {
            let item = storage.get_item(&brain, &key).map_err(|e| e.to_string())?;
            Ok(vec![AppEvent::Item {
                generation,
                item: Box::new(item),
            }])
        }
        Cmd::Search {
            brain,
            query,
            options,
            generation,
        } => {
            let hits = storage
                .search_items(&brain, &query, options)
                .map_err(|e| e.to_string())?;
            Ok(vec![AppEvent::Search {
                generation,
                brain,
                hits,
            }])
        }
        Cmd::LoadSessions { brain, generation } => {
            let sessions = storage
                .list_sessions(&brain, None, 100)
                .map_err(|e| e.to_string())?;
            Ok(vec![AppEvent::Sessions {
                generation,
                brain,
                sessions,
            }])
        }
        Cmd::LoadSessionDetail {
            session_id,
            generation,
        } => {
            let session = storage
                .get_session(&session_id)
                .map_err(|e| e.to_string())?;
            let events = storage
                .list_session_events(&session_id)
                .map_err(|e| e.to_string())?;
            let summaries = storage
                .session_summaries(&session_id)
                .map_err(|e| e.to_string())?;
            Ok(vec![AppEvent::SessionDetail {
                generation,
                session: Box::new(session),
                events,
                summaries,
            }])
        }
        Cmd::LoadRelations {
            brain,
            key,
            generation,
        } => {
            let relations = storage
                .item_relations(&brain, &key)
                .map_err(|e| e.to_string())?;
            Ok(vec![AppEvent::Relations {
                generation,
                relations,
            }])
        }
        Cmd::LoadRevisions {
            brain,
            key,
            generation,
        } => {
            let revisions = storage
                .item_revisions(&brain, &key)
                .map_err(|e| e.to_string())?;
            Ok(vec![AppEvent::Revisions {
                generation,
                revisions,
            }])
        }
        Cmd::CreateItem { brain, form } => {
            let item = create_item(storage, &brain, &form)?;
            Ok(vec![AppEvent::ItemCreated(Box::new(item))])
        }
        Cmd::UpdateItem { brain, key, patch } => {
            let item = update_item(storage, &brain, &key, &patch)?;
            Ok(vec![AppEvent::ItemUpdated(Box::new(item))])
        }
        Cmd::AddTags { brain, key, tags } => {
            let mut current = Vec::new();
            for tag in tags {
                current = storage
                    .add_item_tag(&brain, &key, tag.trim())
                    .map_err(|e| e.to_string())?;
            }
            Ok(vec![AppEvent::TagsChanged { key, tags: current }])
        }
        Cmd::RemoveTags { brain, key, tags } => {
            let mut current = Vec::new();
            for tag in tags {
                current = storage
                    .remove_item_tag(&brain, &key, tag.trim())
                    .map_err(|e| e.to_string())?;
            }
            Ok(vec![AppEvent::TagsChanged { key, tags: current }])
        }
        Cmd::ArchiveItem { brain, key } => {
            storage
                .archive_item(&brain, &key)
                .map_err(|e| e.to_string())?;
            Ok(vec![AppEvent::ItemArchived { key }])
        }
        Cmd::LoadDoctor { brain, generation } => match storage.latest_doctor_report(&brain) {
            Ok(report) => Ok(vec![AppEvent::Doctor {
                generation,
                report: Box::new(report),
            }]),
            Err(brain_core::BrainError::NotFound(_)) => {
                Ok(vec![AppEvent::DoctorMissing { generation }])
            }
            Err(error) => Err(error.to_string()),
        },
        Cmd::RunDoctor { brain, generation } => {
            let report = storage.run_doctor(&brain).map_err(|e| e.to_string())?;
            Ok(vec![AppEvent::Doctor {
                generation,
                report: Box::new(report),
            }])
        }
    }
}

fn create_item(
    storage: &Storage,
    brain: &str,
    form: &CaptureForm,
) -> Result<brain_core::KnowledgeItem, String> {
    let title = form.title.trim();
    if title.is_empty() {
        return Err("el título es obligatorio".into());
    }
    let tags = split_tags(&form.tags);
    let alternatives = split_lines(&form.alternatives);
    let confidence = form
        .confidence
        .trim()
        .parse::<f64>()
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);
    let details = match form.kind {
        crate::event::CaptureKind::Memory => brain_storage::ItemDetails::None,
        crate::event::CaptureKind::Decision => brain_storage::ItemDetails::Decision {
            rationale: form.rationale.trim(),
            alternatives: &alternatives,
            consequences: form.consequences.trim(),
        },
        crate::event::CaptureKind::Discovery => brain_storage::ItemDetails::Discovery {
            evidence: form.evidence.trim(),
            confidence,
        },
        crate::event::CaptureKind::Correction => brain_storage::ItemDetails::Correction {
            context: form.context.trim(),
            solution: form.solution.trim(),
            prevents: form.prevents.trim(),
        },
    };
    let id = new_id();
    storage
        .create_item(
            brain,
            brain_storage::NewItem {
                id: Some(&id),
                kind: form.kind.knowledge_type(),
                card_type: None,
                title,
                summary: form.summary.trim(),
                content: form.content.trim(),
                slug: None,
                status: None,
                priority: None,
                scope: None,
                author: None,
                source: ItemSource::Manual,
                tags,
                metadata: json!({}),
                details,
                allow_duplicate: false,
            },
        )
        .map_err(|e| e.to_string())
}

fn update_item(
    storage: &Storage,
    brain: &str,
    key: &str,
    patch: &EditPatch,
) -> Result<brain_core::KnowledgeItem, String> {
    let title = patch.title.trim();
    if title.is_empty() {
        return Err("el título no puede estar vacío".into());
    }
    storage
        .update_item(
            brain,
            key,
            brain_storage::UpdateItem {
                title: Some(title),
                summary: Some(patch.summary.trim()),
                content: Some(patch.content.trim()),
                expected_revision: Some(patch.expected_revision),
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())
}

pub fn split_tags(input: &str) -> Vec<String> {
    input
        .split([',', ' ', '\n'])
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(|tag| tag.trim_start_matches('#').to_lowercase())
        .collect()
}

fn split_lines(input: &str) -> Vec<String> {
    input
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_tags_and_lines() {
        assert_eq!(
            split_tags("#Rust, sql  notas"),
            vec!["rust", "sql", "notas"]
        );
        assert_eq!(split_lines("uno\n\ndos\n"), vec!["uno", "dos"]);
    }

    #[test]
    fn creates_and_updates_an_item() {
        let dir = tempdir();
        let storage = Storage::open(&dir.join("brain.db")).unwrap();
        storage
            .create_brain(brain_storage::NewBrain {
                name: "Demo",
                description: "",
                kind: brain_core::BrainKind::Project,
                slug: Some("demo"),
            })
            .unwrap();
        let form = CaptureForm {
            kind: crate::event::CaptureKind::Memory,
            title: "Nota".into(),
            content: "# Hola".into(),
            ..Default::default()
        };
        let item = create_item(&storage, "demo", &form).unwrap();
        let patch = EditPatch {
            title: "Nota editada".into(),
            content: "texto".into(),
            expected_revision: item.revision,
            ..Default::default()
        };
        let updated = update_item(&storage, "demo", &item.id, &patch).unwrap();
        assert_eq!(updated.title, "Nota editada");
    }

    #[test]
    fn bootstrap_reports_brains_and_db_path() {
        let dir = tempdir();
        let storage = Storage::open(&dir.join("brain.db")).unwrap();
        storage
            .create_brain(brain_storage::NewBrain {
                name: "Demo",
                description: "",
                kind: brain_core::BrainKind::Project,
                slug: Some("demo"),
            })
            .unwrap();
        let (tx, events) = std::sync::mpsc::channel();
        let cmds = spawn(storage, tx);
        cmds.send(Cmd::Bootstrap {
            default_brain: Some("demo".into()),
        })
        .unwrap();
        match events
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap()
        {
            AppEvent::Bootstrapped {
                brains, db_path, ..
            } => {
                assert_eq!(brains.len(), 1);
                assert!(db_path.is_some());
            }
            _ => panic!("evento inesperado"),
        }
    }

    fn tempdir() -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("brain-tui-test-{}", new_id()));
        std::fs::create_dir_all(&path).unwrap();
        path
    }
}
