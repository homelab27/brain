-- Fase 13: índice para búsquedas vectoriales por perfil.
CREATE INDEX idx_embedding_records_profile
  ON embedding_records(profile_id, item_type, item_id);
