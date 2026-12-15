#!/usr/bin/env bash
#
# eval-cache.sh - reusable evaluation script for PR #195 (pun analyse result cache).
#
# NOTE: This script is prepared for the main agent to run once the base and PR binaries
# exist.  Do NOT run this script during the build phase: the real evaluation performs full
# `pun analyse` / `pun check` runs on the Pinkary and Laravel Framework work trees.
#
# Usage:
#   fork/eval-cache.sh <base-binary> <pr-binary> [project ...]
#
# Defaults: projects = "pinkary-latest" and "laravel-framework".
#
# Environment overrides:
#   WORK_ROOT=<dir>        Work trees root. Default: /home/max/Projects/bench/work
#   OUT_DIR=<dir>          Output/log/scratch root. Default: /tmp/opencode/cache-eval
#   RUN_CHECK_WARM=1|0     Run optional warm `pun check --test --format=json`. Default: 1
#   CHECK_COMPARE_NOCACHE=1|0
#                          Also run a no-cache check and compare its stdout/exit to the
#                          warm cached check (expensive). Default: 0
#   COPY_VENDOR=0|1        Copy vendor/ into the scratch tree instead of symlinking it.
#                          Default: 0 (symlink). Use 1 if a Pun build does not follow a
#                          symlinked vendor directory.
#   EDIT_FILE_REL=<path>   Override the relative file edited for the single-body-edit test.
#
# Notes / assumptions:
#   * The source work trees are never modified.  For each project a scratch copy is made
#     under OUT_DIR/<project>/scratch, excluding root .bench, node_modules, vendor and
#     .git, with vendor symlinked to the original work tree.  Both base and PR run in the
#     same scratch tree so absolute paths in JSON output are identical.
#   * Pun reads vendor dependencies through normal std::fs paths such as
#     <root>/vendor/composer/installed.json (and Larastan stub paths under vendor/).
#     Unix directory symlinks are followed by those APIs; the script records the symlink
#     target and checks that <scratch>/vendor/autoload.php is readable.  If a binary turns
#     out not to follow the symlink (unlikely), rerun with COPY_VENDOR=1.  The main agent
#     should sanity-check finding counts/logs against the source work tree.
#   * Base is sanity-checked for `--no-cache` support via `analyse --help`.  The base
#     revision is expected NOT to have it; when absent, base runs `analyse --format=json`
#     with its own fresh, isolated PUN_CACHE_DIR.  This is logged and noted in the table.
#   * Pun exits 1 when findings exist (normal), 2 for a run error/panic, and >128 for a
#     signal crash.  This script does not use `set -e`; exit 0/1 are accepted results and
#     exit 2 / crashes / output mismatches / failed expectations are marked as failures.
#   * Every run uses a sanitized environment: agent-detection variables are removed,
#     PUN_AGENT=0, NO_COLOR=1, PUN_CACHE_DIR points at the scenario's scratch cache,
#     PUN_NO_CACHE/PUN_PROFILE are unset for cached scenarios, and PUN_CACHE_STATS=1 is
#     set for PR scenarios (including --no-cache, where no stats line is expected).
#   * Wall time is measured with Python's monotonic clock; max RSS comes from
#     /usr/bin/time -f %M (KiB) when available, with a Python resource fallback.
#   * The cached and no-cache `analyse --format=json` stdout and exit codes are compared
#     byte-for-byte.  The single-file edit inserts an inert `//` comment inside the first
#     method body of a chosen source file (idempotent): app/Models/Hashtag.php for
#     pinkary-latest and src/Illuminate/Support/ProcessUtils.php for laravel-framework
#     (fallback search under app/, then src/, for other projects).  Cached vs no-cache is
#     compared AFTER the edit so line-number changes are judged against the same state.
#   * Optional warm `pun check --test --format=json`: an untimed cached check warms both
#     the `results/` (format/lint) and `analyse/` caches; the next cached check is timed
#     and compared with the warm-up stdout/exit.  Set RUN_CHECK_WARM=0 to skip it.
#
# Output: Markdown summary table on stdout (also OUT_DIR/summary.md), raw logs and
# metrics under OUT_DIR/<project>/logs/ (and OUT_DIR/<project>/cache-info.txt records the
# PUN_CACHE_DIR/analyse/*.bin cache file path and byte size after cached runs).
#
# Exit status of this script: 0 if all checks pass, 1 if any check/run failed, 2 on usage
# or fatal setup errors.

set -uo pipefail

usage() {
  sed -n '2,88p' "$0" | sed 's/^# \{0,1\}//'
}

if [[ $# -lt 2 ]]; then
  echo "Usage: $0 <base-binary> <pr-binary> [project ...]" >&2
  exit 2
fi

BASE_BIN_ARG="$1"
PR_BIN_ARG="$2"
shift 2

PROJECTS=("$@")
if [[ ${#PROJECTS[@]} -eq 0 ]]; then
  PROJECTS=(pinkary-latest laravel-framework)
fi

WORK_ROOT="${WORK_ROOT:-${PUN_EVAL_WORK_ROOT:-/home/max/Projects/bench/work}}"
OUT_DIR="${OUT_DIR:-${PUN_EVAL_OUT_DIR:-/tmp/opencode/cache-eval}}"
RUN_CHECK_WARM="${RUN_CHECK_WARM:-1}"
CHECK_COMPARE_NOCACHE="${CHECK_COMPARE_NOCACHE:-0}"
COPY_VENDOR="${COPY_VENDOR:-0}"
EDIT_FILE_REL="${EDIT_FILE_REL:-}"

abspath() {
  python3 -c 'import os,sys; print(os.path.abspath(sys.argv[1]))' "$1"
}

resolve_bin() {
  local candidate="$1"
  if [[ -x "$candidate" && -f "$candidate" ]]; then
    abspath "$candidate"
    return 0
  fi
  if [[ "$candidate" != */* ]] && command -v "$candidate" >/dev/null 2>&1; then
    command -v "$candidate"
    return 0
  fi
  return 1
}

if ! BASE_BIN="$(resolve_bin "$BASE_BIN_ARG")"; then
  echo "error: base binary not found or not executable: $BASE_BIN_ARG" >&2
  exit 2
fi
if ! PR_BIN="$(resolve_bin "$PR_BIN_ARG")"; then
  echo "error: PR binary not found or not executable: $PR_BIN_ARG" >&2
  exit 2
fi

if [[ -z "$OUT_DIR" || "$OUT_DIR" == "/" ]]; then
  echo "error: refusing unsafe OUT_DIR: '$OUT_DIR'" >&2
  exit 2
fi
WORK_ROOT="$(abspath "$WORK_ROOT")"
OUT_DIR="$(abspath "$OUT_DIR")"
mkdir -p "$OUT_DIR" || { echo "error: cannot create $OUT_DIR" >&2; exit 2; }

SUMMARY_TSV="$OUT_DIR/summary.tsv"
FAILURES_FILE="$OUT_DIR/failures.txt"
: > "$SUMMARY_TSV"
: > "$FAILURES_FILE"
OVERALL_FAIL=0

mark_fail() {
  OVERALL_FAIL=1
  printf 'FAIL: %s\n' "$*" >> "$FAILURES_FILE"
  printf '  FAIL: %s\n' "$*" >&2
}

# --------------------------------------------------------------------------------------
# Small Python helpers (stdlib only)
# --------------------------------------------------------------------------------------

copy_project() {
  local src="$1" dst="$2" copy_vendor="$3"
  python3 - "$src" "$dst" "$copy_vendor" <<'PY'
import os, shutil, sys
src, dst, copy_vendor = sys.argv[1], sys.argv[2], sys.argv[3] == "1"
if os.path.lexists(dst):
    if os.path.isdir(dst) and not os.path.islink(dst):
        shutil.rmtree(dst)
    else:
        os.unlink(dst)
exclude = {".bench", "node_modules", ".git"}
if not copy_vendor:
    exclude.add("vendor")
src_abs = os.path.abspath(src)
def ignore(dirpath, names):
    if os.path.abspath(dirpath) == src_abs:
        return {n for n in names if n in exclude}
    return set()
shutil.copytree(src, dst, symlinks=True, ignore=ignore, copy_function=shutil.copy2)
vendor_src = os.path.join(src, "vendor")
vendor_dst = os.path.join(dst, "vendor")
if not copy_vendor:
    if not os.path.isfile(os.path.join(vendor_src, "autoload.php")):
        print(f"missing {vendor_src}/autoload.php", file=sys.stderr)
        sys.exit(3)
    os.symlink(vendor_src, vendor_dst, target_is_directory=True)
print(f"copied {src} -> {dst} (vendor={'copy' if copy_vendor else 'symlink -> ' + vendor_src})")
PY
}

choose_edit_file() {
  local scratch="$1" candidate="$2"
  python3 - "$scratch" "$candidate" <<'PY'
import os, re, sys
scratch, candidate = sys.argv[1], sys.argv[2]
decl = re.compile(r'^\s*(?:(?:public|protected|private|static|final|abstract|readonly)\s+)*function\s+[A-Za-z_\x80-\xff][A-Za-z0-9_\x80-\xff]*\s*\(', re.M)
def usable(rel):
    p = os.path.join(scratch, rel)
    if not os.path.isfile(p):
        return False
    try:
        text = open(p, encoding="utf-8", errors="replace").read()
    except OSError:
        return False
    return decl.search(text) is not None
if candidate and usable(candidate):
    print(candidate)
    sys.exit(0)
for root in ("app", "src"):
    base = os.path.join(scratch, root)
    if not os.path.isdir(base):
        continue
    for dirpath, dirnames, filenames in os.walk(base):
        dirnames[:] = sorted(d for d in dirnames if d not in ("vendor", ".git", "node_modules"))
        for name in sorted(filenames):
            if not name.endswith(".php"):
                continue
            rel = os.path.relpath(os.path.join(dirpath, name), scratch)
            if usable(rel):
                print(rel)
                sys.exit(0)
sys.exit(2)
PY
}

edit_method_body() {
  local file="$1" marker="$2"
  python3 - "$file" "$marker" <<'PY'
import re, sys
path, marker = sys.argv[1], sys.argv[2]
with open(path, encoding="utf-8") as f:
    text = f.read()
if marker in text:
    print("already-edited")
    sys.exit(0)
newline = "\r\n" if "\r\n" in text else "\n"
lines = text.splitlines(keepends=True)
decl = re.compile(r'^\s*(?:(?:public|protected|private|static|final|abstract|readonly)\s+)*function\s+[A-Za-z_\x80-\xff][A-Za-z0-9_\x80-\xff]*\s*\(')
decl_idx = None
for i, line in enumerate(lines):
    if decl.match(line):
        decl_idx = i
        break
if decl_idx is None:
    print("no method declaration found", file=sys.stderr)
    sys.exit(2)
brace_idx = None
for j in range(decl_idx, min(len(lines), decl_idx + 120)):
    if "{" in lines[j]:
        brace_idx = j
        break
if brace_idx is None:
    print("no method opening brace found", file=sys.stderr)
    sys.exit(2)
line = lines[brace_idx]
indent = line[: len(line) - len(line.lstrip())] + "    "
if not line.endswith("\n"):
    lines[brace_idx] = line + newline
lines.insert(brace_idx + 1, indent + marker + newline)
with open(path, "w", encoding="utf-8") as f:
    f.writelines(lines)
print(f"inserted at line {brace_idx + 2} inside method: {lines[decl_idx].strip()}")
PY
}

# Runs one command with a sanitized environment and measures it.
# Globals set: RUN_EXIT, RUN_WALL, RUN_RSS (bytes).
measure_run() {
  local label="$1" bin="$2" cwd="$3" logdir="$4" cache_dir="$5" stats_flag="$6"
  shift 6
  local out="$logdir/$label.out"
  local err="$logdir/$label.err"
  local meta="$logdir/$label.meta.json"
  mkdir -p "$logdir" "$cache_dir"
  local result
  result="$(python3 - "$bin" "$cwd" "$out" "$err" "$meta" "$cache_dir" "$stats_flag" "$label" "$@" <<'PY'
import json, os, resource, subprocess, sys, time

bin_path, cwd, out_path, err_path, meta_path, cache_dir, stats_flag, label = sys.argv[1:9]
args = sys.argv[9:]

AGENT_ENV = {
    "AI_AGENT", "AGENT", "AUGMENT_AGENT", "AMP_CURRENT_THREAD_ID", "CLAUDE_CODE",
    "CLAUDECODE", "CODEX_SANDBOX", "CODEX_CI", "CODEX_THREAD_ID",
    "CODEX_SANDBOX_NETWORK_DISABLED", "CURSOR_AGENT", "CURSOR_TRACE_ID",
    "GEMINI_CLI", "OPENCODE", "OPENCODE_CLIENT", "OPENCODE_SESSION_ID",
    "REPL_ID", "GROK_PLUGIN_ROOT", "GROK_PLUGIN_DATA", "COPILOT_MODEL",
    "COPILOT_ALLOW_ALL", "COPILOT_GITHUB_TOKEN", "COPILOT_CLI",
    "ANTIGRAVITY_AGENT", "ANTIGRAVITY_CLI_ALIAS", "PI_CODING_AGENT",
    "MATTERHORN_SESSION_ID", "JUNIE_DATA", "JUNIE_SHIM_PATH", "KIRO_AGENT_PATH",
    "KIMI_PLUGIN_ROOT", "CLINE_ACTIVE", "GOOSE_TERMINAL", "OPENCLAW_SHELL",
    "ZCODE_ENV", "PAO_DISABLE", "PAO_FORCE", "GITHUB_ACTIONS",
    "GITHUB_STEP_SUMMARY", "NO_COLOR", "CLICOLOR", "CLICOLOR_FORCE",
}

env = {}
for k, v in os.environ.items():
    if k in AGENT_ENV or k.startswith("PUN_") or k.startswith("PAO_"):
        continue
    env[k] = v
env["PUN_AGENT"] = "0"
env["NO_COLOR"] = "1"
env["PUN_CACHE_DIR"] = cache_dir
if stats_flag == "1":
    env["PUN_CACHE_STATS"] = "1"

cmd = [bin_path] + args
time_bin = "/usr/bin/time"
metrics_path = out_path + ".time"
use_time = os.path.isfile(time_bin) and os.access(time_bin, os.X_OK)
wrapped = ([time_bin, "--quiet", "-f", "%M", "-o", metrics_path] + cmd) if use_time else cmd

os.makedirs(os.path.dirname(out_path), exist_ok=True)
with open(out_path, "wb") as out_f, open(err_path, "wb") as err_f:
    start = time.perf_counter()
    try:
        proc = subprocess.Popen(
            wrapped, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
            stdout=out_f, stderr=err_f, start_new_session=True,
        )
        rc = proc.wait()
    except OSError as exc:
        out_f.write(f"[eval-cache] failed to spawn: {exc}\n".encode())
        rc = 127
    elapsed = time.perf_counter() - start
    if rc < 0:
        rc = 128 + (-rc)

peak = 0
if use_time:
    try:
        with open(metrics_path) as f:
            parts = f.read().strip().split()
        if parts:
            peak = int(parts[-1]) * 1024
    except (OSError, ValueError):
        peak = 0
if peak <= 0:
    try:
        peak = int(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss) * 1024
    except Exception:
        peak = 0

meta = {
    "label": label,
    "command": cmd,
    "cwd": cwd,
    "cache_dir": cache_dir,
    "stats_flag": stats_flag,
    "exit_code": rc,
    "wall_seconds": elapsed,
    "max_rss_bytes": peak,
    "time_wrapper": use_time,
}
with open(meta_path, "w") as f:
    json.dump(meta, f, indent=2)
print(f"{rc} {elapsed:.6f} {peak}")
PY
)"
  local pyrc=$?
  if [[ $pyrc -ne 0 || -z "$result" ]]; then
    printf 'error: measurement helper failed for %s (rc=%s)\n' "$label" "$pyrc" >&2
    RUN_EXIT=125
    RUN_WALL="0.000000"
    RUN_RSS=0
    return 1
  fi
  IFS=' ' read -r RUN_EXIT RUN_WALL RUN_RSS <<< "$result"
  return 0
}

# Parses `analyse cache: unchanged=... analysed=... reused=...` lines from stderr.
# Sets STATS_DISPLAY, ST_UNCHANGED, ST_ANALYSED, ST_REUSED.
parse_stats() {
  local errfile="$1"
  local out
  out="$(python3 - "$errfile" <<'PY'
import re, sys
try:
    text = open(sys.argv[1], errors="replace").read()
except OSError:
    text = ""
pat = re.compile(r"^analyse cache:\s*unchanged=(true|false)\s+analysed=(\d+)\s+reused=(\d+)\s*$", re.M)
matches = pat.findall(text)
if not matches:
    print("none|none|0|0")
else:
    display = "; ".join(f"unchanged={u} analysed={a} reused={r}" for u, a, r in matches)
    u, a, r = matches[-1]
    print(f"{display}|{u}|{a}|{r}")
PY
)"
  IFS='|' read -r STATS_DISPLAY ST_UNCHANGED ST_ANALYSED ST_REUSED <<< "$out"
  [[ -n "${STATS_DISPLAY:-}" ]] || STATS_DISPLAY="none"
  [[ -n "${ST_UNCHANGED:-}" ]] || ST_UNCHANGED="none"
  [[ -n "${ST_ANALYSED:-}" ]] || ST_ANALYSED="0"
  [[ -n "${ST_REUSED:-}" ]] || ST_REUSED="0"
}

# Appends a cache snapshot (paths + byte sizes) for <cache>/analyse to cache-info.txt.
# Sets CACHE_BYTES and CACHE_FILES.
record_cache_info() {
  local analyse_dir="$1" info_file="$2" label="$3"
  local out
  out="$(python3 - "$analyse_dir" "$info_file" "$label" <<'PY'
import os, sys
analyse_dir, info_file, label = sys.argv[1:4]
files = []
if os.path.isdir(analyse_dir):
    for dirpath, dirnames, filenames in os.walk(analyse_dir):
        dirnames.sort()
        for name in sorted(filenames):
            p = os.path.join(dirpath, name)
            try:
                st = os.stat(p)
            except OSError:
                continue
            files.append((p, st.st_size))
files.sort()
total = sum(size for _, size in files)
with open(info_file, "a") as f:
    f.write(f"=== {label} ===\n")
    f.write(f"analyse_dir={analyse_dir}\n")
    for p, size in files:
        f.write(f"file={p}\tsize={size}\n")
    if not files:
        f.write("(no cache files)\n")
    f.write(f"total_bytes={total}\n\n")
print(f"{total} {len(files)}")
PY
)"
  IFS=' ' read -r CACHE_BYTES CACHE_FILES <<< "$out"
  [[ -n "${CACHE_BYTES:-}" ]] || CACHE_BYTES=0
  [[ -n "${CACHE_FILES:-}" ]] || CACHE_FILES=0
}

# Counts regular files under a directory (used to verify --no-cache writes nothing).
count_files_under() {
  local dir="$1"
  python3 - "$dir" <<'PY'
import os, sys
root = sys.argv[1]
paths = []
if os.path.isdir(root):
    for dirpath, dirnames, filenames in os.walk(root):
        for name in filenames:
            paths.append(os.path.join(dirpath, name))
for p in sorted(paths):
    print(p)
PY
}

# Compares two stdout files byte-for-byte.  Sets CMP_STDOUT to "match" or "diff";
# appends first-difference details to <detail_file> on mismatch.
compare_stdout() {
  local file_a="$1" file_b="$2" detail_file="$3" label="$4"
  local out
  out="$(python3 - "$file_a" "$file_b" "$detail_file" "$label" <<'PY'
import hashlib, sys
a, b, detail, label = sys.argv[1:5]
def read(p):
    try:
        data = open(p, "rb").read()
    except OSError:
        data = b""
    return data
da, db = read(a), read(b)
if da == db:
    print("match")
    sys.exit(0)
la, lb = da.splitlines(), db.splitlines()
first = 0
for i in range(max(len(la), len(lb))):
    if i >= len(la) or i >= len(lb) or la[i] != lb[i]:
        first = i + 1
        break
with open(detail, "a") as f:
    f.write(f"[{label}] stdout DIFF\n")
    f.write(f"  A: {a} bytes={len(da)} sha256={hashlib.sha256(da).hexdigest()}\n")
    f.write(f"  B: {b} bytes={len(db)} sha256={hashlib.sha256(db).hexdigest()}\n")
    f.write(f"  first differing line={first}\n")
    if 1 <= first <= len(la):
        f.write(f"  A line: {la[first-1][:300]!r}\n")
    if 1 <= first <= len(lb):
        f.write(f"  B line: {lb[first-1][:300]!r}\n")
print("diff")
PY
)"
  CMP_STDOUT="${out:-diff}"
}

add_row() {
  local project="$1" scenario="$2" exit_code="$3" wall="$4" rss="$5" cache_bytes="$6" stats="$7" check="$8"
  stats="${stats//$'\t'/ }"
  stats="${stats//$'\n'/ }"
  check="${check//$'\t'/ }"
  check="${check//$'\n'/ }"
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$project" "$scenario" "$exit_code" "$wall" "$rss" "$cache_bytes" "$stats" "$check" >> "$SUMMARY_TSV"
}

is_run_error() {
  local rc="$1"
  [[ "$rc" != "0" && "$rc" != "1" ]]
}

# --------------------------------------------------------------------------------------
# Tool validation + base capability detection
# --------------------------------------------------------------------------------------

TOOLS_LOG="$OUT_DIR/tools.txt"
{
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "base=$BASE_BIN"
  echo "pr=$PR_BIN"
  echo "work_root=$WORK_ROOT"
  echo "out_dir=$OUT_DIR"
} > "$TOOLS_LOG"

run_version() {
  local role="$1" bin="$2" out rc
  out="$(env PUN_AGENT=0 NO_COLOR=1 "$bin" --version 2>&1)"
  rc=$?
  printf '%s --version (rc=%s): %s\n' "$role" "$rc" "${out:-<no output>}" | tee -a "$TOOLS_LOG"
  if [[ $rc -ne 0 ]]; then
    mark_fail "$role binary version check failed (rc=$rc): $bin"
  fi
}

echo "base binary: $BASE_BIN"
echo "pr binary:   $PR_BIN"
run_version base "$BASE_BIN"
run_version pr "$PR_BIN"

BASE_HAS_NO_CACHE=0
BASE_HELP_FILE="$OUT_DIR/base-analyse-help.txt"
"$BASE_BIN" analyse --help > "$BASE_HELP_FILE" 2>&1
base_help_rc=$?
if [[ $base_help_rc -ne 0 ]]; then
  "$BASE_BIN" --help > "$OUT_DIR/base-help.txt" 2>&1 || true
  if [[ -f "$OUT_DIR/base-help.txt" ]] && grep -Fq -- '--no-cache' "$OUT_DIR/base-help.txt"; then
    BASE_HAS_NO_CACHE=1
  fi
elif grep -Fq -- '--no-cache' "$BASE_HELP_FILE"; then
  BASE_HAS_NO_CACHE=1
fi
{
  echo "base_analyse_help_rc=$base_help_rc"
  echo "base_has_no_cache=$BASE_HAS_NO_CACHE"
} >> "$TOOLS_LOG"
if [[ $BASE_HAS_NO_CACHE -eq 1 ]]; then
  echo "base supports analyse --no-cache"
else
  echo "base does not advertise analyse --no-cache; base sanity runs without it using a fresh PUN_CACHE_DIR"
fi

# --------------------------------------------------------------------------------------
# Per-project evaluation
# --------------------------------------------------------------------------------------

for project in "${PROJECTS[@]}"; do
  echo
  echo "=== project: $project ==="
  src="$WORK_ROOT/$project"
  project_dir="$OUT_DIR/$project"
  scratch="$project_dir/scratch"
  logs="$project_dir/logs"
  caches="$project_dir/caches"
  cache_info="$project_dir/cache-info.txt"
  compare_detail="$project_dir/compare-details.txt"

  if [[ ! -d "$src" ]]; then
    mark_fail "$project: work tree not found: $src"
    continue
  fi
  if [[ ! -f "$src/pun.toml" ]]; then
    mark_fail "$project: missing $src/pun.toml"
    continue
  fi
  if [[ ! -f "$src/vendor/autoload.php" ]]; then
    mark_fail "$project: missing $src/vendor/autoload.php"
    continue
  fi

  rm -rf -- "$project_dir"
  mkdir -p "$logs" "$caches"
  : > "$cache_info"
  : > "$compare_detail"

  echo "copying source to scratch: $scratch"
  if ! copy_project "$src" "$scratch" "$COPY_VENDOR" > "$logs/copy.log" 2>&1; then
    cat "$logs/copy.log" >&2
    mark_fail "$project: failed to create scratch copy"
    continue
  fi
  cat "$logs/copy.log"

  # Verify vendor reachability through scratch.
  if [[ ! -r "$scratch/vendor/autoload.php" ]]; then
    mark_fail "$project: scratch vendor/autoload.php is not readable"
    continue
  fi
  {
    if [[ -L "$scratch/vendor" ]]; then
      echo "vendor=symlink -> $(readlink "$scratch/vendor")"
    else
      echo "vendor=directory (COPY_VENDOR=$COPY_VENDOR)"
    fi
    echo "vendor_autoload_readable=yes"
    echo "pun_toml_analyse_section:"
    awk '/^\[analyse\]/{flag=1} flag{print}' "$scratch/pun.toml"
  } > "$logs/scratch-info.txt"

  # Scenario 1: base sanity run.
  base_cache="$caches/base"
  rm -rf -- "$base_cache"
  mkdir -p "$base_cache"
  base_args=(analyse --format=json)
  if [[ $BASE_HAS_NO_CACHE -eq 1 ]]; then
    base_args+=(--no-cache)
  fi
  measure_run "base-analyse" "$BASE_BIN" "$scratch" "$logs" "$base_cache" 0 "${base_args[@]}" || true
  base_rc="$RUN_EXIT"; base_wall="$RUN_WALL"; base_rss="$RUN_RSS"
  base_check="base sanity"
  if is_run_error "$base_rc"; then
    base_check="FAIL: base run error/crash (exit=$base_rc)"
    mark_fail "$project: base analyse exited $base_rc"
  elif [[ $BASE_HAS_NO_CACHE -eq 0 ]]; then
    base_check="base lacks --no-cache; ran without it (fresh cache dir)"
  else
    base_check="base --no-cache supported"
  fi
  add_row "$project" "base analyse --format=json (sanity)" "$base_rc" "$base_wall" "$base_rss" "-" "n/a" "$base_check"

  # Scenario 2: PR analyse --no-cache.
  nocache_cache="$caches/pr-nocache"
  rm -rf -- "$nocache_cache"
  mkdir -p "$nocache_cache"
  measure_run "pr-analyse-nocache" "$PR_BIN" "$scratch" "$logs" "$nocache_cache" 1 \
    analyse --format=json --no-cache || true
  no_rc="$RUN_EXIT"; no_wall="$RUN_WALL"; no_rss="$RUN_RSS"
  parse_stats "$logs/pr-analyse-nocache.err"
  no_stats="$STATS_DISPLAY"
  no_cache_writes="$(count_files_under "$nocache_cache")"
  compare_stdout "$logs/base-analyse.out" "$logs/pr-analyse-nocache.out" "$compare_detail" "base vs pr-nocache"
  base_cmp="$CMP_STDOUT"
  check=""
  if [[ "$base_cmp" != "match" || "$base_rc" != "$no_rc" ]]; then
    check="FAIL: pr --no-cache vs base (stdout=$base_cmp, exit=$no_rc/base=$base_rc)"
    mark_fail "$project: PR --no-cache differs from base (stdout=$base_cmp, exit=$no_rc vs $base_rc)"
  else
    check="ok: matches base stdout+exit"
  fi
  if is_run_error "$no_rc"; then
    check="$check; FAIL: run error/crash (exit=$no_rc)"
    mark_fail "$project: PR analyse --no-cache exited $no_rc"
  fi
  if [[ -n "$no_cache_writes" ]]; then
    printf '%s\n' "$no_cache_writes" > "$logs/pr-nocache-cache-writes.txt"
    check="$check; FAIL: --no-cache wrote cache files"
    mark_fail "$project: --no-cache wrote cache files under $nocache_cache"
  else
    check="$check; no cache writes"
  fi
  if [[ "$no_stats" != "none" ]]; then
    check="$check; FAIL: stats printed with --no-cache"
    mark_fail "$project: --no-cache printed cache stats: $no_stats"
  fi
  add_row "$project" "pr analyse --format=json --no-cache" "$no_rc" "$no_wall" "$no_rss" "0" "$no_stats" "$check"

  # Scenario 3: PR first cached run (fresh PUN_CACHE_DIR).
  pr_cache="$caches/pr-cache"
  rm -rf -- "$pr_cache"
  mkdir -p "$pr_cache"
  measure_run "pr-analyse-cold-cached" "$PR_BIN" "$scratch" "$logs" "$pr_cache" 1 \
    analyse --format=json || true
  cold_rc="$RUN_EXIT"; cold_wall="$RUN_WALL"; cold_rss="$RUN_RSS"
  parse_stats "$logs/pr-analyse-cold-cached.err"
  cold_stats="$STATS_DISPLAY"
  record_cache_info "$pr_cache/analyse" "$cache_info" "first cached run (cold-ish)"
  cold_cache_bytes="$CACHE_BYTES"; cold_cache_files="$CACHE_FILES"
  compare_stdout "$logs/pr-analyse-nocache.out" "$logs/pr-analyse-cold-cached.out" "$compare_detail" "pr-nocache vs pr-cold-cached"
  cold_cmp="$CMP_STDOUT"
  check=""
  if [[ "$cold_cmp" != "match" || "$no_rc" != "$cold_rc" ]]; then
    check="FAIL: cached vs --no-cache (stdout=$cold_cmp, exit=$cold_rc/no=$no_rc)"
    mark_fail "$project: first cached run differs from --no-cache (stdout=$cold_cmp, exit=$cold_rc vs $no_rc)"
  else
    check="ok: matches --no-cache stdout+exit"
  fi
  if is_run_error "$cold_rc"; then
    check="$check; FAIL: run error/crash (exit=$cold_rc)"
    mark_fail "$project: first cached run exited $cold_rc"
  fi
  if [[ "$ST_UNCHANGED" != "false" || "$ST_ANALYSED" -eq 0 || "$ST_REUSED" -ne 0 ]]; then
    check="$check; FAIL: cold stats ($cold_stats)"
    mark_fail "$project: cold cached stats unexpected: $cold_stats"
  else
    check="$check; cold stats ok"
  fi
  if [[ "$cold_cache_files" -eq 0 ]]; then
    check="$check; FAIL: no cache file written"
    mark_fail "$project: no cache file under $pr_cache/analyse after cached run"
  else
    check="$check; cache_files=$cold_cache_files"
  fi
  add_row "$project" "pr analyse --format=json cached (first/cold-ish)" "$cold_rc" "$cold_wall" "$cold_rss" "$cold_cache_bytes" "$cold_stats" "$check"

  # Scenario 4: PR unchanged re-run (same cache).
  measure_run "pr-analyse-warm-cached" "$PR_BIN" "$scratch" "$logs" "$pr_cache" 1 \
    analyse --format=json || true
  warm_rc="$RUN_EXIT"; warm_wall="$RUN_WALL"; warm_rss="$RUN_RSS"
  parse_stats "$logs/pr-analyse-warm-cached.err"
  warm_stats="$STATS_DISPLAY"
  record_cache_info "$pr_cache/analyse" "$cache_info" "unchanged re-run"
  warm_cache_bytes="$CACHE_BYTES"
  compare_stdout "$logs/pr-analyse-nocache.out" "$logs/pr-analyse-warm-cached.out" "$compare_detail" "pr-nocache vs pr-warm-cached"
  warm_cmp="$CMP_STDOUT"
  check=""
  if [[ "$warm_cmp" != "match" || "$no_rc" != "$warm_rc" ]]; then
    check="FAIL: cached vs --no-cache (stdout=$warm_cmp, exit=$warm_rc/no=$no_rc)"
    mark_fail "$project: unchanged cached re-run differs from --no-cache (stdout=$warm_cmp, exit=$warm_rc vs $no_rc)"
  else
    check="ok: matches --no-cache stdout+exit"
  fi
  if is_run_error "$warm_rc"; then
    check="$check; FAIL: run error/crash (exit=$warm_rc)"
    mark_fail "$project: unchanged cached re-run exited $warm_rc"
  fi
  if [[ "$ST_UNCHANGED" != "true" || "$ST_ANALYSED" -ne 0 || "$ST_REUSED" -eq 0 ]]; then
    check="$check; FAIL: expected unchanged=true analysed=0 reused>0 ($warm_stats)"
    mark_fail "$project: unchanged re-run stats unexpected: $warm_stats"
  else
    check="$check; unchanged=true stats ok"
  fi
  add_row "$project" "pr analyse --format=json cached (unchanged re-run)" "$warm_rc" "$warm_wall" "$warm_rss" "$warm_cache_bytes" "$warm_stats" "$check"

  # Scenario 5 (optional): warm pun check --test --format=json.
  if [[ "$RUN_CHECK_WARM" == "1" ]]; then
    # Untimed warm-up: runs format+lint+analyse through the cache, filling results/ and analyse/.
    measure_run "pr-check-warmup" "$PR_BIN" "$scratch" "$logs" "$pr_cache" 1 \
      check --test --format=json || true
    checkup_rc="$RUN_EXIT"
    parse_stats "$logs/pr-check-warmup.err"
    checkup_stats="$STATS_DISPLAY"
    if is_run_error "$checkup_rc"; then
      mark_fail "$project: check warm-up exited $checkup_rc"
    fi

    measure_run "pr-check-warm" "$PR_BIN" "$scratch" "$logs" "$pr_cache" 1 \
      check --test --format=json || true
    check_rc="$RUN_EXIT"; check_wall="$RUN_WALL"; check_rss="$RUN_RSS"
    parse_stats "$logs/pr-check-warm.err"
    check_stats="$STATS_DISPLAY"
    record_cache_info "$pr_cache/analyse" "$cache_info" "warm check"
    check_cache_bytes="$CACHE_BYTES"
    compare_stdout "$logs/pr-check-warmup.out" "$logs/pr-check-warm.out" "$compare_detail" "pr-check-warmup vs pr-check-warm"
    check_cmp="$CMP_STDOUT"
    check="warm-up: exit=$checkup_rc stats=$checkup_stats"
    if [[ "$check_cmp" != "match" || "$checkup_rc" != "$check_rc" ]]; then
      check="$check; FAIL: warm vs warm-up (stdout=$check_cmp, exit=$check_rc/$checkup_rc)"
      mark_fail "$project: warm check differs from warm-up (stdout=$check_cmp, exit=$check_rc vs $checkup_rc)"
    else
      check="$check; matches warm-up stdout+exit"
    fi
    if is_run_error "$check_rc"; then
      check="$check; FAIL: run error/crash (exit=$check_rc)"
      mark_fail "$project: warm check exited $check_rc"
    fi
    if [[ "$CHECK_COMPARE_NOCACHE" == "1" ]]; then
      check_nocache_cache="$caches/pr-check-nocache"
      rm -rf -- "$check_nocache_cache"
      mkdir -p "$check_nocache_cache"
      measure_run "pr-check-nocache" "$PR_BIN" "$scratch" "$logs" "$check_nocache_cache" 1 \
        check --test --format=json --no-cache || true
      check_no_rc="$RUN_EXIT"
      parse_stats "$logs/pr-check-nocache.err"
      check_no_stats="$STATS_DISPLAY"
      compare_stdout "$logs/pr-check-nocache.out" "$logs/pr-check-warm.out" "$compare_detail" "pr-check-nocache vs pr-check-warm"
      check_nocmp="$CMP_STDOUT"
      if [[ "$check_nocmp" != "match" || "$check_no_rc" != "$check_rc" ]]; then
        check="$check; FAIL: warm check vs check --no-cache (stdout=$check_nocmp, exit=$check_rc/no=$check_no_rc)"
        mark_fail "$project: warm check differs from check --no-cache (stdout=$check_nocmp, exit=$check_rc vs $check_no_rc)"
      else
        check="$check; matches check --no-cache stdout+exit"
      fi
      if [[ "$check_no_stats" != "none" ]]; then
        mark_fail "$project: check --no-cache printed cache stats: $check_no_stats"
      fi
    fi
    add_row "$project" "pr check --test --format=json cached (warm)" "$check_rc" "$check_wall" "$check_rss" "$check_cache_bytes" "$check_stats" "$check"
  else
    echo "skipping warm pun check (RUN_CHECK_WARM=$RUN_CHECK_WARM)"
    echo "warm pun check skipped (RUN_CHECK_WARM=$RUN_CHECK_WARM)" >> "$logs/notes.txt"
  fi

  # Scenario 6: single-file body edit, then cached and --no-cache runs.
  case "$project" in
    pinkary-latest) candidate="${EDIT_FILE_REL:-app/Models/Hashtag.php}" ;;
    laravel-framework) candidate="${EDIT_FILE_REL:-src/Illuminate/Support/ProcessUtils.php}" ;;
    *) candidate="${EDIT_FILE_REL:-}" ;;
  esac
  edit_rel="$(choose_edit_file "$scratch" "$candidate" 2>> "$logs/edit.log")"
  choose_rc=$?
  if [[ $choose_rc -ne 0 || -z "$edit_rel" ]]; then
    echo "error: could not choose an edit target for $project" >&2
    mark_fail "$project: could not choose edit target"
    continue
  fi
  edit_abs="$scratch/$edit_rel"
  marker="// pun-cache-eval: harmless body edit"
  edit_desc="$(edit_method_body "$edit_abs" "$marker" 2>> "$logs/edit.log")"
  edit_rc=$?
  {
    echo "edit_target=$edit_rel"
    echo "edit_marker=$marker"
    echo "edit_result=$edit_desc"
  } >> "$logs/edit.log"
  if [[ $edit_rc -ne 0 ]]; then
    cat "$logs/edit.log" >&2
    mark_fail "$project: failed to edit method body in $edit_rel"
    continue
  fi
  echo "edited $edit_rel: $edit_desc"

  measure_run "pr-analyse-edit-cached" "$PR_BIN" "$scratch" "$logs" "$pr_cache" 1 \
    analyse --format=json || true
  edit_c_rc="$RUN_EXIT"; edit_c_wall="$RUN_WALL"; edit_c_rss="$RUN_RSS"
  parse_stats "$logs/pr-analyse-edit-cached.err"
  edit_c_stats="$STATS_DISPLAY"
  edit_c_unchanged="$ST_UNCHANGED"; edit_c_analysed="$ST_ANALYSED"; edit_c_reused="$ST_REUSED"
  record_cache_info "$pr_cache/analyse" "$cache_info" "after body edit (cached)"
  edit_c_cache_bytes="$CACHE_BYTES"

  edit_nocache_cache="$caches/pr-edit-nocache"
  rm -rf -- "$edit_nocache_cache"
  mkdir -p "$edit_nocache_cache"
  measure_run "pr-analyse-edit-nocache" "$PR_BIN" "$scratch" "$logs" "$edit_nocache_cache" 1 \
    analyse --format=json --no-cache || true
  edit_no_rc="$RUN_EXIT"; edit_no_wall="$RUN_WALL"; edit_no_rss="$RUN_RSS"
  parse_stats "$logs/pr-analyse-edit-nocache.err"
  edit_no_stats="$STATS_DISPLAY"

  compare_stdout "$logs/pr-analyse-edit-nocache.out" "$logs/pr-analyse-edit-cached.out" "$compare_detail" "pr-edit-nocache vs pr-edit-cached"
  edit_cmp="$CMP_STDOUT"
  edit_check=""
  if [[ "$edit_cmp" != "match" || "$edit_no_rc" != "$edit_c_rc" ]]; then
    edit_check="FAIL: cached vs --no-cache after edit (stdout=$edit_cmp, exit=$edit_c_rc/no=$edit_no_rc)"
    mark_fail "$project: cached edit output differs from --no-cache (stdout=$edit_cmp, exit=$edit_c_rc vs $edit_no_rc)"
  else
    edit_check="ok: cached matches --no-cache after edit (stdout+exit); target=$edit_rel"
  fi
  if is_run_error "$edit_c_rc" || is_run_error "$edit_no_rc"; then
    edit_check="$edit_check; FAIL: run error/crash (cached=$edit_c_rc no-cache=$edit_no_rc)"
    mark_fail "$project: edit scenario run error/crash (cached=$edit_c_rc no-cache=$edit_no_rc)"
  fi
  if [[ "$edit_c_unchanged" != "false" || "$edit_c_analysed" -lt 1 || "$edit_c_reused" -eq 0 ]]; then
    edit_check="$edit_check; FAIL: expected unchanged=false, analysed>=1, reused>0 ($edit_c_stats)"
    mark_fail "$project: body edit cached stats expected analysed>=1 reused>0; got: $edit_c_stats"
  else
    edit_check="$edit_check; analysed=$edit_c_analysed reused=$edit_c_reused"
  fi
  if [[ "$edit_no_stats" != "none" ]]; then
    edit_check="$edit_check; FAIL: --no-cache printed stats"
    mark_fail "$project: edit --no-cache printed cache stats: $edit_no_stats"
  fi
  if [[ -n "$(count_files_under "$edit_nocache_cache")" ]]; then
    edit_check="$edit_check; FAIL: --no-cache wrote cache files"
    mark_fail "$project: edit --no-cache wrote cache files under $edit_nocache_cache"
  fi
  add_row "$project" "pr analyse cached (single body edit: $edit_rel)" "$edit_c_rc" "$edit_c_wall" "$edit_c_rss" "$edit_c_cache_bytes" "$edit_c_stats" "$edit_check"
  add_row "$project" "pr analyse --no-cache (after body edit)" "$edit_no_rc" "$edit_no_wall" "$edit_no_rss" "0" "$edit_no_stats" "comparison run; target=$edit_rel"

  {
    echo "scratch=$scratch"
    echo "logs=$logs"
    echo "cache_info=$cache_info"
    echo "edit_target=$edit_rel"
    echo "base_has_no_cache=$BASE_HAS_NO_CACHE"
  } > "$project_dir/info.txt"
done

# --------------------------------------------------------------------------------------
# Markdown summary
# --------------------------------------------------------------------------------------

SUMMARY_MD="$OUT_DIR/summary.md"
python3 - "$SUMMARY_TSV" "$SUMMARY_MD" "$BASE_HAS_NO_CACHE" "$OUT_DIR" "${PROJECTS[@]}" <<'PY' | tee "$SUMMARY_MD"
import sys
tsv, md_path, base_no_cache, out_dir, *projects = sys.argv[1:]
rows = []
with open(tsv) as f:
    for line in f:
        line = line.rstrip("\n")
        if not line:
            continue
        parts = line.split("\t")
        if len(parts) < 8:
            parts += [""] * (8 - len(parts))
        rows.append(parts)

def status(rc):
    try:
        n = int(rc)
    except ValueError:
        return rc
    if n == 0:
        return "clean (0)"
    if n == 1:
        return "findings (1)"
    if n == 2:
        return "RUN ERROR (2)"
    if n > 128:
        return f"CRASH (signal {n - 128})"
    return f"unexpected ({n})"

def fmt_seconds(v):
    try:
        return f"{float(v):.3f}"
    except ValueError:
        return v

def fmt_mib(v, places=2):
    if v in ("", "-"):
        return "-"
    try:
        return f"{int(v) / 1048576:.{places}f}"
    except ValueError:
        return v

def esc(s):
    return str(s).replace("|", "\\|").replace("\n", " ")

lines = []
lines.append("# PR #195 cache evaluation summary")
lines.append("")
if base_no_cache == "1":
    lines.append("- Base `analyse --no-cache`: supported (detected via `analyse --help`).")
else:
    lines.append("- Base `analyse --no-cache`: NOT advertised (detected via `analyse --help`); base ran without the flag with a fresh isolated `PUN_CACHE_DIR`.")
lines.append(f"- Output root: `{out_dir}`")
lines.append(f"- Projects: {', '.join(projects)}")
lines.append("")
lines.append("| Project | Scenario | Exit | Status | Wall (s) | Max RSS (MiB) | Cache file (MiB) | Stats | Check / Match |")
lines.append("|---|---|---:|---|---:|---:|---:|---|---|")
for r in rows:
    project, scenario, rc, wall, rss, cache_bytes, stats, check = r[:8]
    lines.append(
        f"| {esc(project)} | {esc(scenario)} | {esc(rc)} | {esc(status(rc))} | "
        f"{esc(fmt_seconds(wall))} | {esc(fmt_mib(rss, 1))} | {esc(fmt_mib(cache_bytes, 3))} | "
        f"{esc(stats)} | {esc(check)} |"
    )
lines.append("")
lines.append("Raw logs and metrics: `" + out_dir + "/<project>/logs/`; cache file paths/sizes: `" + out_dir + "/<project>/cache-info.txt`.")
print("\n".join(lines))
PY

if [[ $OVERALL_FAIL -ne 0 ]]; then
  echo
  echo "RESULT: FAIL (see $FAILURES_FILE and raw logs under $OUT_DIR)"
  exit 1
fi
echo
echo "RESULT: PASS (all stdout/exit comparisons and expectations matched)"
echo "Raw logs: $OUT_DIR/<project>/logs/"
exit 0
