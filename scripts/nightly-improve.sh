#!/usr/bin/env bash
set -euo pipefail

# Spawn Sheprd (Herdr GUI) background chats to continuously improve Kglance.
# Picks N modules in order each night from MODULE_QUEUE and increments the cursor.

SHEPRD_AGENT="${SHEPRD_AGENT:-antigravity}"
MODE="${MODE:-split}" # split | single
MAX_ROUNDS="${MAX_ROUNDS:-6}"
BATCH_SIZE="${BATCH_SIZE:-3}"
TARGETS=""
DRY_RUN=false
WINDOW_ID="${WINDOW_ID:-}"

# Ordered rotation across all Kglance modules (30 modules = 10 nights @ 3/night)
MODULE_QUEUE=(
    markdown epub pdf
    office typst notebook
    sheet json text
    sqlite image svg
    video audio tts
    font psd krita
    model3d lightbox grid
    archive folder file_tree
    common core engine
    dbus ui app
)

usage() {
    cat <<'EOF'
Usage: scripts/nightly-improve.sh [OPTIONS]

Spawn background chat(s) in Sheprd (Herdr GUI) to run continuous improvement loops.
By default, picks the next 3 modules in order from .agents/nightly-cursor.local,
opens an isolated worktree window per module (split mode), and increments the cursor.

Options:
  -a, --agent <NAME>       Agent backend for sheprd chat new (default: antigravity)
                           Options: antigravity, claude, codex, copilot, gemini, kimi, muse, opencode, pi
  -m, --mode <MODE>        split:  1 isolated-worktree chat per module (default)
                           single: 1 orchestrator chat covering all picked modules
  -b, --batch-size <N>     Number of modules to pick per night (default: 3, max: 30)
  -t, --targets <LIST>     Override rotation with explicit comma-separated modules
                           (does not advance .agents/nightly-cursor.local)
  -r, --max-rounds <N>     Max dual-subagent rounds per chat (default: 6)
  -w, --window <ID>        Target Sheprd window ID (for single mode / cron outside Herdr)
  -n, --dry-run            Print plan & commands without spawning chats or advancing cursor
  -h, --help               Show this help message

Examples:
  ./scripts/nightly-improve.sh --dry-run
  ./scripts/nightly-improve.sh
  ./scripts/nightly-improve.sh --batch-size 3 --max-rounds 8 --agent antigravity
  ./scripts/nightly-improve.sh --targets markdown,core --mode split
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        -a | --agent)
            SHEPRD_AGENT="${2:?Missing value for $1}"
            shift 2
            ;;
        -m | --mode)
            MODE="${2:?Missing value for $1}"
            shift 2
            ;;
        -b | --batch-size)
            BATCH_SIZE="${2:?Missing value for $1}"
            shift 2
            ;;
        -t | --targets)
            TARGETS="${2:?Missing value for $1}"
            shift 2
            ;;
        -r | --max-rounds)
            MAX_ROUNDS="${2:?Missing value for $1}"
            shift 2
            ;;
        -w | --window)
            WINDOW_ID="${2:?Missing value for $1}"
            shift 2
            ;;
        -n | --dry-run)
            DRY_RUN=true
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            usage >&2
            exit 1
            ;;
    esac
done

case "$MODE" in
    split | single) ;;
    *)
        echo "Error: Invalid --mode '$MODE' (expected 'split' or 'single')." >&2
        exit 2
        ;;
esac

total_modules=${#MODULE_QUEUE[@]}

if ! [[ "$BATCH_SIZE" =~ ^[1-9][0-9]*$ ]] || ((BATCH_SIZE > total_modules)); then
    echo "Error: --batch-size must be an integer between 1 and ${total_modules} (got '$BATCH_SIZE')." >&2
    exit 2
fi

if ! [[ "$MAX_ROUNDS" =~ ^[1-9][0-9]*$ ]]; then
    echo "Error: --max-rounds must be a positive integer (got '$MAX_ROUNDS')." >&2
    exit 2
fi

if ! $DRY_RUN && [[ "$MODE" == "split" ]] && ! command -v python3 >/dev/null 2>&1; then
    echo "Error: 'python3' is required in split mode to resolve worktree window IDs." >&2
    exit 1
fi

if ! command -v sheprd >/dev/null 2>&1; then
    echo "Error: 'sheprd' command not found in PATH." >&2
    exit 1
fi

if ! $DRY_RUN && ! sheprd status >/dev/null 2>&1; then
    echo "Error: Sheprd GUI is not running. Start Sheprd first." >&2
    exit 3
fi

# Always resolve the main repository root (even if invoked from outside the repo or inside a worktree)
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(git -C "${script_dir}/.." rev-parse --path-format=absolute --git-common-dir 2>/dev/null | sed 's|/\.git$||')"
if [[ -z "$repo_root" ]]; then
    echo "Error: Could not resolve git repository root." >&2
    exit 1
fi
cd "$repo_root"

cursor_file="${repo_root}/.agents/nightly-cursor.local"
ledger_file="${repo_root}/.agents/nightly-ledger.local.md"

current_cursor=0
if [[ -f "$cursor_file" ]]; then
    raw_cursor="$(tr -d '[:space:]' <"$cursor_file")"
    if [[ "$raw_cursor" =~ ^[0-9]+$ ]]; then
        current_cursor=$((10#$raw_cursor % total_modules))
    elif [[ -n "$raw_cursor" ]]; then
        echo "Warning: Ignoring corrupt cursor '$raw_cursor' in $cursor_file; resetting to 0." >&2
    fi
fi

module_dir() {
    case "$1" in
        app | core | dbus | engine | ui)
            echo "src/${1}"
            ;;
        *)
            echo "src/features/${1}"
            ;;
    esac
}

module_scope() {
    echo "${1} ($(module_dir "$1")/)"
}

selected_targets=()
advance_cursor=false

if [[ -n "$TARGETS" ]]; then
    IFS=',' read -ra raw_list <<<"$TARGETS"
    for item in "${raw_list[@]}"; do
        item="$(printf '%s' "$item" | tr -d '[:space:]')"
        [[ -z "$item" ]] && continue
        mod_path="${repo_root}/$(module_dir "$item")"
        if [[ ! -d "$mod_path" ]]; then
            echo "Error: Unknown module '$item' (directory '$mod_path' does not exist)." >&2
            exit 2
        fi
        selected_targets+=("$item")
    done
    if ((${#selected_targets[@]} == 0)); then
        echo "Error: --targets produced no valid modules." >&2
        exit 2
    fi
else
    advance_cursor=true
    for ((i = 0; i < BATCH_SIZE; i++)); do
        idx=$(((current_cursor + i) % total_modules))
        selected_targets+=("${MODULE_QUEUE[$idx]}")
    done
    next_cursor=$(((current_cursor + BATCH_SIZE) % total_modules))
fi

echo "Tonight's targets (${#selected_targets[@]}): ${selected_targets[*]}"
if $advance_cursor; then
    next_preview=()
    for ((i = 0; i < BATCH_SIZE; i++)); do
        idx=$(((next_cursor + i) % total_modules))
        next_preview+=("${MODULE_QUEUE[$idx]}")
    done
    echo "Rotation cursor: ${current_cursor} -> ${next_cursor} (next night: ${next_preview[*]})"
fi

spawn_chat() {
    local title="$1"
    local prompt="$2"
    local target_window="${3-}"
    local -a cmd=(sheprd chat new "$SHEPRD_AGENT")

    if [[ -n "$target_window" ]]; then
        cmd+=(--window "$target_window")
    fi

    local full_prompt="${title}
${prompt}"

    if $DRY_RUN; then
        printf '[dry-run] %s --prompt %q\n' "${cmd[*]}" "$full_prompt"
        return 0
    fi

    printf 'Spawning chat [%s] with agent=%s...\n' "$title" "$SHEPRD_AGENT"
    run_sheprd "${cmd[@]}" --prompt "$full_prompt"
}

run_sheprd() {
    # Unset caller pane/workspace env so sheprd targets the explicit --window or frontmost window
    env -u HERDR_WORKSPACE_ID -u HERDR_PANE_ID -u HERDR_TAB_ID -u HC_TERMINAL_ID "$@"
}

build_prompt() {
    local scope="$1"
    local write_ledger="$2"
    local read_ledgers=".agents/nightly-ledger.local.md"
    if [[ "$write_ledger" != "$read_ledgers" ]]; then
        read_ledgers="${read_ledgers} AND ${write_ledger}"
    fi
    local extra_env_rule=""
    if [[ "$MODE" == "split" ]]; then
        extra_env_rule="- Always run just/cargo with CARGO_TARGET_DIR set to this worktree's target/ (e.g. CARGO_TARGET_DIR=\"\$PWD/target\" just test) so parallel tabs never contend on the main Cargo lock."
    fi
    cat <<EOF
Use the kglance-continuous-dev skill in Dual-Subagent Parallel Loop mode for scope: ${scope}.

Cross-Night Anti-Regression Rules (CRITICAL):
- Read ${read_ledgers} (if present) BEFORE cycle 1. Never repeat any approach listed under "Failed / Reverted Approaches", avoid known pitfalls, and build on past fixes.
- Every bug fix MUST include a permanent regression test so the same bug cannot return on future nights.
- Coordinator ONLY (never Subagent 1 or 2 directly, to avoid Workspace "share" conflicts): after each cycle, append fixed bugs (with regression test names), failed/reverted experiments, and new pitfalls to ${write_ledger}.
${extra_env_rule}

Run up to ${MAX_ROUNDS} cycles:
- Subagent 1 (Workspace: "share"): Run kglance-hunt-fix-loop on ${scope} (check clippy/tests, panic paths, parser edge cases, UI >10ms/I/O invariants, and rendering). Fix real defects with TDD and report ledger notes to Coordinator.
- Subagent 2 (Workspace: "share"): Research high-value features/standards/UX improvements on the web/Google for ${scope} (if no prd.json story is queued), implement 1 cohesive feature with kglance-feature-dev + rust-patterns + TDD, and verify.
- Coordinator: Merge both subagent changes cleanly into the workspace and run just fmt-check, just lint, just test after every cycle.

Hard rules from AGENTS.md:
- Never auto-commit.
- Never run cargo clean or raw unbounded cargo test (use just test).
- Run just build at the end of the final cycle.
- Stop early if a full hunt pass finds 0 defects and no high-value feature remains, or if blocked.
EOF
}

list_window_ids() {
    if ! command -v python3 >/dev/null 2>&1; then
        return 0
    fi
    run_sheprd sheprd window list --json 2>/dev/null | python3 -c '
import json, sys
try:
    wins = json.load(sys.stdin)
except Exception:
    sys.exit(0)
for w in wins:
    wid = w.get("id")
    if wid is not None:
        print(wid)
' || true
}

wait_for_worktree_window() {
    local wt_name="$1"
    local before_ids="$2"
    if ! command -v python3 >/dev/null 2>&1; then
        echo "Error: 'python3' is required in split mode to safely resolve the worktree window ID." >&2
        return 1
    fi

    local i win_id=""
    for ((i = 0; i < 15; i++)); do
        win_id="$(run_sheprd sheprd window list --json 2>/dev/null | python3 -c '
import json, sys
needle = sys.argv[1]
before = set(sys.argv[2].split())
try:
    wins = json.load(sys.stdin)
except Exception:
    sys.exit(0)
# 1. Exact/substring match on title containing wt_name
for w in wins:
    if needle in str(w.get("title", "")):
        print(w.get("id", ""))
        sys.exit(0)
# 2. Newly appeared window ID compared to snapshot before sheprd open
for w in wins:
    wid = str(w.get("id", ""))
    if wid and wid not in before:
        print(wid)
        sys.exit(0)
' "$wt_name" "$before_ids" || true)"
        if [[ -n "$win_id" ]]; then
            printf '%s\n' "$win_id"
            return 0
        fi
        sleep 0.4
    done

    echo "Error: Timed out waiting for Sheprd window for worktree '$wt_name'." >&2
    return 1
}

update_cursor() {
    if $advance_cursor && ! $DRY_RUN; then
        mkdir -p "$(dirname "$cursor_file")"
        printf '%s\n' "$next_cursor" >"$cursor_file"
        echo "Updated cursor in .agents/nightly-cursor.local -> ${next_cursor}"
    elif $advance_cursor && $DRY_RUN; then
        echo "[dry-run] Would update .agents/nightly-cursor.local -> ${next_cursor}"
    fi
}

case "$MODE" in
    single)
        expanded_list=()
        for target in "${selected_targets[@]}"; do
            expanded_list+=("$(module_scope "$target")")
        done
        joined_targets="$(IFS=','; echo "${selected_targets[*]}")"
        printf -v joined_scopes '%s; ' "${expanded_list[@]}"
        joined_scopes="${joined_scopes%; }"
        prompt="$(build_prompt "$joined_scopes" ".agents/nightly-ledger.local.md")"
        spawn_chat "Nightly Improve (${joined_targets})" "$prompt" "$WINDOW_ID"
        update_cursor
        ;;
    split)
        date_tag="$(date +%Y%m%d-%H%M%S)"
        spawned_count=0
        on_exit_split() {
            if $advance_cursor && ! $DRY_RUN && ((spawned_count > 0 && spawned_count < ${#selected_targets[@]})); then
                next_cursor=$(((current_cursor + spawned_count) % total_modules))
                update_cursor
            fi
        }
        trap on_exit_split EXIT

        for target in "${selected_targets[@]}"; do
            wt_name="nightly-${target}-${date_tag}"
            wt_path="${repo_root}/.worktrees/${wt_name}"
            if [[ -d "$wt_path" ]]; then
                echo "Error: Worktree '$wt_path' already exists; aborting to avoid dirty reuse." >&2
                exit 1
            fi

            per_target_ledger=".agents/nightly-ledger-${target}.local.md"
            expanded_scope="$(module_scope "$target")"
            prompt="$(build_prompt "$expanded_scope" "$per_target_ledger")"

            if $DRY_RUN; then
                printf '[dry-run] just wt-new %q\n' "$wt_name"
                printf '[dry-run] setup %s/.envrc (CARGO_TARGET_DIR=%s/target)\n' "$wt_path" "$wt_path"
                printf '[dry-run] ln -sfn %q %q\n' "${repo_root}/.agents/skills" "${wt_path}/.agents/skills"
                if [[ -f "$ledger_file" ]]; then
                    printf '[dry-run] ln -sf %q %q\n' "$ledger_file" "${wt_path}/.agents/nightly-ledger.local.md"
                fi
                printf '[dry-run] sheprd open %q\n' "$wt_path"
                spawn_chat "Nightly Improve: ${target} (${wt_name})" "$prompt" ""
            else
                just wt-new "$wt_name"
                # Override .envrc so CARGO_TARGET_DIR is isolated per worktree
                if [[ -L "${wt_path}/.envrc" || -f "${wt_path}/.envrc" ]]; then
                    cp --remove-destination "${repo_root}/.envrc" "${wt_path}/.envrc" 2>/dev/null || true
                fi
                printf '\nexport CARGO_TARGET_DIR=%q\n' "${wt_path}/target" >>"${wt_path}/.envrc"
                if command -v direnv >/dev/null 2>&1; then
                    direnv allow "$wt_path" >/dev/null 2>&1 || true
                fi

                mkdir -p "${wt_path}/.agents"
                ln -sfn "${repo_root}/.agents/skills" "${wt_path}/.agents/skills"
                if [[ -f "$ledger_file" ]]; then
                    ln -sf "$ledger_file" "${wt_path}/.agents/nightly-ledger.local.md"
                fi
                touch "${repo_root}/${per_target_ledger}"
                ln -sf "${repo_root}/${per_target_ledger}" "${wt_path}/${per_target_ledger}"

                before_ids="$(list_window_ids | tr '\n' ' ')"
                run_sheprd sheprd open "$wt_path" >/dev/null
                wt_win_id="$(wait_for_worktree_window "$wt_name" "$before_ids")"
                spawn_chat "Nightly Improve: ${target} (${wt_name})" "$prompt" "$wt_win_id"
                spawned_count=$((spawned_count + 1))
                sleep 1
            fi
        done
        if $DRY_RUN || ((spawned_count == ${#selected_targets[@]})); then
            update_cursor
        fi
        trap - EXIT
        ;;
esac

echo "Done."
