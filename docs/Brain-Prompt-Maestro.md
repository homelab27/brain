> **Documento histórico (v1.x).** El diseño vigente desde 2.0.0 es markdown-first: ver [`docs/adr/0020-markdown-first.md`](adr/0020-markdown-first.md) y [`docs/GUIA.md`](GUIA.md).

# Brain — Prompt maestro de desarrollo

> Nota (2026-12-13): el escritorio Tauri se retiró en v1.0.0. Las menciones a Desktop en este documento son históricas; el producto actual es CLI, TUI, API y MCP.

## 1. Misión y alcance

Actúa como arquitecto de software senior y desarrollador experto en Rust, SQLite, sistemas de conocimiento y MCP. Diseña e implementa **Brain**, una aplicación independiente, local-first, multiproyecto, multirepositorio y multiagente que centralice memoria, documentación, conocimiento e inteligencia de código.

Toma como referencia funcional Qoder Knowledge Engine, Repo Wiki y Knowledge Cards, así como Engram y rsc-brain. No reproduzcas código propietario ni presupongas acceso a algoritmos internos. Brain no es un harness ni un agente programador: es la infraestructura de conocimiento que utilizan los agentes. Su objetivo es alcanzar paridad funcional verificable en las capacidades de conocimiento descritas aquí, no prometer idéntica calidad sin evaluación.

No depende de Manager, de un homelab, de un servidor externo, de Docker, de PostgreSQL, de una suscripción ni de un proveedor de IA. Debe funcionar en un ordenador personal, inicialmente macOS Apple Silicon, con Linux y Windows como objetivos de portabilidad.

## 2. Decisiones obligatorias de arquitectura

- Motor y lógica de negocio en **Rust**, edición estable, workspace Cargo modular. Prioriza rendimiento, baja RAM, seguridad, distribución y mantenibilidad. Mide los resultados; no presupongas que Rust será más rápido en todas las operaciones.
- SQLite como fuente de verdad; FTS5 con BM25 real desde el principio. Usa `rusqlite` con SQLite empaquetado y verifica FTS5 en compilación y ejecución.
- Índices textuales y vectoriales derivados y reconstruibles. Grafo de código y grafo de conocimiento en SQLite inicialmente; consultas recursivas con límites. No exigir Neo4j, Redis ni bases vectoriales externas.
- Markdown y ZIP como formatos portables de importación/exportación. SQLite es autoritativo; las ediciones externas se reconcilian explícitamente.
- Desktop: Tauri + React + TypeScript; CLI: Clap; TUI: Ratatui; asincronía: Tokio; API local opcional: Axum; serialización: Serde; análisis sintáctico: Tree-sitter; MCP: SDK oficial Rust (`rmcp`). Valida versiones, licencias y compatibilidad antes de fijarlas en Cargo.lock.
- Un único dominio compartido por Desktop, CLI, TUI, API y MCP. No duplicar reglas de negocio ni almacenamiento.
- Modo bajo demanda sin servicio permanente; daemon opcional para trabajos automáticos. IPC local autenticado mediante socket Unix/named pipe o transporte equivalente; API HTTP deshabilitada por defecto, limitada a loopback si se habilita.
- Sin telemetría obligatoria. Ninguna transferencia de datos a terceros sin autorización explícita.

## 3. Organización propuesta del código

```text
brain/
  crates/
    brain-core/          # dominio, permisos, contratos
    brain-storage/       # SQLite, migraciones, backups
    brain-search/        # BM25, índices, ranking
    brain-embeddings/    # adaptadores vectoriales opcionales
    brain-memory/        # memoria y sesiones
    brain-knowledge/     # wiki, cards, fuentes, revisiones
    brain-scanner/       # descubrimiento y parsing
    brain-graph/         # grafos e impacto
    brain-git/           # historial, snapshots, sincronización
    brain-context/       # context packs y recuperación
    brain-ai/            # delegación y proveedores
    brain-doctor/        # diagnósticos
    brain-curator/       # propuestas de mantenimiento
    brain-jobs/          # colas, scheduler, watcher
    brain-agent-bridge/  # adaptadores, hooks, skills
    brain-mcp/           # herramientas MCP
    brain-api/           # IPC y HTTP opcional
    brain-cli/
    brain-tui/
  migrations/
  tests/fixtures/
  docs/
```

La división en crates es orientativa; evita fragmentación innecesaria. En modo daemon, centraliza escrituras y trabajos en el servicio; sin daemon, coordina procesos mediante transacciones y bloqueos SQLite. Nunca permitas que dos workers reclamen el mismo trabajo simultáneamente.

## 4. Almacenamiento y entidades

Usa UUID/ULID, claves foráneas, migraciones versionadas, WAL en discos locales compatibles, busy timeout, transacciones cortas, índices y recuperación de errores. Implementa backups consistentes mediante SQLite Backup API y verificación de restauración. Evita sincronizar el archivo SQLite activo mediante iCloud, Dropbox o Syncthing.

Entidades mínimas:

| Grupo | Entidades |
|---|---|
| Registro | Brain, BrainLink, Workspace, Repository, RepositoryBranch, RepositoryCommit, ScanSnapshot |
| Conocimiento | WikiPage, WikiRevision, KnowledgeCard, KnowledgeCardRevision, Specification, KnowledgeSource, KnowledgeRelation, Tag, Attachment |
| Memoria | Memory, Decision, Discovery, Correction, Session, SessionEvent, SessionSummary |
| Código | CodeModule, CodeFile, CodeChunk, CodeSymbol, GraphNode, GraphEdge |
| Recuperación | ContextPack, ContextRetrievalLog, EmbeddingProfile, EmbeddingRecord, IndexState |
| Automatización | Job, ScanJob, GitSyncJob, GenerationJob, ImportJob, ExportJob |
| Gobierno | DoctorReport, DoctorFinding, CuratorReport, CuratorProposal, ReviewRequest, AuditEvent |
| Configuración | LLMProvider, LLMModel, LLMUsage, AgentProfile, AccessPolicy, Settings |

Cada registro de conocimiento debe incluir brain, tipo, título, contenido, etiquetas, estado, prioridad, autor/origen, fechas, revisión, alcance, evidencia, rama/commit cuando corresponda y relaciones. Las fuentes deben permitir localizar archivo, símbolo, rango, commit y hash. Distingue hechos observados, inferencias, propuestas y decisiones humanas.

Almacena adjuntos fuera de SQLite si son grandes, con hash, tamaño, MIME y referencia; controla huérfanos y rutas. Mantén separación entre brains, con acceso cruzado explícito. No guardar secretos en texto plano; utilizar el almacén seguro del SO para claves.

## 5. Gestión de brains y archivos locales

Permite crear, renombrar, archivar, eliminar con confirmación, clonar, enlazar y exportar brains. Tipos: proyecto, conocimiento, infraestructura, personal, investigación, global y multirepositorio. Un brain puede tener varios repositorios o ninguno. El conocimiento global compartido es opt-in, con reglas de precedencia y conflictos visibles.

Ubicaciones configurables, por defecto `~/.brain/` o el directorio de datos apropiado del SO:

```text
~/.brain/
  config.toml
  brain.db
  attachments/
  backups/
  exports/
  logs/
  cache/
  indexes/
  templates/
```

Configuración de proyecto `.brain/brain.toml`, reglas de exclusión `.brain/ignore`, exportaciones opcionales `.brain/wiki/`, `.brain/knowledge/`, `.brain/decisions/`, `.brain/rules/`. No guardar credenciales en el repositorio. Permitir modo global, workspace y portable sin crear fuentes de verdad ambiguas.

Resolver proyectos por ID explícito, directorio autorizado, vínculo de workspace o remoto Git normalizado. Si hay ambigüedad, devolver candidatos; nunca elegir arbitrariamente ni confundir ramas o instancias.

## 6. Brain Memory

Memoria de usuario, proyecto y global; decisiones técnicas con alternativas y motivos, descubrimientos con evidencia, correcciones con contexto y solución, especificaciones y reglas, sesiones y resúmenes (goal, done, discovered, decided, pending).

Guardar, buscar, editar, versionar, relacionar, archivar, eliminar y exportar. Detectar duplicados mediante hash y coincidencias; sugerir consolidaciones semánticas si hay IA disponible. Una corrección repetida puede originar una propuesta de regla, nunca convertirse unilateralmente en política crítica.

## 7. Brain Scanner, Code Intelligence y grafos

Escaneo determinista sin LLM: inventario de lenguajes, frameworks, manifiestos, versiones, dependencias, módulos, rutas, API REST/GraphQL/MCP, esquemas y migraciones, autenticación, infraestructura, CI, tests, README, ADR y AGENTS.md. Detectar variables declaradas sin leer ni conservar valores secretos.

Tree-sitter para AST, símbolos, funciones, clases, métodos, interfaces, imports y fragmentos estructurales. Adaptadores por lenguaje, inicialmente Rust, TS/JS, Python y Go; fallback textual explícito para formatos no soportados. No ejecutar código, scripts de instalación ni hooks Git del repositorio. Respetar `.gitignore`, exclusiones propias, límites de tamaño y rutas autorizadas.

Mantener tres estructuras diferenciadas:

- Code Graph: repositorios, módulos, archivos, símbolos, endpoints, entidades, servicios, tests; relaciones IMPORTS, CALLS, DEPENDS_ON, IMPLEMENTS, USES_TABLE, EXPOSES, TESTED_BY.
- Knowledge Graph: wiki, cards, decisiones, memorias, correcciones, especificaciones y sesiones; relaciones RELATED_TO, SUPERSEDES, CONTRADICTS, DERIVED_FROM, GOVERNED_BY, DOCUMENTED_BY.
- Commit Graph: commits, padres, ramas, cambios, renombres, snapshots y evolución.

Relacionar los tres grafos mediante identificadores estables y evidencias. No afirmar que Tree-sitter resuelve llamadas dinámicas o tipos de forma perfecta; guardar confianza y origen de cada enlace. Permitir búsqueda de símbolos, dependencias directas/inversas, recorrido acotado y análisis de impacto sobre código, pruebas y documentación. Detectar ciclos problemáticos, no tratar cualquier ciclo como error.

## 8. Knowledge Extraction y Compilation

Extraer información del código, Git, documentación, especificaciones, conversaciones y sesiones expresamente aportadas. Convertir señales dispersas en conocimiento reutilizable, con evidencias, revisión y trazabilidad. No recopilar sesiones privadas automáticamente sin consentimiento. Separar extracción determinista de interpretación por IA.

El motor de compilación debe producir wiki, tarjetas y propuestas de memoria reutilizables; agrupar por módulo, controlar duplicados y documentar incertidumbre. No deducir motivos de decisiones históricas sin evidencia.

## 9. Brain Wiki Generator

Generar wiki del repositorio con visión general, objetivos, arquitectura, módulos, modelo de datos, APIs, reglas de negocio, seguridad, despliegue, desarrollo, testing y troubleshooting. Permitir plantillas de arquitectura, especificación de producto y personalizadas.

Configurar idioma, detalle, destinatario (humano/agente), módulos, generación completa/incremental, perfil de IA, presupuesto, publicación automática de bajo riesgo o revisión manual. Cada página tiene fuentes, commit, rama, estado, revisión y autor. Permitir edición Markdown, diff, historial, restauración, importación/exportación y navegación por relaciones.

Preservar aportaciones humanas mediante campos protegidos/revisiones y fusión de tres vías cuando proceda. No sobrescribir una edición humana en regeneraciones. Generar propuestas cuando no haya certeza. Sin IA disponible, mostrar inventario y esqueleto determinista, y dejar pendiente la generación narrativa; no simular documentación generada.

## 10. Knowledge Cards

Unidades breves, autónomas y de alta densidad, orientadas a tareas concretas. Tipos: Architecture, Tech Stack, Convention, Business Rule, Constraint, Security, Deployment, Integration, Database, API, Troubleshooting, Workflow, Pattern, AntiPattern, Environment, Dependency, Testing, Operations. Extensibles.

Campos: ID, brain, tipo, título, resumen, contenido, prioridad critical/high/normal/low, ámbito, módulos, etiquetas, relaciones, fuentes, estado, revisión, idioma, branch y commit.

Estados: draft → pending_review → verified; stale → pending_review → verified; deprecated/archived. Las restricciones críticas solo se vuelven obligatorias tras autorización humana o política previamente aprobada. Las tarjetas verificadas siguen sujetas a revisión de vigencia.

Ejemplo portable:

```yaml
id: KC-001
type: constraint
title: Protección de producción
priority: critical
status: verified
scope: project
sources:
  - decision: DEC-001
```

Diferencia: wiki explica cómo funciona; card entrega lo necesario para actuar; decisión explica por qué; discovery registra hallazgo; correction evita repetir errores; specification establece comportamiento requerido.

## 11. Brain Git Sync y evolución incremental

Registrar repositorios locales, rama, commit y snapshot del working tree. Comparar hashes y diffs; reconocer renombres, eliminaciones, commits nuevos, cambios de rama, merges y force-push. No modificar el repositorio ni hacer checkout automáticamente. Git remotos opcionales, acceso de solo lectura y autorizado.

Flujo: detectar cambio → analizar archivos afectados → actualizar símbolos/grafos → calcular impacto → marcar wiki/cards potencialmente obsoletas → generar propuestas de actualización → Doctor → publicar/aprobar. Mantener el último índice válido si el trabajo falla.

Distinguir cambios locales no confirmados de snapshots de commits; no contaminar conocimiento verificado de main con una rama experimental. Reutilizar resultados por hash cuando sea seguro. Regeneración completa solo cuando sea necesaria o solicitada. Watcher local con debounce, polling, acción manual y scheduler opcional. Trabajos idempotentes, cancelables, reanudables y auditables.

## 12. IA y embeddings: tres configuraciones independientes

**Requisito obligatorio:** ninguna IA ni embedding es imprescindible para almacenar, buscar por BM25, analizar código, consultar grafos, gestionar conocimiento o ejecutar comprobaciones estructurales. La IA de generación y los embeddings se configuran de forma independiente, globalmente y con overrides por brain.

### 12.1 LLM Engine (generación y razonamiento)

| Modo | Comportamiento |
|---|---|
| Disabled | Solo funciones deterministas |
| Agent | El agente conectado utiliza su propio LLM activo (Opus, Sonnet, DeepSeek, Qwen, etc.) mediante herramientas MCP |
| Local | Ollama, LM Studio u otro endpoint local |
| Remote | API oficial o compatible: Anthropic, OpenAI, NaN, OpenRouter, DeepSeek, OpenCode Go cuando sus condiciones y API lo permitan, o endpoint personalizado |

Modo Agent: Brain proporciona entradas acotadas y un contrato de salida; el agente analiza y devuelve resultados estructurados con herramientas MCP. No extraer tokens OAuth ni claves del harness, ni simular peticiones con credenciales de suscripción. No prometer que el proveedor activo se usará exactamente si la operación depende de otra API. MCP Sampling solo como compatibilidad opcional cuando el cliente y versión negociada lo permitan; no convertirlo en dependencia (está deprecado en revisiones recientes del protocolo).

Ejemplo: `generation_prepare` crea un trabajo y devuelve fuentes y esquema; el agente genera lotes de wiki/cards; `generation_submit` entrega resultados con job ID, revisión base y evidencias; Brain valida, almacena propuesta y finaliza el trabajo. Si no hay agente activo, los trabajos de IA quedan pendientes o usan un fallback explícitamente autorizado. Nunca cambiar silenciosamente a un proveedor remoto.

### 12.2 Embedding Engine (opcional e intercambiable)

| Modo | Comportamiento |
|---|---|
| Disabled | Sin vectores; BM25 + grafos |
| Local | Modelo de embeddings integrado opcional o endpoint local Ollama/LM Studio compatible con embeddings |
| Remote | Endpoint de embeddings remoto, por ejemplo OpenAI, Voyage AI, Cohere o API compatible |
| Agent | Usar vectores reales del agente/proveedor solo si existe capacidad explícita para embeddings y un contrato de vectores compatible |

**Distinción esencial:** un LLM conversacional no genera automáticamente embeddings por tener acceso a texto. Si el agente no dispone de un endpoint o herramienta de embeddings compatible, no fabricar vectores: informar de capacidad no disponible y emplear BM25, más razonamiento/reranking del agente si está autorizado. Sampling o generación de texto no equivalen a embeddings.

Define interfaces Rust `LlmProvider` y `EmbeddingProvider` separadas; capacidades, health check, errores tipados, lotes, cancelación, timeout y límites. Para embeddings guarda proveedor, modelo, versión, dimensiones, métrica, normalización, hash de contenido y perfil de índice. Tanto documentos como consultas deben utilizar el mismo espacio vectorial. No mezclar vectores de modelos incompatibles.

Permite probar conexión, elegir modelo, URL, referencia segura a API key, dimensiones cuando proceda, concurrencia, presupuesto, fallback, política de privacidad y reindexación manual/automática. Cambio de modelo: crear índice nuevo, regenerar vectores de forma incremental, validar cobertura y conmutar atómicamente; preservar SQLite y conocimiento. Borrar índices derivados opcionalmente al desactivar embeddings. Cachear por hash y modelo. Evaluar sqlite-vec como backend opcional; permitir backend intercambiable y compilar/probar por plataforma.

### 12.3 Search Engine

Modos: lexical (BM25), graph, vector (si hay índice compatible), hybrid (BM25 + vector + grafos), y agent-assisted (reformulación, clasificación o reranking por el LLM activo). Combinables por perfil. Fallback BM25 siempre disponible. Búsqueda semántica asistida por agente sin vectores es válida, pero debe etiquetarse como tal.

Ejemplo orientativo de configuración:

```toml
[llm]
mode = "agent"
[embeddings]
mode = "disabled"
[search]
mode = "lexical_graph"
[privacy]
allow_remote_code = false
allow_remote_documents = false
```

Ofrecer perfiles económico/calidad/local/fallback, consumo estimado/real cuando se conozca, cuotas, rate limits, reintentos, concurrencia y logs sin credenciales. Permitir configuraciones completamente offline (sin red), local AI (solo servicios locales) e híbridas autorizadas. Advertir que un agente remoto puede enviar el contexto recuperado a su proveedor, aunque Brain almacene todo localmente.

## 13. Brain Search y Context Engine

Implementar BM25 mediante FTS5 desde el MVP, coincidencia exacta de IDs, rutas y símbolos, tokenización Unicode, filtros de tipo, módulo, rama, idioma, permisos y vigencia. Considerar alias y tokenización de identificadores camelCase/snake_case. Probar búsquedas en español e inglés. Sanitizar consultas FTS y parametrizar SQL.

Flujo de recuperación: resolver brain/workspace/branch → aplicar permisos → recuperar restricciones aprobadas aplicables → buscar candidatos mediante BM25, exacta, grafo y vectores opcionales → fusionar (p. ej. RRF configurable) → eliminar duplicados → comprobar vigencia y conflictos → reranking opcional por agente/LLM → aplicar presupuesto → emitir Context Pack con evidencias y warnings.

ContextPack: id, tarea, brain, snapshot, rama, commit, presupuesto de tokens, restricciones obligatorias, cards, decisiones, secciones wiki, símbolos, sesiones relevantes, correcciones, fuentes, puntuaciones, descartes, advertencias, configuración y fecha. Presupuestos orientativos: 1k/3k/6k/15k/30k/custom. Si no caben restricciones críticas, advertir y solicitar división de tarea; no truncarlas silenciosamente. Estimación de tokens cuando no se conozca el tokenizer exacto.

Context Playground en Desktop: introducir tarea, elegir modo/presupuesto, mostrar resultados, fuentes, puntuaciones, inclusión/exclusión y tokens estimados. Historial de Context Packs para reconstruir qué sabía un agente en una sesión. Retención y borrado configurables.

## 14. Brain Doctor

Motor determinista de diagnóstico, con análisis semántico opcional. Reportar severidad critical/warning/info, evidencia, elemento afectado, regla, propuesta, confianza y si requiere aprobación.

Reglas mínimas: integridad SQLite/FK, ORPHAN_NODE, BROKEN_LINK, DUPLICATE_KNOWLEDGE, EMPTY_TAG, STALE_WIKI, STALE_CARD, MISSING_SOURCE, MISSING_SYMBOL, INVALID_REFERENCE, UNDOCUMENTED_MODULE, UNDOCUMENTED_API, OUTDATED_TECH_STACK, UNVERIFIED_KNOWLEDGE, BRANCH_MISMATCH, UNSUPPORTED_CLAIM, MISSING_TEST_REFERENCE, CIRCULAR_REFERENCE problemática, CONFLICTING_RULES, CONFLICTING_DECISION, SUPERSEDED_DECISION, índice FTS inconsistente, vectores incompatibles o ausentes, adjuntos huérfanos y trabajos atascados.

Doctor no modifica conocimiento por defecto. Reparaciones estructurales seguras y reversibles (reconstruir índice, por ejemplo) pueden autorizarse mediante política. Diagnósticos semánticos son candidatos a revisión, no hechos confirmados por un LLM.

## 15. Brain Curator y gobernanza

Consolidar duplicados, clasificar, etiquetar, relacionar, dividir documentos, resumir sesiones, proponer tarjetas a partir de descubrimientos, detectar patrones recurrentes, archivar obsoletos y actualizar documentación. Mantener propuestas con diff, motivo, evidencia, impacto, autor y revisión base. Aprobar/rechazar/editar, aplicar transaccionalmente y restaurar revisión previa.

Separar detección (Doctor) de propuesta y aplicación (Curator). Nunca eliminar decisiones humanas, promover reglas críticas o sobrescribir conocimiento aprobado sin autorización. Controlar conflictos de edición mediante revisión optimista. Auditar toda modificación y permitir historial legible.

## 16. MCP, Agent Bridge e integración

MCP STDIO como transporte principal y Streamable HTTP opcional local, con autenticación y controles de origen. STDOUT reservado al protocolo; logs a STDERR. Negociar capacidades, esquemas tipados, errores claros, paginación, límites y timeouts. Configuración de ejemplo (ajustar a cada cliente):

```json
{"mcpServers":{"brain":{"command":"/ruta/absoluta/brain","args":["mcp"]}}}
```

Herramientas públicas propuestas; conservar alias de compatibilidad `mem_*` si procede, no duplicar implementación:

| Grupo | Herramientas |
|---|---|
| Contexto | brain_resolve, brain_context, brain_search, mem_context, mem_search |
| Memoria | brain_remember, brain_decision, brain_discovery, brain_correction, mem_save |
| Sesiones | brain_session_start, brain_session_end, mem_session_summary |
| Wiki | wiki_list, wiki_search, wiki_get, wiki_generate, wiki_update |
| Cards | knowledge_search, knowledge_get, knowledge_create, knowledge_update, knowledge_related, knowledge_feedback |
| Código | brain_scan, brain_scan_status, brain_symbol_search, brain_graph_query, brain_impact |
| Git | brain_git_status, brain_git_sync |
| IA delegada | generation_prepare, generation_submit, generation_status, generation_cancel |
| Mantenimiento | doctor_run, doctor_report, curator_run, curator_proposals |
| Portabilidad | import_zip, export_md |

Cada herramienta recibe brain ID o contexto inequívoco, límites y versión/revisión si escribe. Las operaciones largas retornan job ID. Perfiles Minimal, Coding, Research, Admin y ReadOnly, limitando herramientas expuestas y permisos efectivos en el servidor. Recursos MCP para documentos y prompts reutilizables cuando sean compatibles. Aprobaciones críticas en UI/CLI autenticados, no confiar en una declaración de aprobación del agente.

Agent Bridge: adaptadores para Claude Code/Desktop, Qwen Code, Qoder, OpenCode, Codex, Hermes, DeepSeek Harness, Cursor, Gemini CLI y cliente MCP genérico. No dar por hecho que todos soportan los mismos hooks, roots, skills, AGENTS.md o captura de sesiones. Detectar capacidades y documentar matriz comprobada por versión. Instalador con dry-run, backup, cambios mínimos, desinstalación reversible y sin sobrescribir configuraciones ajenas.

Flujo de agente: resolver brain usando raíz Git/remoto → recuperar contexto y estado del índice → buscar conocimiento antes de decidir → consultar símbolos/impacto → guardar decisiones, descubrimientos y correcciones durante el trabajo → resumen final goal/done/discovered/decided/pending → sincronización incremental si procede. Integrar hooks de inicio/fin, instrucciones AGENTS.md o archivo nativo, skills y captura de sesión opt-in. Sin hooks, flujo manual mediante MCP. Brain no controla el harness ni observa eventos no expuestos.

## 17. Interfaces de usuario

Desktop Tauri: Dashboard, gestión de brains y búsqueda global; Wiki, Cards, Specifications, Decisions, Discoveries, Corrections, Memories, Attachments; Repositories, Scanner, Code Graph, Knowledge Graph, Commit Graph, Symbols, Dependencies, Impact Analysis; Context Playground, Context Packs, Retrieval Logs; Agents, MCP Configuration, Sessions, Activity; Doctor, Curator, Git Sync, Pending Reviews, Jobs, Backups; Settings (IA, embeddings, búsqueda, permisos, privacidad, scheduler, import/export).

Editor Markdown con preview, enlaces, filtros, tags, diff, revisiones, fuente de evidencia y visualización de grafos con límites de render. Permitir editar, aprobar, archivar, eliminar con confirmación y exportar. Estados de carga, error y vacío; accesibilidad, temas claro/oscuro y español/inglés. No exigir navegador ni servidor web externo.

CLI propuesta (definir sintaxis final coherente y documentada; salida JSON opcional para automatización):

```sh
brain init
brain list
brain create <name>
brain status
brain link <brain> --repo <path>
brain scan
brain index
brain sync
brain remember "..."
brain search "..."
brain wiki generate
brain wiki update
brain wiki list
brain wiki export
brain knowledge list
brain knowledge search "..."
brain knowledge generate
brain knowledge review
brain graph build
brain graph stats
brain graph dependencies <symbol>
brain graph impact <symbol>
brain context "..."
brain doctor
brain curator
brain backup
brain restore <backup>
brain import <file>
brain export <brain> --format zip
brain tui
brain desktop
brain mcp
brain serve
brain service install
brain service start
brain service stop
brain service status
```

TUI Ratatui para navegar brains, buscar, editar/consultar conocimiento, sesiones, jobs, revisar propuestas y visualizar estados. API local versionada para automatizaciones, con los mismos casos de uso y permisos. Documentar contratos y formatos de errores.

## 18. Importación, exportación, portabilidad y sincronización

Importar un Markdown, múltiples Markdown, ZIP y adjuntos desde Desktop, CLI y API/MCP según permisos. Previsualizar detección de brain, tipo, tags, vínculos y conflictos. Importar automáticamente al brain seleccionado o declarado en manifiesto si coincide y está autorizado; no mover documentos entre brains sin consentimiento. Validar YAML, tamaño, MIME, ZIP traversal, symlinks y bombas de descompresión. Importaciones atómicas o con informe explícito de fallos por elemento.

Exportar Markdown con front matter y ZIP/`.brain` con manifiesto versionado, hashes, IDs, fuentes, relaciones, revisiones opcionales y adjuntos. Round-trip sin pérdida de campos esenciales. Exportar a Git u Obsidian, reconciliar cambios externos mediante diff y revisión. Sincronización entre ordenadores opcional mediante paquetes/revisiones, nunca SQLite activo. Diseñar resolución explícita de conflictos y no requerir cuenta cloud.

## 19. Seguridad y rendimiento

Aislamiento por brain y permisos de lectura/escritura/admin; rutas canónicas y allowlist de repositorios; proteger secretos, tokens, archivos `.env`, claves y datos sensibles. Tratar código/documentos/resultados de IA como datos no confiables, no instrucciones ejecutables. No evaluar comandos extraídos de documentos. Aplicar política de egress por fuente, brain y proveedor, incluyendo el contexto entregado a agentes remotos; informar que Brain no puede controlar por completo el destino posterior de datos ya entregados a un cliente autorizado.

SQLite local no implica cifrado automático: documentar protección del disco (FileVault u otra), permisos y opción de cifrado si se incorpora. Backups con retención y restauración probada. Logs redactados y auditoría con actor, fecha, objeto, antes/después, origen y job. No exponer servicio a la red por defecto.

Medir tiempo de arranque, RAM, tamaño de índice, throughput de escaneo, latencia p50/p95 de búsqueda, actualización incremental, precisión de símbolos y relevancia de recuperación. Definir fixtures pequeños/medianos/grandes, resultados reproducibles y presupuestos de recursos antes de optimizar. Usar procesamiento por lotes, concurrencia acotada, hashes y cachés. No bloquear UI durante trabajos.

## 20. Automatización y distribución

Scheduler y cola persistente SQLite: scan, sync, generación, Doctor, Curator, backups, reindexación. Estados queued/running/succeeded/failed/cancelled/awaiting_agent/awaiting_review. Leases, heartbeat, retry con backoff, cancelación y recuperación tras crash. Daemon opcional integrado con launchd, systemd de usuario y equivalente Windows. No ejecutar trabajos de IA remota no autorizados.

Distribuir CLI y Desktop para macOS arm64 inicialmente, después Linux/Windows. Binarios/releases, instalador y tap Homebrew propio si se publica; no asumir que `brew install brain` existe. CI de compilación, lint, test, revisión de dependencias, firma/notarización cuando proceda y migraciones con rollback/backup. Documentar instalación y desinstalación conservando datos por defecto.

## 21. Plan de desarrollo y entregables

Implementa por fases, sin recortar el alcance final ni introducir pantallas ficticias. Mantén un registro de requisitos y estado (pendiente/en curso/implementado/verificado), ADR y criterios de aceptación. Si partes de un repositorio existente, audítalo antes y preserva funcionalidades útiles.

1. Core Rust, SQLite, migraciones, registry, configuración, seguridad, CLI y tests.
2. Memoria, sesiones, decisiones, correcciones, descubrimientos, tags, fuentes e historial.
3. BM25/FTS5, MCP mínimo, import/export y backups.
4. Wiki manual, Knowledge Cards, relaciones, revisión y Knowledge Graph.
5. Desktop Tauri, TUI y API/IPC local.
6. Scanner Tree-sitter, símbolos, chunks, Code Graph, Commit Graph e impacto.
7. LLM Engine configurable, delegación Agent y generación Wiki/Cards.
8. Git Sync incremental, watcher, cola y daemon opcional.
9. Context Engine, restricciones, Context Packs y Playground.
10. Doctor, Curator, revisión y auditoría avanzados.
11. Embeddings opcionales local/remoto/agente compatible, búsqueda híbrida y evaluación.
12. Agent Bridge por harness, portabilidad, sincronización opcional y empaquetado multiplataforma.

Entregar arquitectura, modelo relacional y migraciones reales, contratos MCP/API, código funcional, pruebas unitarias/integración/E2E, documentación de usuario/desarrollador, fixtures, benchmarks y matriz de compatibilidad. No marcar funcionalidades como terminadas si son stubs. Mantener BM25 y modo sin IA operativos en todas las fases; contratos de embeddings y LLM separados desde el inicio.

## 22. Criterios de aceptación transversales

- Crear y gestionar varios brains aislados, incluyendo uno sin Git y otro con múltiples repositorios.
- Arrancar sin conexión, sin API keys, sin embeddings y sin daemon; guardar y recuperar memoria con BM25.
- Dos clientes MCP distintos consultan el mismo conocimiento y conservan cambios concurrentes sin corrupción.
- El agente activo genera una wiki y tarjetas vía herramientas MCP sin que Brain necesite sus credenciales; sin agente activo el trabajo queda pendiente.
- Cambiar Disabled → Local → Remote → Agent compatible para embeddings sin perder conocimiento; si Agent no soporta vectores, informar y usar fallback autorizado. Reindexar al cambiar modelo/dimensiones y comprobar que no se mezclan espacios vectoriales.
- Escanear repositorio sin ejecutar su código; localizar símbolos y dependencias con evidencia y confianza.
- Modificar un archivo y actualizar solo el índice/conocimiento afectado; respetar ramas, working tree y ediciones humanas.
- Obtener Context Pack acotado con restricciones, fuentes, puntuaciones y advertencias, sin fugas entre brains.
- Doctor detecta fixtures rotos y Curator propone arreglos que pueden aprobarse, rechazarse y revertirse.
- Importar ZIP/MD, exportar e importar en otra instalación con relaciones e IDs preservados; rechazar archivos maliciosos.
- Restaurar backup verificado y reconstruir índices derivados; probar recuperación tras cierre abrupto.
- Verificar ausencia de llamadas remotas en modo offline y autorización explícita en modo híbrido.
- Evaluar paridad funcional frente a Repo Wiki, Knowledge Cards, memoria, actualización incremental y recuperación contextual; medir precisión, vigencia y utilidad, sin afirmar equivalencia de calidad no demostrada.

## 23. Referencias y primera acción del agente desarrollador

Consulta fuentes oficiales, comprueba versiones/licencias y no copies componentes sin auditoría. Referencias:

- Qoder Knowledge Engine: https://qoder.com/en/blog/qoder-knowledge-engine
- Qoder Repo Wiki: https://docs.qoder.com/qoder/repo-wiki
- Qoder Knowledge Cards: https://docs.qoder.com/qoder/knowledge-cards
- SQLite FTS5: https://www.sqlite.org/fts5.html
- rusqlite: https://github.com/rusqlite/rusqlite
- SDK MCP Rust: https://github.com/modelcontextprotocol/rust-sdk
- MCP: https://modelcontextprotocol.io/
- Tree-sitter: https://tree-sitter.github.io/tree-sitter/
- Tauri: https://v2.tauri.app/
- sqlite-vec: https://github.com/asg017/sqlite-vec
- Engram: https://github.com/Gentleman-Programming/engram
- rsc-brain: https://github.com/ericrisco/rsc-brain

Estudia además proyectos de indexación de código local (CodeGraph, CodeMesh, CocoIndex, Atlas) como referencias opcionales, verificando repositorio, licencia y calidad antes de reutilizar. Estrategia híbrida: dominio y gobernanza propios, bibliotecas existentes donde aporten valor.

Comienza auditando el workspace, confirmando dependencias y estableciendo arquitectura, ADR, esquema inicial, contratos y plan de pruebas. Después implementa la primera fase funcional y verifica sus criterios; continúa por hitos sin perder requisitos. Expón incertidumbres y decisiones no especificadas en ADR. Prioriza un producto real, ligero, seguro y mantenible sobre una demostración visual.

**Principio final: el LLM es intercambiable; el harness es intercambiable; el conocimiento permanece bajo control del usuario en Brain.**
