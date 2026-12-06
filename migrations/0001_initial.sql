-- Brain - esquema inicial (v1)
-- Fuente de verdad: SQLite. Timestamps ISO-8601 UTC en TEXT.

CREATE TABLE brains (
  id TEXT PRIMARY KEY,
  slug TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  kind TEXT NOT NULL DEFAULT 'project' CHECK (kind IN ('project','knowledge','infrastructure','personal','research','global','multi_repo')),
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','archived')),
  settings TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(settings)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE brain_links (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  target_brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  kind TEXT NOT NULL DEFAULT 'related' CHECK (kind IN ('related','shared','parent','child')),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (brain_id, target_brain_id, kind)
);

CREATE TABLE workspaces (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  root_path TEXT NOT NULL,
  settings TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(settings)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (brain_id, root_path)
);

CREATE TABLE repositories (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  remote_url TEXT NOT NULL DEFAULT '',
  root_path TEXT NOT NULL,
  default_branch TEXT NOT NULL DEFAULT 'main',
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (brain_id, root_path)
);

CREATE TABLE repository_branches (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  head_commit TEXT,
  is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0,1)),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (repository_id, name)
);

CREATE TABLE repository_commits (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  commit_hash TEXT NOT NULL,
  parent_hash TEXT,
  author TEXT,
  committed_at TEXT,
  summary TEXT NOT NULL DEFAULT '',
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  UNIQUE (repository_id, commit_hash)
);

CREATE TABLE scan_snapshots (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  branch TEXT NOT NULL,
  commit_hash TEXT,
  working_tree_hash TEXT,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','running','indexed','failed')),
  stats TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(stats)),
  started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  finished_at TEXT
);

CREATE TABLE knowledge_items (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  type TEXT NOT NULL CHECK (type IN ('wiki','card','specification','memory','decision','discovery','correction','rule')),
  slug TEXT NOT NULL,
  title TEXT NOT NULL,
  summary TEXT NOT NULL DEFAULT '',
  content TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','pending_review','verified','active','accepted','proposed','deprecated','superseded','archived')),
  priority TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('critical','high','normal','low')),
  scope TEXT NOT NULL DEFAULT 'brain' CHECK (scope IN ('brain','project','workspace','global')),
  language TEXT,
  branch TEXT,
  commit_hash TEXT,
  revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
  author TEXT,
  source TEXT NOT NULL DEFAULT 'manual' CHECK (source IN ('manual','scan','agent','import','curator','doctor')),
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  deleted_at TEXT,
  UNIQUE (brain_id, type, slug)
);

CREATE TABLE knowledge_revisions (
  id TEXT PRIMARY KEY,
  item_id TEXT NOT NULL REFERENCES knowledge_items(id) ON DELETE CASCADE,
  revision INTEGER NOT NULL,
  title TEXT NOT NULL,
  summary TEXT NOT NULL DEFAULT '',
  content TEXT NOT NULL DEFAULT '',
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  author TEXT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (item_id, revision)
);

CREATE TABLE knowledge_sources (
  id TEXT PRIMARY KEY,
  item_id TEXT NOT NULL REFERENCES knowledge_items(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('file','symbol','commit','url','session','decision','card')),
  path TEXT,
  symbol TEXT,
  start_line INTEGER,
  end_line INTEGER,
  commit_hash TEXT,
  content_hash TEXT,
  url TEXT,
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE tags (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  UNIQUE (brain_id, name)
);

CREATE TABLE item_tags (
  item_id TEXT NOT NULL REFERENCES knowledge_items(id) ON DELETE CASCADE,
  tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  PRIMARY KEY (item_id, tag_id)
);

CREATE TABLE knowledge_relations (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  source_id TEXT NOT NULL REFERENCES knowledge_items(id) ON DELETE CASCADE,
  target_id TEXT NOT NULL REFERENCES knowledge_items(id) ON DELETE CASCADE,
  relation_type TEXT NOT NULL CHECK (relation_type IN ('related_to','supersedes','contradicts','derived_from','governed_by','documented_by','solves','documents','supports')),
  confidence REAL NOT NULL DEFAULT 1.0 CHECK (confidence >= 0 AND confidence <= 1),
  origin TEXT NOT NULL DEFAULT 'manual' CHECK (origin IN ('manual','scan','agent','curator','doctor')),
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (brain_id, source_id, target_id, relation_type)
);

CREATE TABLE attachments (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  item_id TEXT REFERENCES knowledge_items(id) ON DELETE SET NULL,
  file_name TEXT NOT NULL,
  mime TEXT NOT NULL DEFAULT 'application/octet-stream',
  size_bytes INTEGER NOT NULL DEFAULT 0 CHECK (size_bytes >= 0),
  sha256 TEXT NOT NULL,
  storage_path TEXT NOT NULL,
  last_seen_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE decision_details (
  item_id TEXT PRIMARY KEY REFERENCES knowledge_items(id) ON DELETE CASCADE,
  rationale TEXT NOT NULL DEFAULT '',
  alternatives TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(alternatives)),
  consequences TEXT NOT NULL DEFAULT '',
  superseded_by TEXT REFERENCES knowledge_items(id) ON DELETE SET NULL
);

CREATE TABLE correction_details (
  item_id TEXT PRIMARY KEY REFERENCES knowledge_items(id) ON DELETE CASCADE,
  context TEXT NOT NULL DEFAULT '',
  solution TEXT NOT NULL DEFAULT '',
  prevents TEXT NOT NULL DEFAULT ''
);

CREATE TABLE discovery_details (
  item_id TEXT PRIMARY KEY REFERENCES knowledge_items(id) ON DELETE CASCADE,
  evidence TEXT NOT NULL DEFAULT '',
  confidence REAL NOT NULL DEFAULT 0.5 CHECK (confidence >= 0 AND confidence <= 1)
);

CREATE TABLE sessions (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  goal TEXT NOT NULL DEFAULT '',
  agent TEXT,
  client TEXT,
  status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','closed')),
  summary TEXT,
  started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  closed_at TEXT,
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata))
);

CREATE TABLE session_events (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,
  kind TEXT NOT NULL,
  payload TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(payload)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (session_id, seq)
);

CREATE TABLE session_summaries (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  goal TEXT NOT NULL DEFAULT '',
  done TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(done)),
  discovered TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(discovered)),
  decided TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(decided)),
  pending TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(pending)),
  notes TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE code_modules (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  name TEXT NOT NULL,
  language TEXT,
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (repository_id, path)
);

CREATE TABLE code_files (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  module_id TEXT REFERENCES code_modules(id) ON DELETE SET NULL,
  path TEXT NOT NULL,
  language TEXT,
  content_hash TEXT NOT NULL DEFAULT '',
  size_bytes INTEGER NOT NULL DEFAULT 0 CHECK (size_bytes >= 0),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (repository_id, path)
);

CREATE TABLE code_chunks (
  id TEXT PRIMARY KEY,
  file_id TEXT NOT NULL REFERENCES code_files(id) ON DELETE CASCADE,
  start_line INTEGER NOT NULL,
  end_line INTEGER NOT NULL,
  kind TEXT NOT NULL DEFAULT 'text',
  content TEXT NOT NULL DEFAULT '',
  content_hash TEXT NOT NULL DEFAULT '',
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  CHECK (end_line >= start_line)
);

CREATE TABLE code_symbols (
  id TEXT PRIMARY KEY,
  file_id TEXT NOT NULL REFERENCES code_files(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  kind TEXT NOT NULL,
  start_line INTEGER,
  end_line INTEGER,
  signature TEXT,
  parent_id TEXT REFERENCES code_symbols(id) ON DELETE CASCADE,
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata))
);

CREATE TABLE graph_nodes (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  graph TEXT NOT NULL CHECK (graph IN ('code','knowledge','commit')),
  kind TEXT NOT NULL,
  ref_id TEXT NOT NULL,
  label TEXT NOT NULL DEFAULT '',
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  UNIQUE (brain_id, graph, ref_id)
);

CREATE TABLE graph_edges (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  graph TEXT NOT NULL CHECK (graph IN ('code','knowledge','commit')),
  source_node_id TEXT NOT NULL REFERENCES graph_nodes(id) ON DELETE CASCADE,
  target_node_id TEXT NOT NULL REFERENCES graph_nodes(id) ON DELETE CASCADE,
  relation TEXT NOT NULL,
  confidence REAL NOT NULL DEFAULT 1.0 CHECK (confidence >= 0 AND confidence <= 1),
  origin TEXT NOT NULL DEFAULT 'manual' CHECK (origin IN ('manual','scan','agent','curator','doctor')),
  metadata TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(metadata)),
  UNIQUE (brain_id, graph, source_node_id, target_node_id, relation)
);

CREATE TABLE context_packs (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  task TEXT NOT NULL,
  budget_tokens INTEGER NOT NULL CHECK (budget_tokens > 0),
  estimated_tokens INTEGER NOT NULL DEFAULT 0,
  branch TEXT,
  commit_hash TEXT,
  snapshot_id TEXT REFERENCES scan_snapshots(id) ON DELETE SET NULL,
  config TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(config)),
  payload TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(payload)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE context_retrieval_logs (
  id TEXT PRIMARY KEY,
  context_pack_id TEXT NOT NULL REFERENCES context_packs(id) ON DELETE CASCADE,
  query TEXT NOT NULL DEFAULT '',
  mode TEXT NOT NULL DEFAULT 'lexical',
  candidates INTEGER NOT NULL DEFAULT 0,
  included INTEGER NOT NULL DEFAULT 0,
  tokens INTEGER NOT NULL DEFAULT 0,
  latency_ms INTEGER NOT NULL DEFAULT 0,
  warnings TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(warnings)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE embedding_profiles (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  dimensions INTEGER NOT NULL CHECK (dimensions > 0),
  metric TEXT NOT NULL DEFAULT 'cosine',
  normalized INTEGER NOT NULL DEFAULT 1 CHECK (normalized IN (0,1)),
  config TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(config)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (brain_id, provider, model, dimensions)
);

CREATE TABLE embedding_records (
  id TEXT PRIMARY KEY,
  profile_id TEXT NOT NULL REFERENCES embedding_profiles(id) ON DELETE CASCADE,
  item_type TEXT NOT NULL CHECK (item_type IN ('knowledge','code_symbol','code_file','code_chunk')),
  item_id TEXT NOT NULL,
  content_hash TEXT NOT NULL,
  dimensions INTEGER NOT NULL CHECK (dimensions > 0),
  vector BLOB NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (profile_id, item_type, item_id, content_hash)
);

CREATE TABLE index_states (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  index_kind TEXT NOT NULL CHECK (index_kind IN ('fts','vector','graph')),
  profile_id TEXT REFERENCES embedding_profiles(id) ON DELETE SET NULL,
  status TEXT NOT NULL DEFAULT 'stale' CHECK (status IN ('fresh','stale','building','failed')),
  indexed_items INTEGER NOT NULL DEFAULT 0,
  total_items INTEGER NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  UNIQUE (brain_id, index_kind, profile_id)
);

CREATE TABLE jobs (
  id TEXT PRIMARY KEY,
  brain_id TEXT REFERENCES brains(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('scan','git_sync','generation','import','export','doctor','curator','backup','reindex')),
  status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','succeeded','failed','cancelled','awaiting_agent','awaiting_review')),
  priority INTEGER NOT NULL DEFAULT 0,
  payload TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(payload)),
  result TEXT,
  attempts INTEGER NOT NULL DEFAULT 0,
  max_attempts INTEGER NOT NULL DEFAULT 3,
  lease_owner TEXT,
  lease_expires_at TEXT,
  heartbeat_at TEXT,
  scheduled_at TEXT,
  started_at TEXT,
  finished_at TEXT,
  error TEXT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE doctor_reports (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  status TEXT NOT NULL DEFAULT 'completed',
  stats TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(stats)),
  started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  finished_at TEXT
);

CREATE TABLE doctor_findings (
  id TEXT PRIMARY KEY,
  report_id TEXT NOT NULL REFERENCES doctor_reports(id) ON DELETE CASCADE,
  rule_id TEXT NOT NULL,
  severity TEXT NOT NULL CHECK (severity IN ('critical','warning','info')),
  item_id TEXT REFERENCES knowledge_items(id) ON DELETE SET NULL,
  message TEXT NOT NULL,
  evidence TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(evidence)),
  proposal TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(proposal)),
  confidence REAL NOT NULL DEFAULT 1.0 CHECK (confidence >= 0 AND confidence <= 1),
  requires_approval INTEGER NOT NULL DEFAULT 0 CHECK (requires_approval IN (0,1)),
  status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','acknowledged','resolved','dismissed'))
);

CREATE TABLE curator_reports (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  stats TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(stats)),
  started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
  finished_at TEXT
);

CREATE TABLE curator_proposals (
  id TEXT PRIMARY KEY,
  report_id TEXT REFERENCES curator_reports(id) ON DELETE SET NULL,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  kind TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'proposed' CHECK (status IN ('proposed','approved','rejected','applied','reverted')),
  item_id TEXT REFERENCES knowledge_items(id) ON DELETE SET NULL,
  diff TEXT NOT NULL DEFAULT '',
  reason TEXT NOT NULL DEFAULT '',
  evidence TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(evidence)),
  impact TEXT NOT NULL DEFAULT '',
  author TEXT,
  base_revision INTEGER,
  applied_at TEXT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE review_requests (
  id TEXT PRIMARY KEY,
  brain_id TEXT NOT NULL REFERENCES brains(id) ON DELETE CASCADE,
  proposal_id TEXT REFERENCES curator_proposals(id) ON DELETE CASCADE,
  item_id TEXT REFERENCES knowledge_items(id) ON DELETE CASCADE,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','rejected')),
  requested_by TEXT,
  resolved_by TEXT,
  resolved_at TEXT,
  notes TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE audit_events (
  id TEXT PRIMARY KEY,
  brain_id TEXT REFERENCES brains(id) ON DELETE SET NULL,
  actor TEXT,
  action TEXT NOT NULL,
  object_type TEXT NOT NULL,
  object_id TEXT,
  before_state TEXT NOT NULL DEFAULT 'null' CHECK (json_valid(before_state)),
  after_state TEXT NOT NULL DEFAULT 'null' CHECK (json_valid(after_state)),
  origin TEXT,
  job_id TEXT REFERENCES jobs(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE llm_providers (
  id TEXT PRIMARY KEY,
  brain_id TEXT REFERENCES brains(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('disabled','agent','local','remote')),
  protocol TEXT NOT NULL CHECK (protocol IN ('anthropic_messages','openai_chat','openai_responses','ollama','custom')),
  base_url TEXT NOT NULL DEFAULT '',
  secret_ref TEXT,
  config TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(config)),
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE llm_models (
  id TEXT PRIMARY KEY,
  provider_id TEXT NOT NULL REFERENCES llm_providers(id) ON DELETE CASCADE,
  model_id TEXT NOT NULL,
  display_name TEXT NOT NULL DEFAULT '',
  context_window INTEGER,
  capabilities TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(capabilities)),
  UNIQUE (provider_id, model_id)
);

CREATE TABLE llm_usage (
  id TEXT PRIMARY KEY,
  brain_id TEXT REFERENCES brains(id) ON DELETE SET NULL,
  provider_id TEXT REFERENCES llm_providers(id) ON DELETE SET NULL,
  model_id TEXT,
  job_id TEXT REFERENCES jobs(id) ON DELETE SET NULL,
  input_tokens INTEGER NOT NULL DEFAULT 0,
  output_tokens INTEGER NOT NULL DEFAULT 0,
  cost REAL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE TABLE agent_profiles (
  id TEXT PRIMARY KEY,
  brain_id TEXT REFERENCES brains(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  harness TEXT,
  profile TEXT NOT NULL DEFAULT 'coding' CHECK (profile IN ('minimal','coding','research','admin','read_only')),
  tools TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(tools)),
  config TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(config)),
  UNIQUE (brain_id, name)
);

CREATE TABLE access_policies (
  id TEXT PRIMARY KEY,
  brain_id TEXT REFERENCES brains(id) ON DELETE CASCADE,
  subject TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('reader','writer','admin')),
  scope TEXT NOT NULL DEFAULT 'brain',
  config TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(config)),
  UNIQUE (brain_id, subject, role, scope)
);

CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL CHECK (json_valid(value)),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

-- Busqueda lexica BM25 sobre el contenido de conocimiento.
CREATE VIRTUAL TABLE knowledge_fts USING fts5(
  title,
  summary,
  content,
  content='knowledge_items',
  content_rowid='rowid',
  tokenize='unicode61 remove_diacritics 2'
);

CREATE TRIGGER knowledge_items_ai AFTER INSERT ON knowledge_items BEGIN
  INSERT INTO knowledge_fts(rowid, title, summary, content)
  VALUES (new.rowid, new.title, new.summary, new.content);
END;

CREATE TRIGGER knowledge_items_ad AFTER DELETE ON knowledge_items BEGIN
  INSERT INTO knowledge_fts(knowledge_fts, rowid, title, summary, content)
  VALUES ('delete', old.rowid, old.title, old.summary, old.content);
END;

CREATE TRIGGER knowledge_items_au AFTER UPDATE ON knowledge_items BEGIN
  INSERT INTO knowledge_fts(knowledge_fts, rowid, title, summary, content)
  VALUES ('delete', old.rowid, old.title, old.summary, old.content);
  INSERT INTO knowledge_fts(rowid, title, summary, content)
  VALUES (new.rowid, new.title, new.summary, new.content);
END;

CREATE INDEX idx_items_brain_type_status ON knowledge_items(brain_id, type, status);
CREATE INDEX idx_items_brain_updated ON knowledge_items(brain_id, updated_at DESC);
CREATE INDEX idx_items_deleted ON knowledge_items(brain_id, deleted_at);
CREATE INDEX idx_revisions_item ON knowledge_revisions(item_id, revision DESC);
CREATE INDEX idx_sources_item ON knowledge_sources(item_id);
CREATE INDEX idx_relations_source ON knowledge_relations(source_id);
CREATE INDEX idx_relations_target ON knowledge_relations(target_id);
CREATE INDEX idx_attachments_item ON attachments(item_id);
CREATE INDEX idx_sessions_brain_status ON sessions(brain_id, status);
CREATE INDEX idx_session_events_session ON session_events(session_id, seq);
CREATE INDEX idx_files_repo ON code_files(repository_id, path);
CREATE INDEX idx_symbols_file ON code_symbols(file_id);
CREATE INDEX idx_graph_nodes_brain ON graph_nodes(brain_id, graph);
CREATE INDEX idx_graph_edges_source ON graph_edges(source_node_id);
CREATE INDEX idx_context_packs_brain ON context_packs(brain_id, created_at DESC);
CREATE INDEX idx_jobs_status ON jobs(status, scheduled_at);
CREATE INDEX idx_findings_report ON doctor_findings(report_id, severity);
CREATE INDEX idx_proposals_brain_status ON curator_proposals(brain_id, status);
CREATE INDEX idx_audit_brain_created ON audit_events(brain_id, created_at DESC);
