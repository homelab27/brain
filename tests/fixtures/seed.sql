-- Fixtures mínimos para pruebas de esquema.
INSERT INTO brains (id, slug, name, description, kind) VALUES
 ('br-homelab','homelab27','Homelab27','Infraestructura doméstica','infrastructure'),
 ('br-brain','brain','Brain','Conocimiento del proyecto Brain','project');

INSERT INTO knowledge_items (id, brain_id, type, slug, title, summary, content, status, priority, scope, author, source) VALUES
 ('it-wiki-arch','br-brain','wiki','arquitectura','Arquitectura de Brain','Resumen de componentes','Brain usa Rust y SQLite con FTS5 y BM25 para búsqueda léxica local.','active','high','brain','destroyer','manual'),
 ('it-dec-stack','br-brain','decision','stack-rust','Stack Rust + SQLite','Decisión de stack','Se elige Rust y SQLite por rendimiento y distribución local.','accepted','critical','brain','destroyer','manual'),
 ('it-card-fts','br-brain','card','fts5','FTS5 con BM25','Tarjeta de búsqueda','FTS5 ofrece BM25 real y tokenización Unicode en SQLite.','verified','normal','project','destroyer','scan'),
 ('it-mem-homelab','br-homelab','memory','nodos','Nodos del homelab','Memoria operativa','node1 y node2 ejecutan servicios; Mac Studio para IA local.','active','normal','brain','destroyer','manual');

INSERT INTO decision_details (item_id, rationale, alternatives, consequences) VALUES
 ('it-dec-stack','Rendimiento, baja RAM y binario único.','[{"option":"Go + SQLite","rejected":"se prefirió Rust"},{"option":"TypeScript","rejected":"requiere runtime"}]','Un workspace Cargo y migraciones SQLite.');

INSERT INTO knowledge_revisions (id, item_id, revision, title, summary, content, author) VALUES
 ('rev-1','it-wiki-arch',1,'Arquitectura de Brain','Resumen de componentes','Brain usa Rust y SQLite con FTS5 y BM25 para búsqueda léxica local.','destroyer');

INSERT INTO knowledge_sources (id, item_id, kind, path, start_line, end_line, commit_hash) VALUES
 ('src-1','it-wiki-arch','file','docs/Brain-Prompt-Maestro.md',1,10,'8f72a26');

INSERT INTO tags (id, brain_id, name) VALUES
 ('tag-rust','br-brain','rust'), ('tag-local','br-brain','local-first'), ('tag-infra','br-homelab','infra');

INSERT INTO item_tags (item_id, tag_id) VALUES
 ('it-dec-stack','tag-rust'), ('it-dec-stack','tag-local'), ('it-mem-homelab','tag-infra');

INSERT INTO knowledge_relations (id, brain_id, source_id, target_id, relation_type) VALUES
 ('rel-1','br-brain','it-card-fts','it-wiki-arch','documented_by');

INSERT INTO sessions (id, brain_id, goal, agent, client, status) VALUES
 ('ses-1','br-brain','Probar el esquema','Qoder CLI','Qoder','closed');
INSERT INTO session_events (id, session_id, seq, kind) VALUES ('ev-1','ses-1',1,'start');
INSERT INTO session_summaries (id, session_id, goal, done, decided) VALUES
 ('sum-1','ses-1','Probar el esquema','["cargar fixture"]','["usar FTS5"]');

INSERT INTO graph_nodes (id, brain_id, graph, kind, ref_id, label) VALUES
 ('gn-1','br-brain','knowledge','item','it-wiki-arch','Arquitectura'),
 ('gn-2','br-brain','knowledge','item','it-card-fts','FTS5');
INSERT INTO graph_edges (id, brain_id, graph, source_node_id, target_node_id, relation) VALUES
 ('ge-1','br-brain','knowledge','gn-2','gn-1','documents');

INSERT INTO llm_providers (id, brain_id, name, kind, protocol, base_url) VALUES
 ('llm-1','br-brain','Ollama local','local','ollama','http://127.0.0.1:11434');
INSERT INTO llm_models (id, provider_id, model_id, display_name) VALUES
 ('model-1','llm-1','llama3.2','Llama 3.2');

INSERT INTO jobs (id, brain_id, kind, status) VALUES ('job-1','br-brain','scan','queued');

INSERT INTO doctor_reports (id, brain_id, status) VALUES ('dr-1','br-brain','completed');
INSERT INTO doctor_findings (id, report_id, rule_id, severity, item_id, message, status) VALUES
 ('df-1','dr-1','MISSING_SOURCE','warning','it-card-fts','La tarjeta no enlaza a un símbolo','open');
INSERT INTO curator_proposals (id, brain_id, kind, status, item_id, reason) VALUES
 ('cp-1','br-brain','merge','proposed','it-wiki-arch','Consolidar contenido duplicado');

INSERT INTO settings (key, value) VALUES ('schema.fixture','{"seeded":true}');
