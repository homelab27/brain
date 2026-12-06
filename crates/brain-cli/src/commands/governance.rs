use anyhow::Result;
use brain_core::{CuratorProposal, DoctorReport};
use brain_storage::Storage;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum DoctorCommand {
    Run {
        #[arg(long)]
        json: bool,
    },
    Latest {
        #[arg(long)]
        json: bool,
    },
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
pub enum CuratorCommand {
    Run {
        #[arg(long)]
        json: bool,
    },
    List {
        #[arg(long)]
        status: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    Apply {
        id: String,
        #[arg(long)]
        by: Option<String>,
    },
    Reject {
        id: String,
        #[arg(long)]
        by: Option<String>,
        #[arg(long, default_value = "")]
        notes: String,
    },
    Revert {
        id: String,
        #[arg(long)]
        by: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum AuditCommand {
    List {
        #[arg(long, default_value_t = 30)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
}

pub fn run_doctor(storage: &Storage, brain: &str, command: DoctorCommand) -> Result<()> {
    let (report, json) = match command {
        DoctorCommand::Run { json } => (storage.run_doctor(brain)?, json),
        DoctorCommand::Latest { json } => (storage.latest_doctor_report(brain)?, json),
        DoctorCommand::Show { id, json } => (storage.get_doctor_report(brain, &id)?, json),
    };
    output_report(&report, json)
}

pub fn run_curator(storage: &Storage, brain: &str, command: CuratorCommand) -> Result<()> {
    match command {
        CuratorCommand::Run { json } => {
            let proposals = storage.run_curator(brain)?;
            output_proposals(&proposals, json)?;
        }
        CuratorCommand::List {
            status,
            limit,
            json,
        } => {
            let proposals = storage.list_curator_proposals(brain, status.as_deref(), limit)?;
            output_proposals(&proposals, json)?;
        }
        CuratorCommand::Apply { id, by } => {
            let proposal = storage.apply_curator_proposal(brain, &id, by.as_deref())?;
            println!("Propuesta aplicada: {} ({})", proposal.id, proposal.status);
        }
        CuratorCommand::Reject { id, by, notes } => {
            let proposal = storage.reject_curator_proposal(brain, &id, by.as_deref(), &notes)?;
            println!("Propuesta rechazada: {} ({})", proposal.id, proposal.status);
        }
        CuratorCommand::Revert { id, by } => {
            let proposal = storage.revert_curator_proposal(brain, &id, by.as_deref())?;
            println!("Propuesta revertida: {} ({})", proposal.id, proposal.status);
        }
    }
    Ok(())
}

pub fn run_audit(storage: &Storage, brain: &str, command: AuditCommand) -> Result<()> {
    match command {
        AuditCommand::List { limit, json } => {
            let events = storage.list_audit_events(brain, limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&events)?);
            } else if events.is_empty() {
                println!("No hay eventos de auditoría.");
            } else {
                for event in events {
                    println!(
                        "{}  {:<16} {:<18} {}  {}",
                        event.created_at,
                        event.action,
                        event.object_type,
                        event.object_id.unwrap_or_default(),
                        event.actor.unwrap_or_default()
                    );
                }
            }
        }
    }
    Ok(())
}

fn output_report(report: &DoctorReport, json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(report)?);
        return Ok(());
    }
    println!(
        "Doctor {} · estado {} · hallazgos: {}",
        report.id,
        report.status,
        report.findings.len()
    );
    for finding in &report.findings {
        println!(
            "  [{}] {:<20} {}{}",
            finding.severity,
            finding.rule_id,
            finding.message,
            finding
                .item_id
                .as_deref()
                .map(|id| format!(" ({id})"))
                .unwrap_or_default()
        );
    }
    Ok(())
}

fn output_proposals(proposals: &[CuratorProposal], json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(proposals)?);
        return Ok(());
    }
    if proposals.is_empty() {
        println!("No hay propuestas.");
        return Ok(());
    }
    for proposal in proposals {
        println!(
            "{}  {:<8} {:<9} {}",
            proposal.id, proposal.kind, proposal.status, proposal.diff
        );
    }
    Ok(())
}
