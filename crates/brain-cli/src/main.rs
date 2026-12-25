mod config;
mod update;

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, IsTerminal, Read, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use brain_core::BrainError;
use brain_storage::page::render_page;
use brain_storage::{
    BrainRepo, BrainStore, Page, PageFilter, Relation, SearchOptions, export_legacy, init_brain_dir,
};
use clap::{CommandFactory, Parser, Subcommand};
use config::Config;
use serde_json::json;
use serde_yaml_ng::Value;

#[derive(Parser)]
#[command(name = "brain", version, about = "Brain: wiki markdown local-first")]
struct Cli {
    /// Directorio de datos (por defecto ~/.brain)
    #[arg(long, global = true, env = "BRAIN_HOME")]
    home: Option<PathBuf>,
    /// Cerebro a usar (slug o nombre)
    #[arg(long = "brain", global = true, env = "BRAIN_DEFAULT")]
    brain_name: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)] // clap derive: variantes con muchos flags, sin hot path
enum Command {
    /// Inicializa ~/.brain (configuración y directorio de cerebros)
    Init,
    /// Crea un cerebro markdown en un repo git
    Create {
        name: String,
        #[arg(long)]
        slug: Option<String>,
        #[arg(long, default_value = "project")]
        kind: String,
        #[arg(long, default_value = "")]
        description: String,
        /// Directorio alternativo para el repo del cerebro
        #[arg(long)]
        path: Option<PathBuf>,
        /// No ejecutar git init
        #[arg(long)]
        no_git: bool,
    },
    /// Lista cerebros activos
    List {
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Muestra un cerebro por slug o nombre
    Show {
        brain: String,
        #[arg(long)]
        json: bool,
    },
    /// Cambia el nombre visible de un cerebro
    Rename { brain: String, name: String },
    /// Archiva o reactiva un cerebro
    Archive {
        brain: String,
        /// Reactiva en lugar de archivar
        #[arg(long)]
        undo: bool,
    },
    /// Guarda una memoria
    Remember {
        text: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    /// Guarda una decisión técnica
    Decision {
        title: String,
        #[arg(long, alias = "context", default_value = "")]
        rationale: String,
        #[arg(long = "alternative")]
        alternatives: Vec<String>,
        #[arg(long, default_value = "")]
        consequences: String,
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    /// Guarda un descubrimiento con evidencia y confianza
    Discovery {
        title: String,
        #[arg(long, default_value = "")]
        evidence: String,
        #[arg(long, default_value_t = 0.5)]
        confidence: f64,
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    /// Guarda una corrección con contexto y solución
    Correction {
        title: String,
        #[arg(long, default_value = "")]
        context: String,
        #[arg(long, default_value = "")]
        solution: String,
        #[arg(long, default_value = "")]
        prevents: String,
        #[arg(long = "tag")]
        tags: Vec<String>,
    },
    /// Muestra una página por id
    Get {
        item: String,
        #[arg(long)]
        json: bool,
    },
    /// Lista páginas del cerebro
    Items {
        #[arg(long, alias = "type")]
        kind: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long = "tag")]
        tags: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// Edita una página existente
    Edit {
        /// Página a editar
        item: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long)]
        content: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long = "tag")]
        tags: Vec<String>,
        #[arg(long = "add-tag")]
        add_tags: Vec<String>,
        #[arg(long = "remove-tag")]
        remove_tags: Vec<String>,
        /// Añade relación: target o tipo:target
        #[arg(long = "relate")]
        relate: Vec<String>,
        #[arg(long)]
        rationale: Option<String>,
        #[arg(long = "alternative")]
        alternatives: Vec<String>,
        #[arg(long)]
        consequences: Option<String>,
        #[arg(long)]
        context: Option<String>,
        #[arg(long)]
        solution: Option<String>,
        #[arg(long)]
        prevents: Option<String>,
        #[arg(long)]
        confidence: Option<f64>,
    },
    /// Auto-actualiza el binario desde GitHub Releases
    Update {
        /// Solo comprueba la última release; no descarga ni instala (exit 10 si hay novedad)
        #[arg(long)]
        check: bool,
        /// Instala sin pedir confirmación
        #[arg(long)]
        yes: bool,
        /// Repositorio de releases (propietario/nombre)
        #[arg(long)]
        repo: Option<String>,
        /// Segundos de timeout de red
        #[arg(long)]
        timeout: Option<u64>,
        /// Ruta del binario destino (por defecto, el ejecutable en uso)
        #[arg(long)]
        to: Option<PathBuf>,
        /// URL base alternativa de la API de releases (tests y mirrors)
        #[arg(long, hide = true)]
        base_url: Option<String>,
    },
    /// Instala o lista las skills de Brain embebidas (brain, brain-retomar, brain-cerrar)
    Skills {
        #[command(subcommand)]
        action: SkillsAction,
    },
    /// Busca con el índice FTS derivado (BM25)
    Search {
        query: String,
        #[arg(long, alias = "type")]
        kind: Option<String>,
        #[arg(long)]
        status: Option<String>,
        #[arg(long = "tag")]
        tags: Vec<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// Chequea la salud del cerebro y del almacén
    Doctor {
        #[arg(long)]
        json: bool,
        /// Repara hallazgos seguros e idempotentes antes de comprobar
        #[arg(long)]
        fix: bool,
    },
    /// Reconstruye el índice FTS desde el markdown
    Reindex,
    /// Muestra el historial git de una página
    History {
        item: String,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Muestra el diff de una revisión
        #[arg(long)]
        diff: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Lista páginas que enlazan a una página
    Links {
        item: String,
        #[arg(long)]
        json: bool,
    },
    /// Imprime contexto acotado: índice + log reciente + última sesión
    Context {
        /// Tarea o motivo de la sesión
        task: Option<String>,
        #[arg(long, default_value_t = 3000)]
        budget: usize,
    },
    /// Gestiona sesiones de trabajo
    Session {
        #[command(subcommand)]
        command: SessionCommand,
    },
    /// Hook de sesión para harnesses (start|stop)
    Hook {
        #[arg(default_value = "start")]
        event: String,
        #[arg(long, default_value = "claude")]
        format: String,
        #[arg(long, default_value_t = 3000)]
        budget: usize,
    },
    /// Servidor MCP sobre STDIO
    Mcp {
        /// Ignora --brain y default_brain: cada llamada debe indicar brain
        #[arg(long)]
        no_default_brain: bool,
    },
    /// Buscador web local de solo lectura
    Web {
        #[arg(long, default_value = "127.0.0.1:8788")]
        addr: SocketAddr,
    },
    /// Exporta una base SQLite legada (v1.x) a cerebros markdown
    Export {
        #[arg(long)]
        db: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        no_git: bool,
    },
    /// Importa ficheros Markdown externos como páginas
    Import {
        path: PathBuf,
        /// Tipo de página (por defecto memory, o el del frontmatter)
        #[arg(long)]
        kind: Option<String>,
        /// Cerebro destino (existente o nuevo); por defecto el cerebro abierto
        #[arg(long)]
        into: Option<PathBuf>,
        /// Lista lo que se importaría sin escribir nada
        #[arg(long)]
        dry_run: bool,
    },
    /// Sincroniza el cerebro con un remote git del usuario
    Sync {
        /// URL del remote origin (lo añade o actualiza)
        #[arg(long)]
        remote: Option<String>,
        /// Hace push (por defecto si no se indica --pull)
        #[arg(long)]
        push: bool,
        /// Hace pull antes de empujar
        #[arg(long)]
        pull: bool,
        /// Mensaje del commit de sincronización
        #[arg(long)]
        message: Option<String>,
    },
}

#[derive(Subcommand)]
enum SessionCommand {
    /// Abre una sesión con un objetivo
    Start { goal: String },
    /// Añade un resumen a la sesión más reciente
    Summary {
        text: Option<String>,
        #[arg(long)]
        session: Option<String>,
        #[arg(long = "done")]
        done: Vec<String>,
        #[arg(long = "discovered")]
        discovered: Vec<String>,
        #[arg(long = "decided")]
        decided: Vec<String>,
        #[arg(long = "pending")]
        pending: Vec<String>,
        #[arg(long, default_value = "")]
        notes: String,
        /// Marca la sesión como archivada
        #[arg(long)]
        close: bool,
    },
}

#[derive(Subcommand)]
enum SkillsAction {
    /// Instala las skills embebidas a nivel de usuario o de proyecto
    Install {
        /// Nivel: user (home del usuario) o project (directorio actual)
        #[arg(long, value_parser = ["user", "project"])]
        scope: Option<String>,
        /// Agente destino: claude, codex, qwen, dsh, opencode, qoder, copilot o all (por defecto, los detectados)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Lista las skills embebidas en el binario
    List,
}

const EMBEDDED_SKILLS: &[(&str, &str)] = &[
    (
        "brain",
        include_str!("../../../plugins/brain/skills/brain/SKILL.md"),
    ),
    (
        "brain-retomar",
        include_str!("../../../plugins/brain/skills/brain-retomar/SKILL.md"),
    ),
    (
        "brain-cerrar",
        include_str!("../../../plugins/brain/skills/brain-cerrar/SKILL.md"),
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SkillScope {
    User,
    Project,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SkillAgent {
    Claude,
    Codex,
    Qwen,
    Dsh,
    Opencode,
    Qoder,
    Copilot,
}

impl SkillAgent {
    const ALL: [SkillAgent; 7] = [
        SkillAgent::Claude,
        SkillAgent::Codex,
        SkillAgent::Qwen,
        SkillAgent::Dsh,
        SkillAgent::Opencode,
        SkillAgent::Qoder,
        SkillAgent::Copilot,
    ];

    fn name(self) -> &'static str {
        match self {
            SkillAgent::Claude => "claude",
            SkillAgent::Codex => "codex",
            SkillAgent::Qwen => "qwen",
            SkillAgent::Dsh => "dsh",
            SkillAgent::Opencode => "opencode",
            SkillAgent::Qoder => "qoder",
            SkillAgent::Copilot => "copilot",
        }
    }

    fn user_root(self, home: &Path) -> PathBuf {
        match self {
            SkillAgent::Claude => home.join(".claude"),
            SkillAgent::Codex => home.join(".codex"),
            SkillAgent::Qwen => home.join(".qwen"),
            SkillAgent::Dsh => home.join(".dsh"),
            SkillAgent::Opencode => home.join(".config/opencode"),
            SkillAgent::Qoder => home.join(".qoder"),
            SkillAgent::Copilot => home.join(".copilot"),
        }
    }

    fn project_root(self, root: &Path) -> PathBuf {
        match self {
            SkillAgent::Claude => root.join(".claude"),
            SkillAgent::Codex => root.join(".codex"),
            SkillAgent::Qwen => root.join(".qwen"),
            SkillAgent::Dsh => root.join(".dsh"),
            SkillAgent::Opencode => root.join(".opencode"),
            SkillAgent::Qoder => root.join(".qoder"),
            SkillAgent::Copilot => root.join(".github"),
        }
    }
}

fn prompt_scope() -> Result<SkillScope> {
    if !std::io::stdin().is_terminal() {
        bail!("indica el nivel con --scope user o --scope project");
    }
    eprint!("Instalar skills a nivel [u]suario o [p]royecto? ");
    std::io::stdout().flush().ok();
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    match line.trim().to_lowercase().as_str() {
        "u" | "usuario" | "user" => Ok(SkillScope::User),
        "p" | "proyecto" | "project" => Ok(SkillScope::Project),
        other => bail!("nivel inválido: '{other}' (usa u o p)"),
    }
}

fn parse_agents(raw: Option<&str>, scope: SkillScope, base: &Path) -> Result<Vec<SkillAgent>> {
    let Some(raw) = raw else {
        let detected: Vec<SkillAgent> = SkillAgent::ALL
            .into_iter()
            .filter(|agent| match scope {
                SkillScope::User => agent.user_root(base).exists(),
                SkillScope::Project => agent.project_root(base).exists(),
            })
            .collect();
        return Ok(if detected.is_empty() {
            vec![SkillAgent::Claude]
        } else {
            detected
        });
    };
    let mut agents = Vec::new();
    for name in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if name.eq_ignore_ascii_case("all") {
            return Ok(SkillAgent::ALL.to_vec());
        }
        let agent = match name.to_lowercase().as_str() {
            "claude" => SkillAgent::Claude,
            "codex" => SkillAgent::Codex,
            "qwen" => SkillAgent::Qwen,
            "dsh" => SkillAgent::Dsh,
            "opencode" => SkillAgent::Opencode,
            "qoder" => SkillAgent::Qoder,
            "copilot" => SkillAgent::Copilot,
            _ => bail!(
                "agente inválido: '{name}' (claude, codex, qwen, dsh, opencode, qoder, copilot o all)"
            ),
        };
        if !agents.contains(&agent) {
            agents.push(agent);
        }
    }
    if agents.is_empty() {
        bail!("indica al menos un agente con --agent");
    }
    Ok(agents)
}

fn install_skills(
    scope: SkillScope,
    agents: &[SkillAgent],
    home: &Path,
    project: &Path,
) -> Result<()> {
    for agent in agents {
        let root = match scope {
            SkillScope::User => agent.user_root(home),
            SkillScope::Project => agent.project_root(project),
        };
        for (name, content) in EMBEDDED_SKILLS {
            let dir = root.join("skills").join(name);
            let path = dir.join("SKILL.md");
            fs::create_dir_all(&dir)?;
            let state = match fs::read_to_string(&path) {
                Ok(existing) if existing == *content => "sin cambios",
                Ok(_) => {
                    fs::write(&path, content)?;
                    "actualizada"
                }
                Err(_) => {
                    fs::write(&path, content)?;
                    "instalada"
                }
            };
            println!("{state}\t{}\t{}\t{}", agent.name(), name, path.display());
        }
    }
    Ok(())
}

fn run_skills(action: SkillsAction) -> Result<()> {
    match action {
        SkillsAction::List => {
            for (name, _) in EMBEDDED_SKILLS {
                println!("{name}");
            }
            Ok(())
        }
        SkillsAction::Install { scope, agent } => {
            let scope = match scope.as_deref() {
                Some("user") => SkillScope::User,
                Some("project") => SkillScope::Project,
                Some(other) => bail!("nivel inválido: '{other}' (user o project)"),
                None => prompt_scope()?,
            };
            let base = match scope {
                SkillScope::User => PathBuf::from(std::env::var("HOME").context("falta HOME")?),
                SkillScope::Project => std::env::current_dir()?,
            };
            let agents = parse_agents(agent.as_deref(), scope, &base)?;
            let home = PathBuf::from(std::env::var("HOME").context("falta HOME")?);
            install_skills(scope, &agents, &home, &base)
        }
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("brain: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let home = match cli.home {
        Some(home) => home,
        None => PathBuf::from(std::env::var("HOME").context("falta HOME")?).join(".brain"),
    };
    let config = Config::load(&home)?;
    let store = BrainStore::new(home.join("brains"));
    let cli_brain = cli.brain_name.clone();

    match cli.command {
        Command::Init => {
            let path = Config::ensure_init(&home)?;
            println!("Brain inicializado en {}", home.display());
            println!("Configuración: {}", path.display());
        }
        Command::Create {
            name,
            slug,
            kind,
            description,
            path,
            no_git,
        } => {
            let repo = store.create(
                &name,
                slug.as_deref(),
                &kind,
                &description,
                path.as_deref(),
                !no_git,
            )?;
            println!(
                "Creado cerebro '{}' ({}) en {}",
                repo.meta.name,
                repo.meta.slug,
                repo.root.display()
            );
        }
        Command::List { all, json } => {
            let brains = store.list(all)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&brains)?);
            } else if brains.is_empty() {
                println!("Sin cerebros. Crea uno con: brain create \"Nombre\"");
            } else {
                for brain in brains {
                    println!(
                        "{}\t{}\t{}\t{}",
                        brain.slug, brain.status, brain.kind, brain.name
                    );
                }
            }
        }
        Command::Show { brain, json } => {
            let repo = store.open(&brain)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&repo.meta)?);
            } else {
                println!("slug: {}", repo.meta.slug);
                println!("nombre: {}", repo.meta.name);
                println!("tipo: {}", repo.meta.kind);
                println!("estado: {}", repo.meta.status);
                if !repo.meta.description.is_empty() {
                    println!("descripción: {}", repo.meta.description);
                }
                println!("ruta: {}", repo.root.display());
            }
        }
        Command::Rename { brain, name } => {
            let mut repo = store.open(&brain)?;
            repo.set_name(&name)?;
            println!("{} → {}", repo.meta.slug, repo.meta.name);
        }
        Command::Archive { brain, undo } => {
            let mut repo = store.open(&brain)?;
            repo.set_status(if undo { "active" } else { "archived" })?;
            println!("{}: {}", repo.meta.slug, repo.meta.status);
        }
        Command::Remember {
            text,
            title,
            summary,
            tags,
        } => {
            let mut repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let title = title.unwrap_or_else(|| clip_line(&text, 60, "Memoria"));
            let summary = summary.unwrap_or_else(|| clip_line(&text, 200, ""));
            let page = Page::new("memory", &title, &text, tags).with_summary(summary);
            let page = repo.create_page(page, "ingest", &format!("remember — {title}"))?;
            println!("{}", page.id);
        }
        Command::Decision {
            title,
            rationale,
            alternatives,
            consequences,
            tags,
        } => {
            let mut repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let mut page = Page::new("decision", &title, &rationale, tags);
            if page.summary.is_empty() {
                let fallback = first_nonempty(&[&rationale, &consequences, &title]);
                page.summary = clip_line(fallback, 200, "");
            }
            if !alternatives.is_empty() {
                page.extra.insert(
                    "alternatives".into(),
                    Value::Sequence(alternatives.into_iter().map(Value::String).collect()),
                );
            }
            if !consequences.is_empty() {
                page.extra
                    .insert("consequences".into(), Value::String(consequences));
            }
            let page = repo.create_page(page, "ingest", &format!("decision — {title}"))?;
            println!("{}", page.id);
        }
        Command::Discovery {
            title,
            evidence,
            confidence,
            tags,
        } => {
            let mut repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let mut page = Page::new("discovery", &title, &evidence, tags);
            if page.summary.is_empty() {
                page.summary = clip_line(&title, 200, "");
            }
            page.extra.insert(
                "confidence".into(),
                Value::Number(serde_yaml_ng::Number::from(confidence)),
            );
            let page = repo.create_page(page, "ingest", &format!("discovery — {title}"))?;
            println!("{}", page.id);
        }
        Command::Correction {
            title,
            context,
            solution,
            prevents,
            tags,
        } => {
            let mut repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let mut page = Page::new("correction", &title, &solution, tags);
            if page.summary.is_empty() {
                page.summary = clip_line(&title, 200, "");
            }
            if !context.is_empty() {
                page.extra.insert("context".into(), Value::String(context));
            }
            if !prevents.is_empty() {
                page.extra
                    .insert("prevents".into(), Value::String(prevents));
            }
            let page = repo.create_page(page, "ingest", &format!("correction — {title}"))?;
            println!("{}", page.id);
        }
        Command::Get { item, json } => {
            let repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let page = repo.get_page(&item)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&page_json(&page))?);
            } else {
                print!("{}", render_page(&page)?);
            }
        }
        Command::Items {
            kind,
            status,
            tags,
            json,
        } => {
            let repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let filter = PageFilter { kind, status, tags };
            let pages = repo.list_pages(&filter)?;
            if json {
                let summaries: Vec<_> =
                    pages.iter().map(brain_storage::PageSummary::from).collect();
                println!("{}", serde_json::to_string_pretty(&summaries)?);
            } else {
                for page in pages {
                    println!(
                        "{}\t{}\t{}\t{}",
                        page.id, page.kind, page.status, page.title
                    );
                }
            }
        }
        Command::Edit {
            item,
            title,
            summary,
            content,
            status,
            tags,
            add_tags,
            remove_tags,
            relate,
            rationale,
            alternatives,
            consequences,
            context,
            solution,
            prevents,
            confidence,
        } => {
            let mut repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let page = repo.update_page(&item, &format!("edit — {item}"), |page| {
                if let Some(title) = title {
                    page.title = title;
                }
                if let Some(summary) = summary {
                    page.summary = summary;
                }
                if let Some(content) = content {
                    page.body = content;
                }
                if let Some(status) = status {
                    if !brain_storage::PAGE_STATUSES.contains(&status.as_str()) {
                        return Err(BrainError::Invalid(format!("estado inválido: '{status}'")));
                    }
                    page.status = status;
                }
                if !tags.is_empty() {
                    page.tags = tags;
                }
                for tag in add_tags {
                    if !page.tags.iter().any(|item| item.eq_ignore_ascii_case(&tag)) {
                        page.tags.push(tag);
                    }
                }
                page.tags
                    .retain(|tag| !remove_tags.iter().any(|r| r.eq_ignore_ascii_case(tag)));
                for relation in relate {
                    let (kind, target) = relation
                        .split_once(':')
                        .map_or(("related_to", relation.as_str()), |(kind, target)| {
                            (kind, target)
                        });
                    if !page
                        .related
                        .iter()
                        .any(|r| r.target == target && r.kind == kind)
                    {
                        page.related.push(Relation::new(kind, target));
                    }
                }
                if let Some(text) = rationale.or(solution) {
                    page.body = text;
                }
                if !alternatives.is_empty() {
                    page.extra.insert(
                        "alternatives".into(),
                        Value::Sequence(alternatives.into_iter().map(Value::String).collect()),
                    );
                }
                if let Some(consequences) = consequences {
                    page.extra
                        .insert("consequences".into(), Value::String(consequences));
                }
                if let Some(context) = context {
                    page.extra.insert("context".into(), Value::String(context));
                }
                if let Some(prevents) = prevents {
                    page.extra
                        .insert("prevents".into(), Value::String(prevents));
                }
                if let Some(confidence) = confidence {
                    page.extra.insert(
                        "confidence".into(),
                        Value::Number(serde_yaml_ng::Number::from(confidence)),
                    );
                }
                Ok(())
            })?;
            println!("{}", page.id);
        }
        Command::Search {
            query,
            kind,
            status,
            tags,
            limit,
            json,
        } => {
            let repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let options = SearchOptions {
                kind,
                status,
                tags,
                limit,
            };
            let hits = repo.search(&query, &options)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&hits)?);
            } else if hits.is_empty() {
                println!("Sin resultados.");
            } else {
                for hit in hits {
                    println!("{}\t{}\t{}\t{}", hit.id, hit.kind, hit.status, hit.title);
                    if !hit.snippet.is_empty() {
                        println!("  {}", hit.snippet.replace('\n', " "));
                    }
                }
            }
        }
        Command::Doctor { json, fix } => {
            let repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let actions = if fix { repo.doctor_fix()? } else { Vec::new() };
            let mut findings = repo.doctor()?;
            let default_brain = config
                .default_brain
                .clone()
                .filter(|brain| !brain.trim().is_empty());
            findings.extend(store.doctor(default_brain.as_deref())?);
            if json {
                if fix {
                    let payload = serde_json::json!({
                        "actions": actions,
                        "findings": findings,
                    });
                    println!("{}", serde_json::to_string_pretty(&payload)?);
                } else {
                    println!("{}", serde_json::to_string_pretty(&findings)?);
                }
            } else {
                for action in &actions {
                    println!(
                        "reparado: {}: {} ({})",
                        action.action, action.detail, action.path
                    );
                }
                if findings.is_empty() {
                    println!("OK: sin hallazgos");
                } else {
                    for finding in &findings {
                        println!(
                            "{}: {}: {}",
                            finding.severity, finding.path, finding.message
                        );
                    }
                }
            }
            if !findings.is_empty() {
                std::process::exit(1);
            }
        }
        Command::Reindex => {
            let repo = open_brain(&store, &config, cli_brain.as_deref())?;
            repo.rebuild_index()?;
            let pages = repo.list_pages(&Default::default())?.len();
            println!("{pages} páginas indexadas");
        }
        Command::History {
            item,
            limit,
            diff,
            json,
        } => {
            let repo = open_brain(&store, &config, cli_brain.as_deref())?;
            if let Some(rev) = diff {
                let output = repo.page_diff(&item, &rev)?;
                print!("{output}");
                if !output.ends_with('\n') {
                    println!();
                }
            } else {
                let commits = repo.page_history(&item, limit)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&commits)?);
                } else if commits.is_empty() {
                    println!("Sin historial.");
                } else {
                    for commit in commits {
                        let short: String = commit.hash.chars().take(7).collect();
                        println!("{short}\t{}\t{}", commit.date, commit.message);
                    }
                }
            }
        }
        Command::Links { item, json } => {
            let repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let links = repo.backlinks(&item)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&links)?);
            } else if links.is_empty() {
                println!("Sin backlinks.");
            } else {
                for link in links {
                    println!("{}\t{}\t{}", link.id, link.kind, link.title);
                }
            }
        }
        Command::Context { task, budget } => {
            let repo = open_brain(&store, &config, cli_brain.as_deref())?;
            if let Some(task) = task.filter(|task| !task.trim().is_empty()) {
                println!("# Tarea\n\n{}\n", task.trim());
            }
            println!("{}", repo.context(budget)?);
        }
        Command::Session { command } => match command {
            SessionCommand::Start { goal } => {
                let mut repo = open_brain(&store, &config, cli_brain.as_deref())?;
                let page = repo.start_session(&goal)?;
                println!("{}", page.id);
            }
            SessionCommand::Summary {
                text,
                session,
                done,
                discovered,
                decided,
                pending,
                notes,
                close,
            } => {
                let mut repo = open_brain(&store, &config, cli_brain.as_deref())?;
                let mut markdown = String::new();
                if let Some(text) = text {
                    markdown.push_str(text.trim());
                    markdown.push('\n');
                }
                for (label, entries) in [
                    ("Hecho", done),
                    ("Descubierto", discovered),
                    ("Decidido", decided),
                    ("Pendiente", pending),
                ] {
                    if !entries.is_empty() {
                        markdown.push_str(&format!("\n### {label}\n\n"));
                        for entry in entries {
                            markdown.push_str(&format!("- {entry}\n"));
                        }
                    }
                }
                if !notes.trim().is_empty() {
                    markdown.push_str("\n### Notas\n\n");
                    markdown.push_str(notes.trim());
                    markdown.push('\n');
                }
                if markdown.trim().is_empty() {
                    bail!("indica texto, --done/--discovered/--decided/--pending o --notes");
                }
                let page = repo.summarize_session(session.as_deref(), &markdown, close)?;
                println!("{}", page.id);
            }
        },
        Command::Hook {
            event,
            format,
            budget,
        } => {
            run_hook(
                &event,
                &format,
                budget,
                &store,
                &config,
                cli_brain.as_deref(),
            )?;
        }
        Command::Mcp { no_default_brain } => {
            let default_brain = if no_default_brain {
                None
            } else {
                resolve_optional_brain(&config, cli_brain.as_deref())
            };
            brain_mcp::serve(home.join("brains"), default_brain)?;
        }
        Command::Web { addr } => {
            let default_brain = resolve_optional_brain(&config, cli_brain.as_deref());
            let help = command_help();
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?;
            runtime.block_on(brain_api::serve_web_with_help(
                home.join("brains"),
                default_brain,
                addr,
                help,
            ))?;
        }
        Command::Export { db, out, no_git } => {
            let report = export_legacy(&db, &out, cli_brain.as_deref(), !no_git)?;
            println!(
                "Exportados {} cerebros, {} páginas, {} sesiones, {} relaciones, {} adjuntos ({} borradas omitidas)",
                report.brains,
                report.pages,
                report.sessions,
                report.relations,
                report.attachments,
                report.skipped_deleted
            );
        }
        Command::Import {
            path,
            kind,
            into,
            dry_run,
        } => {
            let mut repo = match into {
                Some(dir) if dir.join("brain.toml").is_file() => BrainRepo::open(&dir)?,
                Some(dir) if dry_run => {
                    let name = dir
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("importado")
                        .to_string();
                    let slug = brain_core::slugify(&name).unwrap_or_else(|_| "importado".into());
                    let now = brain_storage::now_iso();
                    BrainRepo {
                        root: dir,
                        meta: brain_storage::BrainMeta {
                            name,
                            slug,
                            kind: "project".into(),
                            description: String::new(),
                            status: "active".into(),
                            created: now.clone(),
                            updated: now,
                        },
                    }
                }
                Some(dir) => {
                    let name = dir
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("importado")
                        .to_string();
                    let slug = brain_core::slugify(&name).unwrap_or_else(|_| "importado".into());
                    init_brain_dir(&dir, &name, &slug, "project", "", true)?
                }
                None => open_brain(&store, &config, cli_brain.as_deref())?,
            };
            let report = repo.import_markdown(&path, kind.as_deref(), dry_run)?;
            for page in &report.pages {
                let action = if dry_run {
                    "se importaría"
                } else {
                    "importada"
                };
                println!(
                    "{action}\t{}\t{}\t{}\t{}",
                    page.id, page.kind, page.title, page.source
                );
            }
            for (from, to) in &report.renamed {
                println!("renombrada: {from} -> {to}");
            }
            if dry_run {
                println!(
                    "Se importarían {} páginas ({} renombradas)",
                    report.pages.len(),
                    report.renamed.len()
                );
            } else {
                println!(
                    "Importadas {} páginas ({} renombradas)",
                    report.pages.len(),
                    report.renamed.len()
                );
            }
        }
        Command::Sync {
            remote,
            push,
            pull,
            message,
        } => {
            let repo = open_brain(&store, &config, cli_brain.as_deref())?;
            let report = repo.sync(remote.as_deref(), pull, push, message.as_deref())?;
            if report.committed {
                println!("commit: sí");
            } else {
                println!("commit: sin cambios");
            }
            if report.pulled {
                println!("pull: {}", report.remote);
            }
            if report.pushed {
                println!("push: {}", report.remote);
            }
        }
        // Auto-update: brain update.
        Command::Update {
            check,
            yes,
            repo,
            timeout,
            to,
            base_url,
        } => {
            let opts = update::UpdateOptions {
                check,
                yes,
                repo,
                timeout: timeout.map(std::time::Duration::from_secs),
                to,
            };
            let code = update::run_update(&opts, base_url.as_deref())?;
            if code != 0 {
                std::process::exit(code);
            }
        }
        Command::Skills { action } => run_skills(action)?,
    }
    Ok(())
}

fn resolve_optional_brain(config: &Config, cli_brain: Option<&str>) -> Option<String> {
    cli_brain.map(str::to_string).or_else(|| {
        config
            .default_brain
            .clone()
            .filter(|brain| !brain.trim().is_empty())
    })
}

fn open_brain(store: &BrainStore, config: &Config, cli_brain: Option<&str>) -> Result<BrainRepo> {
    let slug = match resolve_optional_brain(config, cli_brain) {
        Some(slug) => slug,
        None => {
            let metas = store.list(false)?;
            match metas.as_slice() {
                [only] => only.slug.clone(),
                [] => bail!("no hay cerebros; crea uno con: brain create \"Nombre\""),
                _ => bail!("indica --brain <slug> o define default_brain en config.toml"),
            }
        }
    };
    Ok(store.open(&slug)?)
}

fn run_hook(
    event: &str,
    format: &str,
    budget: usize,
    store: &BrainStore,
    config: &Config,
    cli_brain: Option<&str>,
) -> Result<()> {
    let copilot = match format {
        "claude" => false,
        "copilot" => true,
        other => bail!("formato de hook desconocido: {other} (usa claude o copilot)"),
    };
    match event {
        "start" => {
            let repo = match open_brain(store, config, cli_brain) {
                Ok(repo) => repo,
                Err(error) => {
                    eprintln!("brain hook: {error}");
                    return Ok(());
                }
            };
            let context = match repo.context(budget) {
                Ok(context) => context,
                Err(error) => {
                    eprintln!("brain hook: {error}");
                    return Ok(());
                }
            };
            let payload = if copilot {
                json!({ "additionalContext": context })
            } else {
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": "SessionStart",
                        "additionalContext": context
                    }
                })
            };
            println!("{}", serde_json::to_string(&payload)?);
        }
        "end" | "stop" => {
            let payload = stop_payload(store, config, cli_brain);
            println!("{}", serde_json::to_string(&payload)?);
        }
        other => bail!("evento de hook desconocido: {other} (usa start o stop)"),
    }
    Ok(())
}

const MIN_ASSISTANT_MESSAGES: usize = 3;
const BRAIN_WRITE_TOOLS: &[&str] = &[
    "brain_remember",
    "brain_decision",
    "brain_discovery",
    "brain_correction",
    "brain_update",
    "brain_session_summary",
    "brain_session_close",
];

struct SessionScan {
    assistant_messages: usize,
    edited_files: bool,
    wrote_brain: bool,
}

fn stop_payload(store: &BrainStore, config: &Config, cli_brain: Option<&str>) -> serde_json::Value {
    if std::io::stdin().is_terminal() {
        return json!({});
    }
    let mut raw = String::new();
    if std::io::stdin().read_to_string(&mut raw).is_err() {
        return json!({});
    }
    let Ok(input) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return json!({});
    };
    if input
        .get("stop_hook_active")
        .or_else(|| input.get("stopHookActive"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        return json!({});
    }
    let Some(transcript_path) = input
        .get("transcript_path")
        .or_else(|| input.get("transcriptPath"))
        .and_then(serde_json::Value::as_str)
    else {
        return json!({});
    };
    let brain_root = open_brain(store, config, cli_brain)
        .ok()
        .map(|repo| repo.root);
    let Ok(scan) = scan_transcript(std::path::Path::new(transcript_path), brain_root.as_deref())
    else {
        return json!({});
    };
    if scan.wrote_brain || (scan.assistant_messages < MIN_ASSISTANT_MESSAGES && !scan.edited_files)
    {
        return json!({});
    }
    json!({
        "decision": "block",
        "reason": "Brain: no detecto escritura en Brain en esta sesión. Si hubo una decisión, hallazgo, corrección o hecho durable, guárdalo ahora con brain_remember, brain_decision, brain_discovery, brain_correction, brain_update o editando la página markdown, y cierra con brain_session_summary. Si no hay nada durable que guardar, responde «nada que guardar» y termina."
    })
}

fn scan_transcript(
    path: &std::path::Path,
    brain_root: Option<&std::path::Path>,
) -> std::io::Result<SessionScan> {
    let mut scan = SessionScan {
        assistant_messages: 0,
        edited_files: false,
        wrote_brain: false,
    };
    let mut seen = HashSet::new();
    let reader = BufReader::new(File::open(path)?);
    for (line_no, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        if value["type"] == "response_item" {
            scan_codex_item(&value, line_no, brain_root, &mut seen, &mut scan);
            continue;
        }
        if matches!(
            value["type"].as_str(),
            Some("assistant.message") | Some("tool.execution_start")
        ) {
            scan_copilot_event(&value, line_no, brain_root, &mut seen, &mut scan);
            continue;
        }
        let message = &value["message"];
        let is_assistant = value["type"] == "assistant" || message["role"] == "assistant";
        if !is_assistant {
            continue;
        }
        let id = message["id"]
            .as_str()
            .or_else(|| value["uuid"].as_str())
            .map(str::to_string)
            .unwrap_or_else(|| format!("line-{line_no}"));
        if seen.insert(id) {
            scan.assistant_messages += 1;
        }
        let Some(blocks) = message["content"].as_array() else {
            continue;
        };
        for block in blocks {
            if block["type"] != "tool_use" {
                continue;
            }
            let name = block["name"].as_str().unwrap_or("");
            let input = &block["input"];
            if is_brain_write_tool(name)
                || (name == "Bash"
                    && shell_has_brain_write(input["command"].as_str().unwrap_or("")))
            {
                scan.wrote_brain = true;
                continue;
            }
            if matches!(name, "Write" | "Edit" | "MultiEdit" | "NotebookEdit") {
                scan.edited_files = true;
                if input["file_path"]
                    .as_str()
                    .is_some_and(|file| is_brain_file(file, brain_root))
                {
                    scan.wrote_brain = true;
                }
            }
        }
    }
    Ok(scan)
}

fn scan_codex_item(
    value: &serde_json::Value,
    line_no: usize,
    brain_root: Option<&std::path::Path>,
    seen: &mut HashSet<String>,
    scan: &mut SessionScan,
) {
    let payload = &value["payload"];
    let kind = payload["type"].as_str().unwrap_or("");
    match kind {
        "message" if payload["role"] == "assistant" => {
            let id = payload["id"]
                .as_str()
                .or_else(|| value["id"].as_str())
                .map(str::to_string)
                .unwrap_or_else(|| format!("line-{line_no}"));
            if seen.insert(id) {
                scan.assistant_messages += 1;
            }
        }
        "function_call" | "custom_tool_call" => {
            let id = payload["id"]
                .as_str()
                .or_else(|| payload["call_id"].as_str())
                .map(str::to_string)
                .unwrap_or_else(|| format!("line-{line_no}"));
            if seen.insert(id) {
                scan.assistant_messages += 1;
            }
            let name = payload["name"].as_str().unwrap_or("");
            let namespace = payload["namespace"].as_str().unwrap_or("");
            let full_name = if namespace.is_empty() {
                name.to_string()
            } else {
                format!("{namespace}__{name}")
            };
            let text = payload["arguments"]
                .as_str()
                .or_else(|| payload["input"].as_str())
                .unwrap_or("");
            if is_brain_write_tool(name)
                || is_brain_write_tool(&full_name)
                || text_has_brain_write(text)
            {
                scan.wrote_brain = true;
            }
            if matches!(name, "apply_patch" | "write_file" | "edit_file")
                || text.contains("apply_patch")
                || text.contains("*** Begin Patch")
            {
                scan.edited_files = true;
                if text_touches_brain_file(text, brain_root) {
                    scan.wrote_brain = true;
                }
            }
        }
        _ => {}
    }
}

fn scan_copilot_event(
    value: &serde_json::Value,
    line_no: usize,
    brain_root: Option<&std::path::Path>,
    seen: &mut HashSet<String>,
    scan: &mut SessionScan,
) {
    let data = &value["data"];
    match value["type"].as_str() {
        Some("assistant.message") => {
            let id = data["messageId"]
                .as_str()
                .or_else(|| value["id"].as_str())
                .map(str::to_string)
                .unwrap_or_else(|| format!("line-{line_no}"));
            if seen.insert(id) {
                scan.assistant_messages += 1;
            }
            if let Some(requests) = data["toolRequests"].as_array() {
                for request in requests {
                    if let Some(call_id) = request["toolCallId"].as_str() {
                        seen.insert(call_id.to_string());
                    }
                    scan_tool_call(
                        request["name"].as_str().unwrap_or(""),
                        &request["arguments"],
                        brain_root,
                        scan,
                    );
                }
            }
        }
        Some("tool.execution_start") => {
            let id = data["toolCallId"]
                .as_str()
                .or_else(|| value["id"].as_str())
                .map(str::to_string)
                .unwrap_or_else(|| format!("line-{line_no}"));
            if seen.insert(id) {
                scan.assistant_messages += 1;
            }
            let tool_name = data["mcpToolName"]
                .as_str()
                .or_else(|| data["toolName"].as_str())
                .unwrap_or("");
            scan_tool_call(tool_name, &data["arguments"], brain_root, scan);
            if let Some(server) = data["mcpServerName"].as_str()
                && let Some(tool) = data["mcpToolName"].as_str()
            {
                scan_tool_call(
                    &format!("{server}__{tool}"),
                    &data["arguments"],
                    brain_root,
                    scan,
                );
            }
        }
        _ => {}
    }
}

fn scan_tool_call(
    name: &str,
    arguments: &serde_json::Value,
    brain_root: Option<&std::path::Path>,
    scan: &mut SessionScan,
) {
    let text = arguments
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| arguments.to_string());
    let parsed = arguments
        .as_str()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok());
    let command = arguments["command"]
        .as_str()
        .or_else(|| parsed.as_ref().and_then(|value| value["command"].as_str()))
        .unwrap_or("");
    if is_brain_write_tool(name) || text_has_brain_write(&text) || shell_has_brain_write(command) {
        scan.wrote_brain = true;
    }
    if matches!(
        name,
        "Write"
            | "Edit"
            | "MultiEdit"
            | "NotebookEdit"
            | "apply_patch"
            | "write_file"
            | "edit_file"
            | "edit"
            | "create"
            | "str_replace_editor"
    ) || text.contains("apply_patch")
        || text.contains("*** Begin Patch")
    {
        scan.edited_files = true;
        if text_touches_brain_file(&text, brain_root) {
            scan.wrote_brain = true;
        }
    }
}

fn text_has_brain_write(text: &str) -> bool {
    let calls_tool = BRAIN_WRITE_TOOLS.iter().any(|tool| {
        text.match_indices(tool)
            .any(|(index, _)| text[index + tool.len()..].trim_start().starts_with('('))
    });
    calls_tool || shell_has_brain_write(&text.replace('`', " "))
}

fn text_touches_brain_file(text: &str, brain_root: Option<&std::path::Path>) -> bool {
    brain_root.is_some_and(|root| text.contains(root.to_string_lossy().as_ref()))
        || text.contains("/.brain/brains/")
}

fn is_brain_write_tool(name: &str) -> bool {
    BRAIN_WRITE_TOOLS
        .iter()
        .any(|tool| name == *tool || name.ends_with(&format!("__{tool}")))
}

fn is_brain_file(path: &str, brain_root: Option<&std::path::Path>) -> bool {
    brain_root.is_some_and(|root| std::path::Path::new(path).starts_with(root))
        || path.contains("/.brain/brains/")
}

fn shell_has_brain_write(command: &str) -> bool {
    for segment in command.split(['&', '|', ';', '\n']) {
        let tokens: Vec<&str> = segment.split_whitespace().collect();
        let Some(position) = tokens.iter().position(|token| {
            let token = token.trim_matches(['"', '\'']);
            token == "brain" || token.ends_with("/brain")
        }) else {
            continue;
        };
        let mut tokens = tokens.iter().skip(position + 1).peekable();
        let mut subcommand = None;
        while let Some(token) = tokens.next() {
            let token = token.trim_matches(['"', '\'']);
            if token == "--brain" || token == "--home" {
                tokens.next();
                continue;
            }
            if token.starts_with('-') {
                continue;
            }
            subcommand = Some(token);
            break;
        }
        match subcommand {
            Some("remember" | "decision" | "discovery" | "correction" | "edit") => return true,
            Some("session") => {
                let next = tokens
                    .find(|token| !token.starts_with('-'))
                    .map(|token| token.trim_matches(['"', '\'']));
                if next == Some("summary") {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn command_help() -> Vec<brain_api::CommandHelp> {
    let mut cmd = Cli::command();
    cmd.build();
    let mut entries: Vec<brain_api::CommandHelp> = cmd
        .get_subcommands()
        .map(|sub| brain_api::CommandHelp {
            command: format!("brain {}", sub.get_name()),
            help: sub.clone().render_long_help().to_string(),
        })
        .collect();
    entries.sort_by(|a, b| a.command.cmp(&b.command));
    entries
}

fn page_json(page: &Page) -> serde_json::Value {
    let mut value = serde_json::to_value(page).unwrap_or_else(|_| json!({}));
    if let Some(object) = value.as_object_mut() {
        object.insert("content".into(), json!(page.body));
    }
    value
}

fn clip_line(text: &str, max_chars: usize, fallback: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(fallback);
    line.chars().take(max_chars).collect()
}

fn first_nonempty<'a>(candidates: &[&'a str]) -> &'a str {
    candidates
        .iter()
        .map(|candidate| candidate.trim())
        .find(|candidate| !candidate.is_empty())
        .unwrap_or("")
}
