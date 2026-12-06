# ADR-014: LLM Engine, delegación Agent y generación

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 8 permite generar wiki y Knowledge Cards sin que la IA sea obligatoria ni se acople a un proveedor concreto.

## Decisión

- Modos de generación independientes del resto de Brain: `disabled`, `agent`, `local` y `remote`, configurados en `[llm]` de `config.toml` (`mode`, `provider`, `model`, `base_url`, `api_key_env`).
- Modo Agent: Brain crea un job `generation` en `awaiting_agent`, construye un Context Pack y devuelve el schema. El agente genera y entrega los items mediante MCP (`generation_prepare`, `generation_submit`, `generation_status`, `generation_cancel`). Brain no extrae tokens OAuth ni claves del harness.
- Modos Local/Remote: cliente HTTP compatible con OpenAI Chat Completions (`/chat/completions`) sobre `base_url` + `model`. La API key se lee de la variable de entorno indicada y nunca se guarda. Local permite proveedores sin clave (Ollama/LM Studio).
- El prompt exige un array JSON de items; Brain valida schema, tipos `wiki`/`card`, límite de 50 y contenido. Los items se guardan en `pending_review` con metadata `generated`, `job_id`, tipo y tarea, y slug único con sufijo si colisiona.
- Nunca se sobrescribe conocimiento existente ni ediciones humanas: la generación crea propuestas revisables.
- Jobs persistidos con estados `awaiting_agent`, `succeeded`, `failed` y `cancelled`; el resultado contiene los ids creados. Un fallo remoto marca el job como fallido.
- CLI: `llm status`, `generate wiki|card|submit|status|list|cancel`. MCP: `generation_*`. El resto de funciones (BM25, grafos, contexto, Doctor) siguen funcionando sin IA.

## Consecuencias

- La IA es intercambiable y opcional; el agente activo puede generar sin credenciales de Brain.
- La calidad de generación depende del proveedor; los items requieren revisión humana antes de verificarse.
- Streaming, contabilidad fina de tokens y reranking quedan para fases posteriores.
