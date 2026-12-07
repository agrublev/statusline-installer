#!/bin/bash
# Claude Code status line.
# Layout: context | cost | model | email | FAST | effort | cwd | repo | branch
# Repo and branch are omitted entirely outside a git repository.

# jq emits numbers with a dot; this shell runs under a comma-decimal locale,
# where printf %f then rejects "8.4" and silently yields 0. Force C numerics
# for the conversions below. Not LC_ALL, which would also affect path text.
export LC_NUMERIC=C

input=$(cat)

# One jq call, one field per line. Newline-delimited (not @tsv) on purpose:
# with IFS=$'\t', bash `read` collapses runs of tab because tab is IFS
# whitespace, so a single empty field silently shifts every later field left.
fields=()
while IFS= read -r line; do fields+=("$line"); done < <(
  printf '%s' "$input" | jq -r '
    [
      (.context_window.used_percentage // "" | tostring),
      (.cost.total_cost_usd // "" | tostring),
      (.model.display_name // ""),
      (if   .effort.level      then .effort.level
       elif .thinking.enabled == true  then "on"
       elif .thinking.enabled == false then "off"
       else "" end),
      (.workspace.current_dir // .cwd // ""),
      (.workspace.repo | if . then ((.owner // "") + "/" + (.name // "")) else "" end),
      (if .fast_mode == true then "1" else "" end)
    ] | .[]
  ' 2>/dev/null
)

used_pct="${fields[0]}"
cost="${fields[1]}"
model="${fields[2]:-Claude}"
effort="${fields[3]}"
raw_cwd="${fields[4]}"
repo="${fields[5]}"
fast="${fields[6]}"

# Account email: not in the statusline JSON; read from the Claude config.
email=""
cfg="${CLAUDE_CONFIG_DIR:-$HOME}/.claude.json"
[ -f "$cfg" ] && email=$(jq -r '.oauthAccount.emailAddress // empty' "$cfg" 2>/dev/null)

# Abbreviate home for display.
disp_cwd="$raw_cwd"
case "$disp_cwd" in
  "$HOME") disp_cwd="~" ;;
  "$HOME"/*) disp_cwd="~${disp_cwd#"$HOME"}" ;;
esac

# Single lock-free git call, guarded on the directory still existing.
# Silent outside a repo, on detached HEAD, or if cwd was deleted.
branch=""
if [ -n "$raw_cwd" ] && [ -d "$raw_cwd" ]; then
  branch=$(git -C "$raw_cwd" --no-optional-locks symbolic-ref --short -q HEAD 2>/dev/null)
fi

C_CTX=$'\033[2;32m'
C_COST=$'\033[2;31m'
C_MODEL=$'\033[2;36m'
C_EFFORT=$'\033[2;35m'
C_FAST=$'\033[1;93m'
C_EMAIL=$'\033[2;37m'
C_DIR=$'\033[2;34m'
C_REPO=$'\033[2;90m'
C_BRANCH=$'\033[2;33m'
RESET=$'\033[0m'
C_SEP=$'\033[31m'
SEP=" ${C_SEP}❯${RESET} "

# Collect only non-empty segments, so an absent field leaves no separator
# or placeholder behind.
parts=()

case "$used_pct" in
  ''|*[!0-9.]*) ;;
  *) parts+=("${C_CTX}Ctx $(printf '%.0f' "$used_pct" 2>/dev/null)%${RESET}") ;;
esac

case "$cost" in
  ''|*[!0-9.]*) ;;
  *) parts+=("${C_COST}\$$(printf '%.2f' "$cost" 2>/dev/null)${RESET}") ;;
esac

parts+=("${C_MODEL}${model}${RESET}")
[ -n "$email" ] && parts+=("${C_EMAIL}${email}${RESET}")
[ -n "$fast" ] && parts+=("${C_FAST}⚡FAST${RESET}")
[ -n "$effort" ] && parts+=("${C_EFFORT}Effort: ${effort}${RESET}")
[ -n "$disp_cwd" ] && parts+=("${C_DIR}${disp_cwd}${RESET}")
[ -n "$repo" ] && parts+=("${C_REPO}${repo}${RESET}")
[ -n "$branch" ] && parts+=("${C_BRANCH}${branch}${RESET}")

line=""
for p in "${parts[@]}"; do
  if [ -z "$line" ]; then line="$p"; else line="${line}${SEP}${p}"; fi
done

# %s not %b: the colour vars hold literal ESC bytes already, and %b would
# expand backslash sequences inside a path or branch name.
printf '%s' "$line"
