# ADR-016: Agent Bridge, portabilidad y distribución

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

La fase 14 conecta Brain con los harnesses del usuario sin acoplarse a uno concreto y cierra la portabilidad y distribución.

## Decisión

- Agent Bridge con adaptadores para Claude Code/Desktop, Cursor, Qwen Code, Qoder, Codex, OpenCode y Gemini CLI, más un cliente MCP genérico.
- La instalación escribe configuración de proyecto (`.mcp.json`, `.cursor/mcp.json`, `.qwen/settings.json`, `.qoder/mcp.json`, `.codex/config.toml`, `opencode.json`, `.gemini/settings.json`) con formatos JSON/TOML/OpenCode documentados. El adaptador genérico imprime el snippet sin escribir.
- Instalación reversible: dry-run, backup del archivo previo, manifiesto en `agent-installs.json` y desinstalación quirúrgica que retira solo lo añadido por Brain sin tocar servidores MCP ajenos ni ediciones posteriores del usuario.
- Instrucciones opcionales mediante un bloque delimitado en `AGENTS.md` (`brain:begin`/`brain:end`), eliminable sin alterar el resto del archivo.
- Matriz de capacidades por harness (hooks, skills, notas) sin asumir paridad entre versiones. No se instalan hooks ni skills automáticamente; la captura de sesión es opt-in vía herramientas MCP.
- Actualización 2026-12-08: hooks de sesión y skills nativas son opt-in con `--hooks` y `--skills`; en Pi y OpenCode se materializan como módulos JS generados (extensión y plugin) con inyección en el system prompt. El alcance (`workspace` o `global`) lo elige el usuario y `install` amplía instalaciones existentes sin desinstalar ni tocar el MCP. El hook de inicio inyecta un Context Pack de solo lectura; el de cierre propone `brain_session_summary` sin escribir. Se mantiene backup, manifiesto y desinstalación quirúrgica (solo se retiran las entradas de Brain; el backup se conserva como red de seguridad pero no se restaura por encima de ediciones posteriores), y los harnesses sin mecanismo estable se omiten con aviso y quedan reflejados en la matriz. Actualización 2026-12-08 (v0.8.1): la desinstalación deja de restaurar el backup completo y elimina únicamente las claves y hooks de Brain, preservando lo que la persona añada después. En v0.8.2 el manifiesto guarda el hash de cada módulo JS instalado: si el módulo fue editado después, se conserva al desinstalar en lugar de borrarse. En v0.8.3 la desinstalación es transaccional: captura snapshots de ficheros, skills y AGENTS.md y, ante cualquier error, restaura todo y conserva el manifiesto.
- Portabilidad: exportación Markdown/ZIP e importación con IDs preservados, duplicados reportados y rechazo de archivos inseguros. Backups SQLite verificados y Git Sync en solo lectura completan la sincronización; nunca se sincroniza el archivo SQLite activo ni se requiere cuenta cloud.
- Distribución: workflow de release por tag `v*` que compila `brain` en Linux y macOS y sube artefactos. Firma/notarización y Homebrew quedan pendientes.
- La matriz de rutas debe verificarse por versión del harness; algunas instalaciones de Codex usan configuración global.

## Consecuencias

- Cambiar de agente no pierde conocimiento ni obliga a reinstalar Brain.
- El instalador es seguro por defecto: dry-run, backup y desinstalación reversible que conserva las ediciones posteriores.
- La integración profunda por hooks requiere trabajo específico por harness y versión.
