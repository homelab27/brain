# Agent Bridge — retirado en 2.0.0

Brain 1.x incluía `brain agents` (crate `brain-agent`): un instalador con rollback para MCP, hooks y skills en Claude Code, Cursor, Qwen Code, Qoder, Codex, OpenCode, Copilot, Pi y dsh. En 2.0.0 se retiró: el conocimiento ya no está encerrado en SQLite y no necesita integración por harness para ser legible.

## Integración vigente

1. **Plugin de Claude** (`claude plugin install brain@homelab27`): MCP STDIO, hook `SessionStart`/`Stop` y skills `brain-retomar`/`brain-cerrar`. Ver [`plugins/brain/README.md`](../plugins/brain/README.md).
2. **Manejo directo sobre ficheros**: cada cerebro trae `AGENTS.md`; cualquier agente lee `wiki/index.md` y las páginas con sus herramientas de ficheros.
3. **CLI**: `brain context --budget 3000` imprime el contexto acotado; `brain search` y `brain doctor` operan sobre el mismo repo.
4. **MCP manual**: añade a la configuración del harness `{"command":"brain","args":["--brain","<slug>","mcp"]}`.
5. **Plugin DSH** (`plugins/dsh-brain-local`): bundle Cordis host-only para DeepSeek Harness 0.3.0-rc.4; inyecta contexto en `agent/created` y recuerda documentar en `agent/turn-stopping`.

No hay instalador ni archivos de estado por harness: si quieres integrar otro cliente, usa el CLI o declara el servidor MCP en su configuración.
