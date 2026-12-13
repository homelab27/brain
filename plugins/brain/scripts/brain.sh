#!/usr/bin/env bash
# Resuelve el binario de Brain y lo ejecuta con el brain configurado.
# Orden: BRAIN_BIN, PATH, ~/.local/bin, binario ya descargado y, por último,
# descarga del asset de la release v<version> de este plugin.
# Se usa desde .mcp.json y hooks/hooks.json; CLAUDE_PLUGIN_ROOT cambia en cada
# actualización, así que el binario se guarda en CLAUDE_PLUGIN_DATA.
set -euo pipefail

PLUGIN_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(grep -o '"version"[[:space:]]*:[[:space:]]*"[^"]*"' "$PLUGIN_ROOT/.claude-plugin/plugin.json" | head -1 | sed 's/.*"\([^"]*\)"$/\1/')"
BRAIN="${BRAIN_BRAIN:-brain}"
REPO="homelab27/brain"
DATA_DIR="${CLAUDE_PLUGIN_DATA:-$HOME/.brain/plugin-data}"
BIN_DIR="$DATA_DIR/bin"
BIN="$BIN_DIR/brain-$VERSION"

run() {
  exec "$1" --brain "$BRAIN" "${@:2}"
}

[[ -n "${BRAIN_BIN:-}" && -x "${BRAIN_BIN}" ]] && run "$BRAIN_BIN" "$@"
PATH_BIN="$(command -v brain || true)"
[[ -n "$PATH_BIN" ]] && run "$PATH_BIN" "$@"
[[ -x "$HOME/.local/bin/brain" ]] && run "$HOME/.local/bin/brain" "$@"
[[ -x "$BIN" ]] && run "$BIN" "$@"

platform_target() {
  local arch
  arch="$(uname -m)"
  case "$(uname -s)" in
    Darwin) ;;
    *)
      echo "brain: solo hay binarios publicados para macOS; instala el CLI o define BRAIN_BIN." >&2
      exit 1
      ;;
  esac
  case "$arch" in
    arm64) echo "aarch64-apple-darwin" ;;
    x86_64) echo "x86_64-apple-darwin" ;;
    *)
      echo "brain: arquitectura no soportada: $arch" >&2
      exit 1
      ;;
  esac
}

[[ -n "$VERSION" ]] || {
  echo "brain: no puedo leer la versión de $PLUGIN_ROOT/.claude-plugin/plugin.json" >&2
  exit 1
}

TARGET="$(platform_target)"
ASSET="brain-v$VERSION-$TARGET.tar.gz"
mkdir -p "$BIN_DIR"
TMP="$(mktemp -d "$DATA_DIR/tmp.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

token="${GITHUB_TOKEN:-${GH_TOKEN:-}}"

fetch() {
  local asset="$1"
  if command -v gh >/dev/null 2>&1; then
    gh release download "v$VERSION" --repo "$REPO" --pattern "$asset" --dir "$TMP" --clobber
    return
  fi
  if [[ -n "$token" ]]; then
    curl -fsSL -H "Authorization: Bearer $token" -H "Accept: application/vnd.github+json" \
      "https://api.github.com/repos/$REPO/releases/tags/v$VERSION" -o "$TMP/release.json"
    local url
    url="$(sed -n 's/.*"browser_download_url":[[:space:]]*"\([^"]*\)".*/\1/p' "$TMP/release.json" | grep "/$asset\$" | head -1)"
    [[ -n "$url" ]] || {
      echo "brain: el asset $asset no está en la release v$VERSION" >&2
      exit 1
    }
    curl -fsSL -H "Authorization: Bearer $token" -H "Accept: application/octet-stream" "$url" -o "$TMP/$asset"
    return
  fi
  echo "brain: no hay binario instalado ni gh/GITHUB_TOKEN para descargar la release v$VERSION." >&2
  echo "brain: instala el CLI de Brain o define BRAIN_BIN." >&2
  exit 1
}

fetch "$ASSET"
fetch SHA256SUMS.txt
if command -v shasum >/dev/null 2>&1; then
  (cd "$TMP" && grep "$ASSET\$" SHA256SUMS.txt | shasum -a 256 -c -) >/dev/null
else
  (cd "$TMP" && grep "$ASSET\$" SHA256SUMS.txt | sha256sum -c -) >/dev/null
fi

tar -xzf "$TMP/$ASSET" -C "$TMP"
install -m 755 "$TMP/brain" "$BIN"
run "$BIN" "$@"
