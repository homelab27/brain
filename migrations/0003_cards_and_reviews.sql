-- Fase 4: tipo de Knowledge Card.
ALTER TABLE knowledge_items ADD COLUMN card_type TEXT;

CREATE INDEX idx_items_card_type ON knowledge_items(brain_id, type, card_type);
