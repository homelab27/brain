#!/usr/bin/env bash
# Sincroniza docs/adr/*.md con las páginas wiki de Brain (copias independientes).
set -euo pipefail

cd "$(dirname "$0")/.."

BRAIN="${BRAIN_BIN:-brain}"
MODE="report"

for arg in "$@"; do
  case "$arg" in
    --apply) MODE="apply" ;;
    --check) MODE="check" ;;
    -h|--help)
      echo "Uso: scripts/sync-wiki.sh [--check|--apply]"
      echo "  (sin flags)  muestra la deriva entre docs/adr y la wiki"
      echo "  --check      sale con 1 si hay deriva o páginas ausentes"
      echo "  --apply      actualiza la wiki desde los archivos del repo"
      exit 0
      ;;
    *) echo "Opción desconocida: $arg" >&2; exit 2 ;;
  esac
done

command -v "$BRAIN" >/dev/null || { echo "falta $BRAIN" >&2; exit 1; }
command -v python3 >/dev/null || { echo "falta python3" >&2; exit 1; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

"$BRAIN" wiki list --json > "$tmp/wiki.json"
python3 - "$tmp/wiki.json" > "$tmp/map.tsv" <<'PY'
import json, sys
items = json.load(open(sys.argv[1]))
if isinstance(items, dict):
    items = items.get("items", [])
for item in items:
    title = item.get("title") or ""
    if title.startswith("ADR-"):
        print(f"{item.get('slug','')}\t{title}")
PY

drift=0
missing=0
ok=0

for file in docs/adr/*.md; do
  number="$(printf '%03d' "$(basename "$file" | sed -E 's/^0*([0-9]+)-.*/\1/')")"
  slug="$(awk -F'\t' -v prefix="ADR-$number:" 'index($2,prefix)==1 {print $1; exit}' "$tmp/map.tsv")"

  if [ -z "$slug" ]; then
    echo "FALTA   $file"
    missing=$((missing + 1))
    if [ "$MODE" = "apply" ]; then
      title="$(head -1 "$file" | sed -E 's/^# +//')"
      "$BRAIN" wiki create "$title" --content-file "$file" >/dev/null
      echo "CREADA  $title"
    fi
    continue
  fi

  "$BRAIN" wiki show "$slug" --json | python3 -c 'import json,sys; print(json.load(sys.stdin)["content"], end="")' > "$tmp/wiki.md"
  if diff -q -b "$file" "$tmp/wiki.md" >/dev/null; then
    ok=$((ok + 1))
  else
    echo "DERIVA  $slug"
    drift=$((drift + 1))
    if [ "$MODE" = "apply" ]; then
      "$BRAIN" wiki edit "$slug" --content-file "$file" >/dev/null
      echo "ACTUALIZADA $slug"
    fi
  fi
done

echo "Resumen: $ok en sincronía, $drift con deriva, $missing ausentes."
if [ "$MODE" = "check" ] && { [ "$drift" -gt 0 ] || [ "$missing" -gt 0 ]; }; then
  exit 1
fi
