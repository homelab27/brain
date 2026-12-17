mod commands;
mod config;

use std::path::PathBuf;

use anyhow::bail;
use brain_core::BrainKind;
use brain_storage::{NewBrain, Storage};
use clap::{CommandFactory, Parser, Subcommand};
use config::Config;

#[derive(Parser)]
#[command(name = "brain", version, about = "Brain: conocimiento local-first")]
struct Cli {
    /// Directorio de datos (por defecto ~/.brain)
    #[arg(long, global = true, env = "BRAIN_HOME")]
    home: Option<PathBuf>,
    /// Brain por defecto para comandos de conocimiento
    #[arg(long = "brain", global = true, env = "BRAIN_DEFAULT")]
    brain_name: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Crea el almacén, la configuración y los directorios
    Init,
    /// Muestra el estado del almacén
    Status,
    /// Crea un brain
    Create {
        name: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long, default_value = "project")]
        kind: String,
        #[arg(long)]
        slug: Option<String>,
    },
    /// Lista los brains activos
    List {
        /// Incluye archivados
        #[arg(long)]
        all: bool,
        /// Salida JSON
        #[arg(long)]
        json: bool,
    },
    /// Muestra un brain por id o slug
    Show {
        brain: String,
        #[arg(long)]
        json: bool,
    },
    /// Cambia el nombre de un brain (el slug se mantiene)
    Rename { brain: String, name: String },
    /// Archiva un brain sin borrar sus datos
    Archive { brain: String },
    /// Elimina un brain y todos sus datos
    Delete {
        brain: String,
        /// Confirma una operación irreversible
        #[arg(long)]
        yes: bool,
    },
    /// Guarda una memoria
    Remember {
        text: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long)]
        tag: Vec<String>,
        #[arg(long, default_value = "manual")]
        source: String,
        #[arg(long)]
        allow_duplicate: bool,
    },
    /// Guarda una decisión
    Decision {
        title: String,
        #[arg(long, default_value = "")]
        rationale: String,
        #[arg(long)]
        alternative: Vec<String>,
        #[arg(long, default_value = "")]
        consequences: String,
        #[arg(long)]
        tag: Vec<String>,
    },
    /// Guarda un descubrimiento
    Discovery {
        title: String,
        #[arg(long, default_value = "")]
        evidence: String,
        #[arg(long, default_value_t = 0.5)]
        confidence: f64,
        #[arg(long)]
        tag: Vec<String>,
    },
    /// Guarda una corrección
    Correction {
        title: String,
        #[arg(long, default_value = "")]
        context: String,
        #[arg(long, default_value = "")]
        solution: String,
        #[arg(long, default_value = "")]
        prevents: String,
        #[arg(long)]
        tag: Vec<String>,
    },
    /// Busca conocimiento con BM25
    Search {
        query: String,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        tag: Vec<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long, default_value = "lexical")]
        mode: String,
        #[arg(long)]
        json: bool,
    },
    /// Gestiona items de conocimiento
    Item {
        #[command(subcommand)]
        command: commands::ItemCommand,
    },
    /// Crea una relación entre items
    Relate {
        source: String,
        target: String,
        #[arg(long, default_value = "related_to")]
        relation: String,
        #[arg(long, default_value_t = 1.0)]
        confidence: f64,
        #[arg(long, default_value = "manual")]
        origin: String,
    },
    /// Lista relaciones de un item
    Relations {
        item: String,
        #[arg(long)]
        json: bool,
    },
    /// Gestiona etiquetas
    Tag {
        #[command(subcommand)]
        command: commands::TagCommand,
    },
    /// Gestiona fuentes
    Source {
        #[command(subcommand)]
        command: commands::SourceCommand,
    },
    /// Gestiona sesiones
    Session {
        #[command(subcommand)]
        command: commands::SessionCommand,
    },
    /// Gestiona la wiki manual
    Wiki {
        #[command(subcommand)]
        command: commands::WikiCommand,
    },
    /// Gestiona Knowledge Cards y su revisión
    Card {
        #[command(subcommand)]
        command: commands::CardCommand,
    },
    /// Consulta revisiones
    Review {
        #[command(subcommand)]
        command: commands::ReviewCommand,
    },
    /// Consulta el grafo de conocimiento
    Graph {
        #[command(subcommand)]
        command: commands::GraphCommand,
    },
    /// Gestiona repositorios de código
    Repo {
        #[command(subcommand)]
        command: commands::RepoCommand,
    },
    /// Escanea un repositorio y actualiza símbolos y chunks
    Scan {
        path: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Busca símbolos de código
    Symbols {
        query: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// Lista archivos indexados
    Files {
        #[arg(long, default_value_t = 50)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// Gestiona el historial de commits
    Commits {
        #[command(subcommand)]
        command: commands::CommitsCommand,
    },
    /// Sincroniza un repositorio git con el índice
    Sync {
        path: Option<PathBuf>,
        #[arg(long, default_value_t = 200)]
        commits: usize,
        #[arg(long)]
        json: bool,
    },
    /// Vigila un repositorio por polling
    Watch {
        path: Option<PathBuf>,
        #[arg(long, default_value_t = 3)]
        interval_sec: u64,
        #[arg(long)]
        once: bool,
    },
    /// Sincroniza periódicamente todos los repositorios
    Daemon {
        #[arg(long, default_value_t = 300)]
        interval_sec: u64,
        #[arg(long)]
        once: bool,
    },
    /// Consulta la cola de trabajos
    Jobs {
        #[command(subcommand)]
        command: commands::JobsCommand,
    },
    /// Configura el servidor MCP en harnesses de agentes
    Agents {
        #[command(subcommand)]
        command: commands::AgentsCommand,
    },
    /// Genera wiki/cards y gestiona jobs de generación
    Generate {
        #[command(subcommand)]
        command: commands::GenerateCommand,
    },
    /// Gestiona embeddings y búsqueda híbrida
    Embeddings {
        #[command(subcommand)]
        command: commands::EmbeddingsCommand,
    },
    /// Estado del motor LLM
    Llm {
        #[command(subcommand)]
        command: commands::LlmCommand,
    },
    /// Diagnóstico de integridad del conocimiento
    Doctor {
        #[command(subcommand)]
        command: commands::DoctorCommand,
    },
    /// Propuestas de mantenimiento del conocimiento
    Curator {
        #[command(subcommand)]
        command: commands::CuratorCommand,
    },
    /// Relaciona automáticamente items existentes usando embeddings
    AutoRelate {
        #[command(subcommand)]
        command: commands::AutoRelateCommand,
    },
    /// Consulta la auditoría
    Audit {
        #[command(subcommand)]
        command: commands::AuditCommand,
    },
    /// Construye y consulta Context Packs
    Context {
        #[command(subcommand)]
        command: commands::ContextCommand,
    },
    /// Abre la interfaz de terminal
    Tui {
        /// Tema: auto, light o dark
        #[arg(long, default_value = "auto")]
        theme: String,
        /// Deshabilita las acciones de escritura
        #[arg(long)]
        read_only: bool,
    },
    /// Sirve el buscador web local de solo lectura
    Web {
        /// Dirección de escucha en loopback
        #[arg(long, default_value = "127.0.0.1:8788")]
        addr: std::net::SocketAddr,
    },
    /// Sirve la API local en loopback
    Serve {
        #[arg(long, default_value = "127.0.0.1:8787")]
        addr: String,
        #[arg(long)]
        token: Option<String>,
    },
    /// Exporta un brain a Markdown o ZIP
    Export {
        out: PathBuf,
        #[arg(long)]
        zip: bool,
    },
    /// Importa Markdown o ZIP
    Import {
        path: PathBuf,
        #[arg(long)]
        allow_duplicate: bool,
    },
    /// Estado y reversión de migraciones
    Migrate {
        #[command(subcommand)]
        command: commands::MigrateCommand,
    },
    /// Crea un backup verificado de la base de datos
    Backup {
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Restaura un backup verificado
    Restore {
        backup: PathBuf,
        #[arg(long)]
        yes: bool,
    },
    /// Inicia el servidor MCP por STDIO
    Mcp {
        /// Sirve MCP sobre HTTP en lugar de STDIO
        #[arg(long)]
        http: bool,
        /// Dirección de escucha para MCP HTTP
        #[arg(long, default_value = "127.0.0.1:7420")]
        bind: String,
        /// Variable de entorno que contiene el token Bearer
        #[arg(long)]
        token_env: Option<String>,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let home = cli.home.unwrap_or_else(default_home);
    let (config, config_path) = Config::load_or_init(&home)?;
    let brain_key = cli
        .brain_name
        .clone()
        .or_else(|| config.default_brain.clone());
    let mut storage = Storage::open(&config.database_path())?;

    match cli.command {
        Command::Init => {
            println!(
                "Brain inicializado en {} (schema v{})",
                config.data_dir.display(),
                storage.schema_version()?
            );
            println!("Config: {}", config_path.display());
        }
        Command::Status => {
            let (total, active) = storage.brain_counts()?;
            println!("Datos: {}", config.data_dir.display());
            println!("Config: {}", config_path.display());
            println!("DB: {}", config.database_path().display());
            println!("Schema: v{}", storage.schema_version()?);
            println!("Brains: {active} activos / {total} totales");
        }
        Command::Create {
            name,
            description,
            kind,
            slug,
        } => {
            let kind = kind.parse::<BrainKind>().map_err(|e| anyhow::anyhow!(e))?;
            let brain = storage.create_brain(NewBrain {
                name: &name,
                description: description.as_deref().unwrap_or(""),
                kind,
                slug: slug.as_deref(),
            })?;
            println!("Brain creado: {} ({})", brain.slug, brain.id);
        }
        Command::List { all, json } => {
            let brains = storage.list_brains(all)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&brains)?);
            } else if brains.is_empty() {
                println!("No hay brains.");
            } else {
                println!("{:<20} {:<28} {:<16} STATUS", "SLUG", "NAME", "KIND");
                for brain in brains {
                    println!(
                        "{:<20} {:<28} {:<16} {}",
                        brain.slug,
                        brain.name,
                        brain.kind.as_str(),
                        brain.status.as_str()
                    );
                }
            }
        }
        Command::Show { brain, json } => {
            let brain = storage.get_brain(&brain)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&brain)?);
            } else {
                println!("id: {}", brain.id);
                println!("slug: {}", brain.slug);
                println!("name: {}", brain.name);
                println!("description: {}", brain.description);
                println!("kind: {}", brain.kind);
                println!("status: {}", brain.status);
                println!("settings: {}", serde_json::to_string(&brain.settings)?);
                println!("created_at: {}", brain.created_at);
                println!("updated_at: {}", brain.updated_at);
            }
        }
        Command::Rename { brain, name } => {
            let brain = storage.rename_brain(&brain, &name)?;
            println!("Brain renombrado: {} -> {}", brain.slug, brain.name);
        }
        Command::Archive { brain } => {
            let brain = storage.archive_brain(&brain)?;
            println!("Brain archivado: {} ({})", brain.slug, brain.status);
        }
        Command::Delete { brain, yes } => {
            if !yes {
                bail!("confirmación requerida: repite con --yes para eliminar '{brain}'");
            }
            storage.delete_brain(&brain)?;
            println!("Brain eliminado: {brain}");
        }
        Command::Remember {
            text,
            title,
            summary,
            tag,
            source,
            allow_duplicate,
        } => {
            let brain = require_brain(&brain_key)?;
            let auto_relate = config.auto_relate_options();
            commands::remember(
                &storage,
                &brain,
                commands::RememberInput {
                    text,
                    title,
                    summary,
                    tags: tag,
                    source,
                    allow_duplicate,
                },
                auto_relate.as_ref(),
            )?;
        }
        Command::Decision {
            title,
            rationale,
            alternative,
            consequences,
            tag,
        } => {
            let brain = require_brain(&brain_key)?;
            let auto_relate = config.auto_relate_options();
            commands::decision(
                &storage,
                &brain,
                &title,
                &rationale,
                alternative,
                &consequences,
                tag,
                auto_relate.as_ref(),
            )?;
        }
        Command::Discovery {
            title,
            evidence,
            confidence,
            tag,
        } => {
            let brain = require_brain(&brain_key)?;
            let auto_relate = config.auto_relate_options();
            commands::discovery(
                &storage,
                &brain,
                &title,
                &evidence,
                confidence,
                tag,
                auto_relate.as_ref(),
            )?;
        }
        Command::Correction {
            title,
            context,
            solution,
            prevents,
            tag,
        } => {
            let brain = require_brain(&brain_key)?;
            let auto_relate = config.auto_relate_options();
            commands::correction(
                &storage,
                &brain,
                &title,
                &context,
                &solution,
                &prevents,
                tag,
                auto_relate.as_ref(),
            )?;
        }
        Command::Search {
            query,
            kind,
            status,
            tag,
            limit,
            mode,
            json,
        } => {
            let brain = require_brain(&brain_key)?;
            commands::search(
                &storage,
                &brain,
                commands::SearchInput {
                    query,
                    kind,
                    status,
                    tags: tag,
                    limit,
                    json,
                    mode,
                },
                &config.embeddings,
            )?;
        }
        Command::Item { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_item(&storage, &brain, command)?;
        }
        Command::Relate {
            source,
            target,
            relation,
            confidence,
            origin,
        } => {
            let brain = require_brain(&brain_key)?;
            commands::relate(
                &storage, &brain, &source, &target, &relation, confidence, &origin,
            )?;
        }
        Command::Relations { item, json } => {
            let brain = require_brain(&brain_key)?;
            commands::relations(&storage, &brain, &item, json)?;
        }
        Command::Tag { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_tag(&storage, &brain, command)?;
        }
        Command::Source { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_source(&storage, &brain, command)?;
        }
        Command::Session { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_session(&storage, &brain, command)?;
        }
        Command::Wiki { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_wiki(&storage, &brain, command)?;
        }
        Command::Card { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_card(&storage, &brain, command)?;
        }
        Command::Review { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_review(&storage, &brain, command)?;
        }
        Command::Graph { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_graph(&storage, &brain, command)?;
        }
        Command::Repo { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_repo(&storage, &brain, command)?;
        }
        Command::Scan { path, json } => {
            let brain = require_brain(&brain_key)?;
            commands::run_scan(&storage, &brain, path, json)?;
        }
        Command::Symbols { query, limit, json } => {
            let brain = require_brain(&brain_key)?;
            commands::run_symbols(&storage, &brain, &query, limit, json)?;
        }
        Command::Files { limit, json } => {
            let brain = require_brain(&brain_key)?;
            commands::run_files(&storage, &brain, limit, json)?;
        }
        Command::Commits { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_commits(&storage, &brain, command)?;
        }
        Command::Sync {
            path,
            commits,
            json,
        } => {
            let brain = require_brain(&brain_key)?;
            commands::run_sync(&storage, &brain, path, commits, json)?;
        }
        Command::Watch {
            path,
            interval_sec,
            once,
        } => {
            let brain = require_brain(&brain_key)?;
            commands::run_watch(&storage, &brain, path, interval_sec, once)?;
        }
        Command::Daemon { interval_sec, once } => {
            let brain = require_brain(&brain_key)?;
            commands::run_daemon(&storage, &brain, interval_sec, once)?;
        }
        Command::Jobs { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_jobs(&storage, &brain, command)?;
        }
        Command::Agents { command } => {
            commands::run_agents(command, brain_key.as_deref(), &config.data_dir, &storage)?;
        }
        Command::Generate { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_generate(&storage, &brain, command, &config.llm)?;
        }
        Command::Embeddings { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_embeddings(&storage, &brain, command, &config.embeddings)?;
        }
        Command::Llm { command } => {
            commands::run_llm(&config.llm, command)?;
        }
        Command::Doctor { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_doctor(&storage, &brain, command)?;
        }
        Command::Curator { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_curator(&storage, &brain, command)?;
        }
        Command::AutoRelate { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_auto_relate(&storage, &brain, command, &config)?;
        }
        Command::Audit { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_audit(&storage, &brain, command)?;
        }
        Command::Context { command } => {
            let brain = require_brain(&brain_key)?;
            commands::run_context(&storage, &brain, command)?;
        }
        Command::Tui { theme, read_only } => {
            let preference = brain_tui::ThemePreference::parse(&theme)
                .ok_or_else(|| anyhow::anyhow!("tema inválido: '{theme}' (auto|light|dark)"))?;
            brain_tui::run(
                storage,
                brain_tui::TuiOptions::new(brain_key.clone(), preference, read_only),
            )?;
        }
        Command::Serve { addr, token } => {
            let auto_relate = config.auto_relate_options();
            commands::serve(
                config.database_path(),
                &config.data_dir,
                brain_key.clone(),
                &addr,
                token,
                auto_relate,
            )?;
        }
        Command::Web { addr } => {
            drop(storage);
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?
                .block_on(brain_api::serve_web_with_help(
                    config.database_path(),
                    brain_key,
                    addr,
                    web_command_help(),
                ))?;
        }
        Command::Export { out, zip } => {
            let brain = require_brain(&brain_key)?;
            commands::export(&storage, &brain, &out, zip)?;
        }
        Command::Import {
            path,
            allow_duplicate,
        } => {
            let report = commands::import(&storage, &path, brain_key.as_deref(), allow_duplicate)?;
            println!(
                "Importados: {}; omitidos: {}",
                report.imported,
                report.skipped.len()
            );
            for skipped in report.skipped {
                println!("  {skipped}");
            }
        }
        Command::Migrate { command } => {
            commands::run_migrate(
                &storage,
                &config.data_dir.join("backups"),
                config.backup_retention_days,
                command,
            )?;
        }
        Command::Backup { out } => {
            let backups = config.data_dir.join("backups");
            commands::backup(&storage, &backups, out, config.backup_retention_days)?;
        }
        Command::Restore { backup, yes } => {
            let backups = config.data_dir.join("backups");
            commands::restore(&mut storage, &backup, &backups, yes)?;
        }
        Command::Mcp {
            http,
            bind,
            token_env,
        } => {
            let embeddings = brain_mcp::EmbeddingsOptions::from_parts(
                &config.embeddings.mode,
                &config.embeddings.model,
                &config.embeddings.base_url,
                &config.embeddings.api_key_env,
                config.embeddings.dimensions,
            );
            let auto_relate = config.auto_relate_options();
            if http {
                let env_name = token_env.unwrap_or_else(|| "BRAIN_MCP_TOKEN".to_string());
                let token = std::env::var(&env_name).map_err(|_| {
                    anyhow::anyhow!("define {env_name} con el token Bearer requerido por MCP HTTP")
                })?;
                if token.trim().is_empty() {
                    anyhow::bail!("el token de MCP HTTP no puede estar vacío");
                }
                let addr: std::net::SocketAddr = bind
                    .parse()
                    .map_err(|_| anyhow::anyhow!("dirección inválida para --bind: {bind}"))?;
                brain_mcp::serve_http_with_auto_relate(
                    config.database_path(),
                    brain_key.clone(),
                    embeddings,
                    auto_relate,
                    addr,
                    token,
                )?;
            } else {
                brain_mcp::serve_with_auto_relate(
                    config.database_path(),
                    brain_key.clone(),
                    embeddings,
                    auto_relate,
                )?;
            }
        }
    }
    Ok(())
}

fn web_command_help() -> Vec<brain_api::CommandHelp> {
    fn prepare(command: clap::Command) -> clap::Command {
        command
            .color(clap::ColorChoice::Never)
            .mut_args(|arg| arg.hide_env_values(true))
            .mut_subcommands(prepare)
    }

    fn collect(command: &mut clap::Command, reference: &mut Vec<brain_api::CommandHelp>) {
        reference.push(brain_api::CommandHelp {
            command: command.get_bin_name().unwrap_or(command.get_name()).into(),
            help: command.render_long_help().to_string(),
        });
        for child in command.get_subcommands_mut() {
            if child.get_name() != "help" && !child.is_hide_set() {
                collect(child, reference);
            }
        }
    }

    let mut command = prepare(Cli::command());
    command.build();
    let mut reference = Vec::new();
    collect(&mut command, &mut reference);
    reference
}

fn require_brain(value: &Option<String>) -> anyhow::Result<String> {
    value.clone().ok_or_else(|| {
        anyhow::anyhow!("indica --brain <slug> o define default_brain en config.toml")
    })
}

fn default_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".brain")
}
