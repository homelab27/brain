# ADR-004: Configuración, rutas y seguridad local

- Estado: aceptado
- Fecha: 2026-12-06

## Contexto

Brain es una herramienta local de un solo usuario. El riesgo principal no es multiusuario remoto, sino pérdida de datos, rutas ambiguas, permisos laxos y filtrado accidental de secretos.

## Decisión

- Directorio de datos por defecto `~/.brain/`; configurable con `--home` o `BRAIN_HOME`.
- Estructura: `config.toml`, `brain.db`, `attachments/`, `backups/`, `exports/`, `logs/`, `cache/`, `indexes/` y `templates/`.
- `config.toml` no contiene credenciales; las claves se guardarán en el almacén seguro del sistema cuando existan proveedores.
- En Unix, directorios con permisos `0700` y `config.toml`/base de datos con `0600`. SQLite no cifra por defecto: se documenta FileVault u equivalente.
- El slug del brain se valida (minúsculas ASCII, dígitos y `-`) y es estable al renombrar. Los nombres se normalizan a slug.
- Toda operación de datos filtra por `brain_id`; archivar es reversible y eliminar exige `--yes`.
- Brain no abre red por defecto ni ejecuta código de los repositorios analizados.

## Consecuencias

- Una instalación nueva crea su layout y su configuración de forma determinista.
- Los backups y la restauración se añadirán sobre la API de backup de SQLite sin cambiar estas rutas.
- El cifrado del disco queda fuera del alcance inicial y se documenta como responsabilidad del sistema operativo.
