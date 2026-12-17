# Publicación local (sin GitHub Actions)

`scripts/release-local.sh` compila, empaqueta, etiqueta y publica una release desde tu Mac, sin depender de los workflows.

## Requisitos

- macOS con Rust (rustup) y `gh` autenticado.
- Targets macOS `aarch64-apple-darwin` y `x86_64-apple-darwin` (los añade rustup).
- Docker para Linux `x86_64-unknown-linux-gnu` (compila en `rust:1.96` con `--platform linux/amd64`).
- `cargo-xwin` y LLVM (`brew install llvm`) para Windows `x86_64-pc-windows-msvc`.
- Versión ya subida en `Cargo.toml` y `Cargo.lock`.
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
- `brain-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz`
- `brain-vX.Y.Z-x86_64-pc-windows-msvc.zip`
- `SHA256SUMS.txt` (verificado con `shasum -a 256 -c`)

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

- Si el script falla después de subir el tag, corrige y sube los assets manualmente:
  ```bash
  gh release upload vX.Y.Z dist/* --clobber
  ```
- No reutilices una versión ya publicada.
