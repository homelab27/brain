mod rules;

use brain_core::{BrainError, DoctorFinding, DoctorReport, new_id};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

use crate::{Storage, storage_err};

pub(crate) struct DraftFinding {
    pub rule_id: &'static str,
    pub severity: &'static str,
    pub item_id: Option<String>,
    pub message: String,
    pub evidence: Value,
    pub proposal: Value,
    pub confidence: f64,
    pub requires_approval: bool,
}

impl DraftFinding {
    pub(crate) fn new(
        rule_id: &'static str,
        severity: &'static str,
        message: String,
        evidence: Value,
    ) -> Self {
        Self {
            rule_id,
            severity,
            item_id: None,
            message,
            evidence,
            proposal: json!({}),
            confidence: 1.0,
            requires_approval: false,
        }
    }
}

impl Storage {
    pub fn run_doctor(&self, brain_key: &str) -> Result<DoctorReport, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let report_id = new_id();
        self.connection()
            .execute(
                "INSERT INTO doctor_reports (id, brain_id, status, stats)
                 VALUES (?1, ?2, 'running', '{}')",
                params![report_id, brain_id],
            )
            .map_err(storage_err)?;

        let findings = rules::collect(self, &brain_id)?;
        let tx = self
            .connection()
            .unchecked_transaction()
            .map_err(storage_err)?;
        for finding in &findings {
            tx.execute(
                "INSERT INTO doctor_findings
                 (id, report_id, rule_id, severity, item_id, message, evidence, proposal,
                  confidence, requires_approval, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'open')",
                params![
                    new_id(),
                    report_id,
                    finding.rule_id,
                    finding.severity,
                    finding.item_id,
                    finding.message,
                    finding.evidence.to_string(),
                    finding.proposal.to_string(),
                    finding.confidence,
                    i64::from(finding.requires_approval)
                ],
            )
            .map_err(storage_err)?;
        }
        let critical = findings
            .iter()
            .filter(|finding| finding.severity == "critical")
            .count();
        let warnings = findings
            .iter()
            .filter(|finding| finding.severity == "warning")
            .count();
        let stats = json!({
            "findings": findings.len(),
            "critical": critical,
            "warnings": warnings
        });
        tx.execute(
            "UPDATE doctor_reports SET status = 'completed', stats = ?1,
             finished_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
            params![stats.to_string(), report_id],
        )
        .map_err(storage_err)?;
        tx.commit().map_err(storage_err)?;
        self.get_doctor_report(brain_key, &report_id)
    }

    pub fn get_doctor_report(&self, brain_key: &str, id: &str) -> Result<DoctorReport, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let row = self
            .connection()
            .query_row(
                "SELECT id, status, stats, started_at, finished_at FROM doctor_reports
                 WHERE id = ?1 AND brain_id = ?2",
                params![id, brain_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?,
                    ))
                },
            )
            .optional()
            .map_err(storage_err)?;
        let (id, status, stats, started_at, finished_at) =
            row.ok_or_else(|| BrainError::NotFound(format!("informe doctor '{id}'")))?;
        let mut stmt = self
            .connection()
            .prepare(
                "SELECT id, rule_id, severity, item_id, message, evidence, proposal,
                        confidence, requires_approval, status
                 FROM doctor_findings WHERE report_id = ?1
                 ORDER BY CASE severity WHEN 'critical' THEN 0 WHEN 'warning' THEN 1 ELSE 2 END,
                          rule_id",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query(params![id]).map_err(storage_err)?;
        let mut findings = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let evidence: String = row.get(5).map_err(storage_err)?;
            let proposal: String = row.get(6).map_err(storage_err)?;
            findings.push(DoctorFinding {
                id: row.get(0).map_err(storage_err)?,
                rule_id: row.get(1).map_err(storage_err)?,
                severity: row.get(2).map_err(storage_err)?,
                item_id: row.get(3).map_err(storage_err)?,
                message: row.get(4).map_err(storage_err)?,
                evidence: serde_json::from_str(&evidence).unwrap_or(Value::Null),
                proposal: serde_json::from_str(&proposal).unwrap_or(Value::Null),
                confidence: row.get(7).map_err(storage_err)?,
                requires_approval: row.get::<_, i64>(8).map_err(storage_err)? != 0,
                status: row.get(9).map_err(storage_err)?,
            });
        }
        Ok(DoctorReport {
            id,
            status,
            stats: serde_json::from_str(&stats).unwrap_or(Value::Null),
            findings,
            started_at,
            finished_at,
        })
    }

    pub fn latest_doctor_report(&self, brain_key: &str) -> Result<DoctorReport, BrainError> {
        let brain_id = self.resolve_brain_id(brain_key)?;
        let id: Option<String> = self
            .connection()
            .query_row(
                "SELECT id FROM doctor_reports WHERE brain_id = ?1
                 ORDER BY started_at DESC LIMIT 1",
                params![brain_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        let id = id.ok_or_else(|| BrainError::NotFound("sin informes doctor".into()))?;
        self.get_doctor_report(brain_key, &id)
    }
}
