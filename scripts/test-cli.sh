#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if [[ -z "${BRAIN_BIN:-}" ]]; then
  cargo build --quiet -p brain-cli
  BRAIN_BIN="target/debug/brain"
fi
[[ -x "$BRAIN_BIN" ]] || { echo "FALLO: binario no ejecutable: $BRAIN_BIN" >&2; exit 1; }
BIN="$(cd "$(dirname "$BRAIN_BIN")" && pwd)/$(basename "$BRAIN_BIN")"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/brain-smoke.XXXXXX")"
HOME_DIR="$WORK/home"
OUT="$WORK/out"
WEB_PID=""

cleanup() {
  if [[ -n "$WEB_PID" ]] && kill -0 "$WEB_PID" 2>/dev/null; then
    kill "$WEB_PID" 2>/dev/null || true
    wait "$WEB_PID" 2>/dev/null || true
  fi
  if [[ "${KEEP:-0}" == "1" ]]; then
    echo "Directorio temporal conservado: $WORK"
  else
    rm -rf "$WORK"
  fi
}
trap cleanup EXIT

fail() {
  echo "FALLO: $*" >&2
  if [[ -f "$OUT" ]]; then
    echo "--- salida ---" >&2
    cat "$OUT" >&2
  fi
  exit 1
}

b() {
  env -u BRAIN_DEFAULT -u BRAIN_HOME "$BIN" --home "$HOME_DIR" "$@"
}

expect_line() {
  local needle="$1" desc="$2"
  grep -qF -- "$needle" "$OUT" || fail "$desc (falta '$needle')"
}

expect_no_line() {
  local needle="$1" desc="$2"
  if grep -qF -- "$needle" "$OUT"; then
    fail "$desc (no debería aparecer '$needle')"
  fi
}

expect_fail() {
  if "$@" >"$OUT" 2>&1; then
    fail "se esperaba error: $*"
  fi
}

for dep in python3 git curl; do
  command -v "$dep" >/dev/null || { echo "FALLO: falta $dep" >&2; exit 1; }
done

echo "== Administración"
b init >"$OUT" || fail "init"
expect_line "Brain inicializado" "init"

b create "Smoke" --slug smoke --kind project --description "cerebro de prueba" >"$OUT" || fail "create"
expect_line "Creado cerebro 'Smoke' (smoke)" "create"
[[ -d "$HOME_DIR/brains/smoke/.git" ]] || fail "create sin repo git"
[[ -f "$HOME_DIR/brains/smoke/brain.toml" ]] || fail "create sin brain.toml"

b list --json >"$OUT" || fail "list"
expect_line '"slug": "smoke"' "list"

b show smoke --json >"$OUT" || fail "show"
expect_line '"name": "Smoke"' "show"

b rename smoke "Smoke Renombrado" >"$OUT" || fail "rename"
expect_line "Smoke Renombrado" "rename"
b show smoke --json >"$OUT" || fail "show tras rename"
expect_line '"name": "Smoke Renombrado"' "show tras rename"

b archive smoke >"$OUT" || fail "archive"
expect_line "smoke: archived" "archive"
b list --json >"$OUT" || fail "list tras archive"
expect_no_line '"slug": "smoke"' "list tras archive"
b list --all --json >"$OUT" || fail "list --all"
expect_line '"status": "archived"' "list --all"
b archive --undo smoke >"$OUT" || fail "archive --undo"
expect_line "smoke: active" "archive --undo"
b list --json >"$OUT" || fail "list tras undo"
expect_line '"slug": "smoke"' "list tras undo"

echo "== Escritura"
MEM_ID="$(b --brain smoke remember "Smoke FTS5 BM25" --title "Memoria Smoke" --summary "resumen memoria" --tag prueba)" || fail "remember"
[[ -n "$MEM_ID" ]] || fail "remember sin id"
DEC_ID="$(b --brain smoke decision "Usar markdown" --rationale "legible sin integración" --alternative "SQLite" --consequences "historial git" --tag prueba)" || fail "decision"
[[ -n "$DEC_ID" ]] || fail "decision sin id"
DISC_ID="$(b --brain smoke discovery "Hallazgo smoke" --evidence "evidencia smoke" --confidence 0.9 --tag prueba)" || fail "discovery"
[[ -n "$DISC_ID" ]] || fail "discovery sin id"
CORR_ID="$(b --brain smoke correction "Corrección smoke" --context "contexto smoke" --solution "solución smoke" --prevents "prevención smoke" --tag prueba)" || fail "correction"
[[ -n "$CORR_ID" ]] || fail "correction sin id"

PAGES="$HOME_DIR/brains/smoke/wiki/pages"
for id in "$MEM_ID" "$DEC_ID" "$DISC_ID" "$CORR_ID"; do
  [[ -f "$PAGES/$id.md" ]] || fail "no existe página $id.md"
done
grep -q "type: memory" "$PAGES/$MEM_ID.md" || fail "memoria sin type"
grep -q "type: decision" "$PAGES/$DEC_ID.md" || fail "decisión sin type"
grep -q "type: discovery" "$PAGES/$DISC_ID.md" || fail "discovery sin type"
grep -q "type: correction" "$PAGES/$CORR_ID.md" || fail "correction sin type"

b --brain smoke edit "$MEM_ID" --summary "resumen actualizado" --content "contenido actualizado" --add-tag extra --status active --relate "$DEC_ID" >"$OUT" || fail "edit"
expect_line "$MEM_ID" "edit"
grep -q "resumen actualizado" "$PAGES/$MEM_ID.md" || fail "update sin summary"
grep -q "extra" "$PAGES/$MEM_ID.md" || fail "update sin tag"

echo "== Lectura"
b --brain smoke get "$MEM_ID" --json >"$OUT" || fail "get"
expect_line "contenido actualizado" "get"
expect_line '"summary": "resumen actualizado"' "get summary"

b --brain smoke items --json >"$OUT" || fail "items"
expect_line "\"id\": \"$MEM_ID\"" "items"
expect_line "\"id\": \"$DEC_ID\"" "items"

b --brain smoke search "actualizado" --json >"$OUT" || fail "search"
expect_line "\"id\": \"$MEM_ID\"" "search"

b --brain smoke doctor --json >"$OUT" || fail "doctor --json"
python3 - "$OUT" <<'PY' || fail "doctor con hallazgos"
import json, sys
findings = json.load(open(sys.argv[1], encoding="utf-8"))
assert findings == [], findings
PY

b --brain smoke doctor --fix --json >"$OUT" || fail "doctor --fix"
python3 - "$OUT" <<'PY' || fail "doctor --fix limpio"
import json, sys
data = json.load(open(sys.argv[1], encoding="utf-8"))
assert data["actions"] == [] and data["findings"] == [], data
PY

b --brain smoke context "tarea smoke" --budget 500 >"$OUT" || fail "context"
expect_line "tarea smoke" "context"
expect_line "Índice" "context"

b --brain smoke history "$MEM_ID" --json >"$OUT" || fail "history"
REV="$(python3 - "$OUT" <<'PY'
import json, sys
commits = json.load(open(sys.argv[1], encoding="utf-8"))
assert len(commits) >= 2, commits
print(commits[0]["hash"])
PY
)" || fail "history sin commits"
b --brain smoke history "$MEM_ID" --diff "$REV" >"$OUT" || fail "history --diff"
expect_line "resumen actualizado" "history --diff"

b --brain smoke links "$DEC_ID" --json >"$OUT" || fail "links"
expect_line "\"id\": \"$MEM_ID\"" "links"

b --brain smoke reindex >"$OUT" || fail "reindex"
expect_line "páginas indexadas" "reindex"

echo "== Auto-update (brain update)"
UPD_WORK="$WORK/update"
mkdir -p "$UPD_WORK/asset" "$UPD_WORK/bin"
FAKE_BIN="$UPD_WORK/bin/brain"
printf 'viejo' >"$FAKE_BIN"
UPD_TARGET="$(python3 -c 'import platform; m={"Darwin":{"arm64":"aarch64-apple-darwin","x86_64":"x86_64-apple-darwin"},"Linux":{"x86_64":"x86_64-unknown-linux-gnu","aarch64":"aarch64-unknown-linux-gnu"}}; print(m[platform.system()][platform.machine()])')"
UPD_ASSET="brain-v99.0.0-$UPD_TARGET.tar.gz"
printf 'BIN' >"$UPD_WORK/asset/brain"
tar -czf "$UPD_WORK/asset/$UPD_ASSET" -C "$UPD_WORK/asset" brain
(cd "$UPD_WORK/asset" && shasum -a 256 "$UPD_ASSET" > SHA256SUMS.txt)
UPD_PORT="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()')"
python3 -I - "$UPD_PORT" "$UPD_WORK/asset" "$UPD_ASSET" <<'PY' &
import http.server, json, os, sys
port, asset_dir, asset_name = int(sys.argv[1]), sys.argv[2], sys.argv[3]
release = {"tag_name": "v99.0.0", "assets": [
    {"name": n, "browser_download_url": "http://127.0.0.1:%d/r/%s" % (port, n)}
    for n in sorted(os.listdir(asset_dir))]}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/releases/latest":
            body = json.dumps(release).encode()
        else:
            body = open(os.path.join(asset_dir, os.path.basename(self.path)), "rb").read()
        self.send_response(200); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass
http.server.HTTPServer(("127.0.0.1", port), H).serve_forever()
PY
UPD_SRV_PID=$!
for _ in $(seq 1 50); do curl -sf "http://127.0.0.1:$UPD_PORT/releases/latest" >/dev/null && break; sleep 0.1; done

set +e
b --brain smoke update --check --base-url "http://127.0.0.1:$UPD_PORT" >"$OUT" 2>&1
UPD_CHECK_EXIT=$?
set -e
[[ $UPD_CHECK_EXIT -eq 10 ]] || fail "update --check exit $UPD_CHECK_EXIT (esperaba 10)"
expect_line "Actualización disponible" "update --check"
[[ "$(cat "$FAKE_BIN")" == "viejo" ]] || fail "update --check modificó el binario"

b --brain smoke update --yes --base-url "http://127.0.0.1:$UPD_PORT" --to "$FAKE_BIN" >"$OUT" || fail "update --yes"
expect_line "Instalada 99.0.0" "update --yes"
[[ "$(cat "$FAKE_BIN")" == "BIN" ]] || fail "update --yes no instaló el nuevo binario"
[[ "$(cat "$UPD_WORK/bin/brain.bak")" == "viejo" ]] || fail "update --yes sin backup"
kill "$UPD_SRV_PID" 2>/dev/null || true
wait "$UPD_SRV_PID" 2>/dev/null || true
UPD_SRV_PID=""

echo "== Sesiones y hooks"
SESSION_ID="$(b --brain smoke session start "objetivo smoke")" || fail "session start"
[[ -n "$SESSION_ID" ]] || fail "session start sin id"
[[ -f "$HOME_DIR/brains/smoke/wiki/sessions/$SESSION_ID.md" ]] || fail "session sin fichero"

b --brain smoke session summary --done "hecho smoke" --discovered "descubierto smoke" --decided "decidido smoke" --pending "pendiente smoke" --notes "notas smoke" --close >"$OUT" || fail "session summary"
expect_line "$SESSION_ID" "session summary"
grep -q "hecho smoke" "$HOME_DIR/brains/smoke/wiki/sessions/$SESSION_ID.md" || fail "session summary sin hecho"
grep -q "status: archived" "$HOME_DIR/brains/smoke/wiki/sessions/$SESSION_ID.md" || fail "session summary sin close"

b --brain smoke hook start --budget 500 >"$OUT" || fail "hook start"
python3 - "$OUT" <<'PY' || fail "hook start JSON"
import json, sys
payload = json.load(open(sys.argv[1], encoding="utf-8"))
context = payload["hookSpecificOutput"]["additionalContext"]
assert "Índice" in context, context[:200]
PY

TRANSCRIPT="$WORK/transcript.jsonl"
cat >"$TRANSCRIPT" <<'JSON'
{"type":"assistant","message":{"id":"m1","role":"assistant","content":[{"type":"text","text":"leo"}]}}
{"type":"assistant","message":{"id":"m2","role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"/tmp/x"}}]}}
{"type":"assistant","message":{"id":"m3","role":"assistant","content":[{"type":"text","text":"listo"}]}}
JSON
printf '{"transcript_path":"%s"}\n' "$TRANSCRIPT" | b --brain smoke hook stop >"$OUT" || fail "hook stop"
expect_line '"decision":"block"' "hook stop"

echo "== MCP"
{
  printf '%s\n' \
    '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}' \
    '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
    '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
    '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"brain_search","arguments":{"query":"actualizado"}}}' \
    '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"brain_remember","arguments":{"text":"Escrito por MCP smoke","title":"MCP Smoke"}}}'
} | b --brain smoke mcp >"$WORK/mcp.out" 2>"$WORK/mcp.err" || fail "mcp"
python3 - "$WORK/mcp.out" "$MEM_ID" <<'PY' || fail "MCP respuestas"
import json, sys
responses = {}
for line in open(sys.argv[1], encoding="utf-8"):
    line = line.strip()
    if not line:
        continue
    value = json.loads(line)
    if "id" in value:
        responses[value["id"]] = value
assert {1, 2, 3, 4} <= responses.keys(), responses.keys()
tools = [tool["name"] for tool in responses[2]["result"]["tools"]]
assert "brain_search" in tools and "brain_remember" in tools, tools
hits = json.loads(responses[3]["result"]["content"][0]["text"])
assert any(hit["id"] == sys.argv[2] for hit in hits), hits
created = json.loads(responses[4]["result"]["content"][0]["text"])
assert created["id"], created
PY
grep -rq "Escrito por MCP smoke" "$PAGES" || fail "MCP no escribió página"

echo "== Web"
WEB_LOG="$WORK/web.log"
env -u BRAIN_DEFAULT -u BRAIN_HOME "$BIN" --home "$HOME_DIR" --brain smoke web --addr 127.0.0.1:0 >"$WEB_LOG" 2>&1 &
WEB_PID=$!
HOST=""
for _ in $(seq 1 100); do
  if grep -q "Brain web en http://" "$WEB_LOG" 2>/dev/null; then
    HOST="$(sed -n 's/^Brain web en http:\/\///p' "$WEB_LOG" | head -1 | tr -d '\r')"
    break
  fi
  kill -0 "$WEB_PID" 2>/dev/null || fail "web terminó antes de arrancar"
  sleep 0.1
done
[[ -n "$HOST" ]] || fail "web no anunció dirección"
curl -fsS "http://$HOST/data/brains" >"$OUT" || fail "web /data/brains"
expect_line '"slug":"smoke"' "web /data/brains"
kill "$WEB_PID" 2>/dev/null || true
wait "$WEB_PID" 2>/dev/null || true
WEB_PID=""

echo "== Export"
python3 - "$WORK/legacy.db" "$PWD/migrations" <<'PY' || fail "crear SQLite legado"
import glob, os, sqlite3, sys
db_path, migrations = sys.argv[1], sys.argv[2]
con = sqlite3.connect(db_path)
for path in sorted(glob.glob(os.path.join(migrations, "*.sql"))):
    if path.endswith(".down.sql"):
        continue
    with open(path, encoding="utf-8") as fh:
        con.executescript(fh.read())
con.execute(
    "INSERT INTO brains (id, slug, name, kind, description, status, created_at, updated_at)"
    " VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    ("legacy-1", "legacy", "Legacy", "project", "", "active",
     "2026-01-01T00:00:00Z", "2026-01-01T00:00:00Z"),
)
con.execute(
    "INSERT INTO knowledge_items (id, brain_id, type, slug, title, summary, content,"
    " status, priority, scope, source, metadata, created_at, updated_at)"
    " VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    ("item-1", "legacy-1", "memory", "legacy-memoria", "Memoria legacy",
     "resumen legacy", "contenido legacy", "active", "normal", "brain",
     "manual", "{}", "2026-01-01T00:00:00Z", "2026-01-01T00:00:00Z"),
)
con.commit()
con.close()
PY
b --brain legacy export --db "$WORK/legacy.db" --out "$WORK/export" --no-git >"$OUT" || fail "export"
expect_line "Exportados 1 cerebros, 1 páginas" "export"
grep -q "contenido legacy" "$WORK/export/legacy/wiki/pages/legacy-memoria.md" || fail "export sin página"

echo "== Import"
IMPORT_DIR="$WORK/import"
mkdir -p "$IMPORT_DIR/sub"
cat >"$IMPORT_DIR/externa.md" <<'MD'
---
title: Nota externa
type: wiki
tags:
  - externa
---
Cuerpo externo
MD
cat >"$IMPORT_DIR/sin-frontmatter.md" <<'MD'
# Solo cuerpo
MD
b --brain smoke import "$IMPORT_DIR" --dry-run >"$OUT" || fail "import --dry-run"
expect_line "Se importarían 2 páginas" "import --dry-run"
[[ ! -f "$PAGES/nota-externa.md" ]] || fail "import --dry-run escribió"
b --brain smoke import "$IMPORT_DIR" >"$OUT" || fail "import"
expect_line "Importadas 2 páginas" "import"
grep -q "type: wiki" "$PAGES/nota-externa.md" || fail "import sin type"
grep -q "Cuerpo externo" "$PAGES/nota-externa.md" || fail "import sin cuerpo"
grep -q "Solo cuerpo" "$PAGES/sin-frontmatter.md" || fail "import sin frontmatter"
b --brain smoke import "$IMPORT_DIR" >"$OUT" || fail "import colisión"
expect_line "renombrada: nota-externa -> nota-externa-2" "import colisión"
expect_line "Importadas 2 páginas (2 renombradas)" "import colisión resumen"

echo "== Sync"
b create "SinGit" --slug singit --kind project --no-git >"$OUT" || fail "create singit"
expect_fail b --brain singit sync
expect_line "no es un repo git" "sync sin git"
b archive singit >"$OUT" || fail "archive singit"
REMOTE_DIR="$WORK/remote.git"
git init --bare -q "$REMOTE_DIR" || fail "git init bare"
SMOKE_BRANCH="$(git -C "$HOME_DIR/brains/smoke" symbolic-ref --short HEAD)" || fail "rama smoke"
git --git-dir "$REMOTE_DIR" symbolic-ref HEAD "refs/heads/$SMOKE_BRANCH" || fail "HEAD remote"
b --brain smoke sync --remote "$REMOTE_DIR" >"$OUT" || fail "sync --remote"
expect_line "push:" "sync push"
git --git-dir "$REMOTE_DIR" log --oneline -1 >"$OUT" || fail "sync sin commit en remote"
echo "cambio manual" >>"$PAGES/$MEM_ID.md"
b --brain smoke sync --message "sync smoke" >"$OUT" || fail "sync con origin"
expect_line "commit: sí" "sync commit"
expect_line "push:" "sync push 2"
git --git-dir "$REMOTE_DIR" log --format=%s -1 >"$OUT" || fail "sync log"
expect_line "sync smoke" "sync mensaje commit"
git --git-dir "$REMOTE_DIR" ls-tree -r --name-only HEAD >"$OUT" || fail "sync ls-tree"
expect_no_line ".brain/" "sync index"

echo "== Skills"
SKILL_HOME="$WORK/skills-home"
mkdir -p "$SKILL_HOME"
env -u BRAIN_DEFAULT -u BRAIN_HOME "$BIN" --home "$HOME_DIR" skills list >"$OUT" || fail "skills list"
expect_line "brain" "skills list brain"
env -u BRAIN_DEFAULT -u BRAIN_HOME HOME="$SKILL_HOME" "$BIN" --home "$HOME_DIR" skills install --scope user --agent claude >"$OUT" || fail "skills install user"
[[ -f "$SKILL_HOME/.claude/skills/brain/SKILL.md" ]] || fail "skills install user sin SKILL.md"
(
  cd "$WORK"
  env -u BRAIN_DEFAULT -u BRAIN_HOME HOME="$SKILL_HOME" "$BIN" --home "$HOME_DIR" skills install --scope project --agent codex >"$OUT"
) || fail "skills install project"
[[ -f "$WORK/.codex/skills/brain/SKILL.md" ]] || fail "skills install project sin SKILL.md"
(
  cd "$WORK"
  env -u BRAIN_DEFAULT -u BRAIN_HOME HOME="$SKILL_HOME" "$BIN" --home "$HOME_DIR" skills install --scope project --agent qoder,copilot >"$OUT"
) || fail "skills install project qoder/copilot"
[[ -f "$WORK/.qoder/skills/brain/SKILL.md" ]] || fail "skills install qoder sin SKILL.md"
[[ -f "$WORK/.github/skills/brain/SKILL.md" ]] || fail "skills install copilot sin SKILL.md"

echo "== Errores esperados"
expect_fail b subcomando-inexistente
expect_fail b create
expect_fail b --brain no-existe items

echo "OK: smoke test CLI completo"
