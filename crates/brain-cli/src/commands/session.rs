use anyhow::Result;
use brain_core::{SessionStatus, SessionSummaryInput};
use brain_storage::Storage;
use clap::Subcommand;

use super::parse_value;

#[derive(Subcommand)]
pub enum SessionCommand {
    Start {
        #[arg(long)]
        goal: String,
        #[arg(long)]
        agent: Option<String>,
        #[arg(long)]
        client: Option<String>,
    },
    Event {
        id: String,
        #[arg(long)]
        kind: String,
        #[arg(long, default_value = "{}")]
        data: String,
    },
    Close {
        id: String,
        #[arg(long)]
        goal: Option<String>,
        #[arg(long)]
        done: Vec<String>,
        #[arg(long)]
        discovered: Vec<String>,
        #[arg(long)]
        decided: Vec<String>,
        #[arg(long)]
        pending: Vec<String>,
        #[arg(long, default_value = "")]
        notes: String,
    },
    List {
        #[arg(long)]
        status: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
}

pub fn run_session(storage: &Storage, brain: &str, command: SessionCommand) -> Result<()> {
    match command {
        SessionCommand::Start {
            goal,
            agent,
            client,
        } => {
            let session =
                storage.start_session(brain, &goal, agent.as_deref(), client.as_deref())?;
            println!("Sesión iniciada: {} ({})", session.id, session.status);
        }
        SessionCommand::Event { id, kind, data } => {
            let payload: serde_json::Value = serde_json::from_str(&data)?;
            let event = storage.add_session_event(&id, &kind, payload)?;
            println!("Evento #{} registrado ({})", event.seq, event.kind);
        }
        SessionCommand::Close {
            id,
            goal,
            done,
            discovered,
            decided,
            pending,
            notes,
        } => {
            let summary = storage.close_session(
                &id,
                SessionSummaryInput {
                    goal: goal.unwrap_or_default(),
                    done,
                    discovered,
                    decided,
                    pending,
                    notes,
                },
            )?;
            println!(
                "Sesión cerrada: {} (resumen {}; {} hechos, {} pendientes)",
                summary.session_id,
                summary.id,
                summary.done.len(),
                summary.pending.len()
            );
        }
        SessionCommand::List {
            status,
            limit,
            json,
        } => {
            let status: Option<SessionStatus> =
                status.map(|value| parse_value(&value)).transpose()?;
            let sessions = storage.list_sessions(brain, status, limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&sessions)?);
            } else if sessions.is_empty() {
                println!("No hay sesiones.");
            } else {
                for session in sessions {
                    println!(
                        "{}  {:<7} {:<24} {}",
                        session.id, session.status, session.started_at, session.goal
                    );
                }
            }
        }
        SessionCommand::Show { id, json } => {
            let session = storage.get_session(&id)?;
            let summaries = storage.session_summaries(&id)?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "session": session,
                        "summaries": summaries,
                    }))?
                );
            } else {
                println!("id: {}", session.id);
                println!("estado: {}", session.status);
                println!("objetivo: {}", session.goal);
                println!("agente: {}", session.agent.as_deref().unwrap_or(""));
                println!("cliente: {}", session.client.as_deref().unwrap_or(""));
                println!("inicio: {}", session.started_at);
                println!("cierre: {}", session.closed_at.as_deref().unwrap_or(""));
                if let Some(summary) = session.summary {
                    println!("resumen: {summary}");
                }
                for summary in summaries {
                    println!("\nresumen {}", summary.id);
                    print_list("hecho", &summary.done);
                    print_list("descubierto", &summary.discovered);
                    print_list("decidido", &summary.decided);
                    print_list("pendiente", &summary.pending);
                    if !summary.notes.is_empty() {
                        println!("notas: {}", summary.notes);
                    }
                }
            }
        }
    }
    Ok(())
}

fn print_list(label: &str, values: &[String]) {
    for value in values {
        println!("  {label}: {value}");
    }
}
