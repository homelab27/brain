use brain_core::{ItemStatus, KnowledgeType, Priority, RelationOrigin, RelationType};
use brain_storage::{NewBrain, NewItem, Storage};

fn setup() -> Storage {
    let storage = Storage::open_in_memory().unwrap();
    storage.create_brain(NewBrain::new("Demo")).unwrap();
    storage
}

fn memory(storage: &Storage, title: &str, content: &str) -> brain_core::KnowledgeItem {
    storage
        .create_item("demo", NewItem::new(KnowledgeType::Memory, title, content))
        .unwrap()
}

#[test]
fn doctor_detects_integrity_rules() {
    let storage = setup();
    let first = memory(&storage, "Dup one", "contenido duplicado");
    let mut second = NewItem::new(KnowledgeType::Memory, "Dup two", "contenido duplicado");
    second.allow_duplicate = true;
    storage.create_item("demo", second).unwrap();

    storage
        .create_item("demo", {
            let mut card = NewItem::new(KnowledgeType::Card, "Critical rule", "regla");
            card.card_type = Some("constraint");
            card.priority = Some(Priority::Critical);
            card
        })
        .unwrap();

    let decision = storage
        .create_item(
            "demo",
            NewItem::new(KnowledgeType::Decision, "Decision", "elegimos X"),
        )
        .unwrap();
    assert_eq!(decision.status, ItemStatus::Accepted);

    storage.add_item_tag("demo", &first.id, "temporal").unwrap();
    storage
        .remove_item_tag("demo", &first.id, "temporal")
        .unwrap();

    let third = memory(&storage, "Third", "otra memoria");
    storage
        .add_relation(
            "demo",
            &first.id,
            &third.id,
            RelationType::RelatedTo,
            1.0,
            RelationOrigin::Manual,
        )
        .unwrap();
    storage
        .add_relation(
            "demo",
            &third.id,
            &first.id,
            RelationType::Documents,
            1.0,
            RelationOrigin::Manual,
        )
        .unwrap();

    let report = storage.run_doctor("demo").unwrap();
    let rules: Vec<&str> = report
        .findings
        .iter()
        .map(|finding| finding.rule_id.as_str())
        .collect();
    assert!(rules.contains(&"DUPLICATE_KNOWLEDGE"));
    assert!(rules.contains(&"UNVERIFIED_CRITICAL"));
    assert!(rules.contains(&"MISSING_SOURCE"));
    assert!(rules.contains(&"EMPTY_TAG"));
    assert!(rules.contains(&"CIRCULAR_REFERENCE"));

    let latest = storage.latest_doctor_report("demo").unwrap();
    assert_eq!(latest.id, report.id);
    assert!(latest.findings.len() >= 5);
}

#[test]
fn curator_applies_rejects_and_reverts_proposals() {
    let storage = setup();
    let first = memory(&storage, "Dup one", "contenido duplicado");
    let mut second = NewItem::new(KnowledgeType::Memory, "Dup two", "contenido duplicado");
    second.allow_duplicate = true;
    let second = storage.create_item("demo", second).unwrap();

    let mut other = NewItem::new(KnowledgeType::Memory, "Dup three", "otro duplicado");
    other.allow_duplicate = true;
    memory(&storage, "Dup four", "otro duplicado");
    storage.create_item("demo", other).unwrap();

    let tagged_a = memory(&storage, "Tagged A", "contenido A");
    let tagged_b = memory(&storage, "Tagged B", "contenido B");
    storage
        .add_item_tag("demo", &tagged_a.id, "shared")
        .unwrap();
    storage
        .add_item_tag("demo", &tagged_b.id, "shared")
        .unwrap();

    let proposals = storage.run_curator("demo").unwrap();
    assert!(proposals.iter().any(|proposal| proposal.kind == "merge"));
    assert!(proposals.iter().any(|proposal| proposal.kind == "relate"));

    let merge = proposals
        .iter()
        .find(|proposal| proposal.kind == "merge")
        .unwrap()
        .clone();
    let primary = merge.item_id.clone().unwrap();
    let duplicates: Vec<String> = merge
        .evidence
        .get("duplicates")
        .and_then(|value| value.as_array())
        .unwrap()
        .iter()
        .filter_map(|value| value.as_str().map(str::to_string))
        .collect();
    let duplicate = duplicates
        .iter()
        .find(|id| **id != primary)
        .unwrap()
        .clone();

    let applied = storage
        .apply_curator_proposal("demo", &merge.id, Some("test"))
        .unwrap();
    assert_eq!(applied.status, "applied");
    assert_eq!(
        storage.get_item("demo", &duplicate).unwrap().status,
        ItemStatus::Archived
    );
    assert_eq!(storage.item_relations("demo", &primary).unwrap().len(), 1);

    let reverted = storage
        .revert_curator_proposal("demo", &merge.id, Some("test"))
        .unwrap();
    assert_eq!(reverted.status, "reverted");
    assert_eq!(
        storage.get_item("demo", &duplicate).unwrap().status,
        ItemStatus::Active
    );
    assert!(storage.item_relations("demo", &primary).unwrap().is_empty());

    let relate = proposals
        .iter()
        .find(|proposal| proposal.kind == "relate")
        .unwrap()
        .clone();
    storage
        .apply_curator_proposal("demo", &relate.id, Some("test"))
        .unwrap();
    assert_eq!(
        storage.item_relations("demo", &tagged_a.id).unwrap().len(),
        1
    );
    storage
        .revert_curator_proposal("demo", &relate.id, Some("test"))
        .unwrap();
    assert!(
        storage
            .item_relations("demo", &tagged_a.id)
            .unwrap()
            .is_empty()
    );

    let second_merge = proposals
        .iter()
        .filter(|proposal| proposal.kind == "merge")
        .nth(1);
    if let Some(proposal) = second_merge {
        let rejected = storage
            .reject_curator_proposal("demo", &proposal.id, Some("test"), "no aplica")
            .unwrap();
        assert_eq!(rejected.status, "rejected");
    }

    let events = storage.list_audit_events("demo", 20).unwrap();
    assert!(events.iter().any(|event| event.action == "curator.apply"));
    assert!(events.iter().any(|event| event.action == "curator.revert"));

    let _ = (first.id, second.id);
}
