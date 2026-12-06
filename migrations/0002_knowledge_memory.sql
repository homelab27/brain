-- Fase 2: hash de contenido para detectar duplicados.
ALTER TABLE knowledge_items ADD COLUMN content_hash TEXT NOT NULL DEFAULT '';

CREATE INDEX idx_items_hash ON knowledge_items(brain_id, type, content_hash);
