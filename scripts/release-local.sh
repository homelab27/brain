#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

VERSION="$(awk '/^\[workspace\.package\]/{found=1; next} found && /^version = /{gsub(/"/, "", $3); print $3; exit}' Cargo.toml)"
TAG="v$VERSION"
TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)
DIST="dist"
SKIP_CHECKS=0
PUBLISH=1

for arg in "$@"; do
  case "$arg" in
    --skip-checks) SKIP_CHECKS=1 ;;
    --build-only) PUBLISH=0 ;;
    -h|--help)
      echo "Uso: scripts/release-local.sh [--skip-checks] [--build-only]"
      echo "  --skip-checks  omite fmt, clippy y tests"
      echo "  --build-only   compila y empaqueta sin push, tag ni release"
      exit 0
      ;;
    *) echo "Opción desconocida: $arg" >&2; exit 2 ;;
  esac
done

command -v cargo >/dev/null || { echo "falta cargo" >&2; exit 1; }
command -v npm >/dev/null || { echo "falta npm" >&2; exit 1; }
command -v gh >/dev/null || { echo "falta gh" >&2; exit 1; }
command -v rustup >/dev/null || { echo "falta rustup" >&2; exit 1; }

export PATH="$(dirname "$(rustup which cargo)"):$PATH"
for target in "${TARGETS[@]}"; do
  rustup target add "$target" >/dev/null
done

if [[ -n "$(git status --porcelain)" ]]; then
  echo "El árbol de trabajo no está limpio; commit o stash antes de publicar." >&2
  git status --short >&2
  exit 1
fi
if [[ "$PUBLISH" -ne 0 ]]; then
  if git rev-parse "$TAG" >/dev/null 2>&1; then
    echo "El tag $TAG ya existe localmente." >&2
    exit 1
  fi
  if git ls-remote --tags origin "refs/tags/$TAG" | grep -q .; then
    echo "El tag $TAG ya existe en origin." >&2
    exit 1
  fi
fi

if [[ "$SKIP_CHECKS" -eq 0 ]]; then
  echo "== Verificación"
  cargo fmt --all --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
fi

echo "== Frontend"
(cd apps/desktop && npm ci --no-fund --no-audit)

rm -rf "$DIST"
mkdir -p "$DIST"

for target in "${TARGETS[@]}"; do
  echo "== CLI $target"
  cargo build --release -p brain-cli --target "$target"
  tar -czf "$DIST/brain-$TAG-$target.tar.gz" -C "target/$target/release" brain

  echo "== App $target"
  (cd apps/desktop && npm run tauri build -- --target "$target")
  dmg=""
  for candidate in "apps/desktop/src-tauri/target/$target/release/bundle/dmg/"*.dmg; do
    if [[ -e "$candidate" ]]; then
      dmg="$candidate"
      break
    fi
  done
  [[ -n "$dmg" ]] || { echo "No se generó DMG para $target" >&2; exit 1; }
  cp "$dmg" "$DIST/Brain-$TAG-$target.dmg"
done

(cd "$DIST" && shasum -a 256 ./* > SHA256SUMS.txt)

echo "== Artefactos"
ls -lh "$DIST"

if [[ "$PUBLISH" -eq 0 ]]; then
  echo "Build-only: no se ha hecho push, tag ni release."
  exit 0
fi

if command -v gh >/dev/null; then
  release_state="$(gh workflow view Release --json state -q .state 2>/dev/null || true)"
  if [[ "$release_state" == "active" ]]; then
    echo "AVISO: el workflow Release está activo; el push del tag lanzará otro build." >&2
  fi
fi

echo "== Git"
git push origin main
git tag -a "$TAG" -m "Brain $VERSION"
git push origin "$TAG"

echo "== GitHub release"
if gh release view "$TAG" >/dev/null 2>&1; then
  gh release upload "$TAG" "$DIST"/* --clobber
else
  gh release create "$TAG" "$DIST"/* --title "Brain $TAG" --generate-notes
fi

gh release view "$TAG" --json assets -q '.assets[] | "\(.name) \(.size)"'
echo "Publicado $TAG"
