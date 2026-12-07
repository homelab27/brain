# Publicación local (sin GitHub Actions)

`scripts/release-local.sh` compila, empaqueta, etiqueta y publica una release desde tu Mac, sin depender de los workflows.

## Requisitos

- macOS con Rust (rustup ≥ 1.92 para Tauri), Node/npm, `gh` autenticado y `rustup`.
- Targets `aarch64-apple-darwin` y `x86_64-apple-darwin` (el script los añade).
- Versión ya subida en todos los manifiestos: `Cargo.toml`, `apps/desktop/src-tauri/Cargo.toml`, `tauri.conf.json`, `package.json` y `package-lock.json`.
- Árbol de trabajo limpio y tag `vX.Y.Z` inexistente.

## Uso

```bash
scripts/release-local.sh                 # verifica, compila, tag y release
scripts/release-local.sh --skip-checks   # omite fmt/clippy/tests
scripts/release-local.sh --build-only    # solo compila y deja dist/
```

Genera en `dist/` (ignorado por Git):

- `brain-vX.Y.Z-aarch64-apple-darwin.tar.gz`
- `brain-vX.Y.Z-x86_64-apple-darwin.tar.gz`
- `Brain-vX.Y.Z-aarch64-apple-darwin.dmg`
- `Brain-vX.Y.Z-x86_64-apple-darwin.dmg`
- `SHA256SUMS.txt`

Después hace `git push origin main`, crea y sube el tag, y publica la release con `gh release create` (o `gh release upload --clobber` si ya existe).

## Desactivar los workflows

Para evitar que un push o un tag lance CI/Release:

```bash
gh workflow disable CI
gh workflow disable Release
gh workflow list --all   # comprobar disabled_manually
```

Reactivar cuando quieras:

```bash
gh workflow enable CI
gh workflow enable Release
```

El script avisa si `Release` sigue activo al publicar el tag.

## Notas

- Los DMG no están firmados ni notarizados; Gatekeeper pedirá confirmación en otra máquina.
- Si el script falla después de subir el tag, corrige y sube los assets manualmente:
  ```bash
  gh release upload vX.Y.Z dist/* --clobber
  ```
- No reutilices una versión ya publicada.
