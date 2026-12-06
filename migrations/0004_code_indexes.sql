-- Fase 6: índices para símbolos y chunks de código.
CREATE INDEX idx_symbols_name ON code_symbols(name);
CREATE INDEX idx_chunks_file ON code_chunks(file_id);
CREATE INDEX idx_files_repo_hash ON code_files(repository_id, content_hash);
