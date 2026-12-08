-- Metadatos del índice ANN por perfil de embeddings.
-- La tabla virtual de sqlite-vec se crea al construir el índice, porque su
-- dimensión depende del perfil y la extensión puede no estar disponible.
CREATE TABLE embedding_ann_indexes (
  profile_id TEXT PRIMARY KEY REFERENCES embedding_profiles(id) ON DELETE CASCADE,
  table_name TEXT NOT NULL,
  dimensions INTEGER NOT NULL CHECK (dimensions > 0),
  entries INTEGER NOT NULL DEFAULT 0 CHECK (entries >= 0),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
