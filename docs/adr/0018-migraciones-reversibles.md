# ADR-018: Migraciones reversibles

- Estado: aceptado
- Fecha: 2026-12-08

## Contexto

El esquema se aplicaba solo hacia delante: `MIGRATIONS` registraba cada versión en `schema_migrations` sin un camino de vuelta. Inspeccionar o recuperar un esquema anterior exigía restaurar un backup completo, y no había forma de validar una migración concreta.

## Decisión

- Cada versión desde la 2 tiene un fichero `.down.sql` registrado en `DOWN_MIGRATIONS`.
- `Storage::migration_status` devuelve la versión actual, las aplicadas y las pendientes.
- `Storage::rollback_to(target)` revierte en orden descendente dentro de una única transacción y elimina las filas correspondientes de `schema_migrations`.
- La versión mínima es la 1; no se revierte por debajo. Si falta un down o el objetivo es inválido, se rechaza sin tocar el esquema.
- Al bajar de la 6 se eliminan también las tablas virtuales `embedding_vec_*`, que no son objetos de migración.
- El comando `brain migrate down --to <versión> --yes` crea un backup verificado antes de revertir. Sin `--yes` no hace nada.
- Las migraciones hacia delante siguen siendo el camino normal: al abrir Brain de nuevo se reaplican las pendientes.

## Consecuencias

- Revertir es atómico y deja una copia previa verificada.
- La reversión es una herramienta de mantenimiento, no un modo de operación permanente: el siguiente arranque vuelve a la versión actual.
- Cada migración nueva debe incluir su down y una prueba cuando afecte a datos.
- Los datos que dependan de una columna eliminada se pierden al revertir; el backup es la red de seguridad.
