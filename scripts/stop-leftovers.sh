#!/usr/bin/env bash
# Stops what a session left running in a directory: dev servers, browsers, tests, benchmarks.
#
#   scripts/stop-leftovers.sh <dir>...        stop every process working in <dir> or below it
#   scripts/stop-leftovers.sh --list <dir>... only name them
#
# Run it on a worktree or scratch copy when its work is done, before removing it. It spares this
# shell, the programs that started it, and coding agents and shells, which are closed by hand.
set -euo pipefail

list=false
if [[ "${1:-}" == --list ]]; then
  list=true
  shift
fi
[[ $# -gt 0 ]] || { echo "usage: $0 [--list] <dir>..." >&2; exit 2; }

spared=" "
p=$$
while [[ "$p" -gt 1 ]]; do
  spared+="$p "
  p=$(ps -o ppid= -p "$p" | tr -d ' ')
done

found=()
for dir in "$@"; do
  # A directory already deleted can still have processes in it; match its path as given.
  root=$(cd "$dir" 2>/dev/null && pwd -P || echo "$dir")
  [[ "$root" == /*/* ]] || { echo "refusing $dir: give a full path below a folder" >&2; exit 2; }
  while read -r pid; do
    [[ "$spared" == *" $pid "* ]] && continue
    command=$(ps -o command= -p "$pid" || true)
    case "$command" in
      '' | pi-bolt* | */pi-bolt/* | */pi-spawn* | claude* | codex* | -zsh* | -bash* | zsh | bash) continue ;;
    esac
    echo "$pid ${command:0:110}"
    found+=("$pid")
  done < <(lsof -a -d cwd -u "$(id -un)" -Fpn 2>/dev/null |
    awk -v root="$root" '/^p/ { pid = substr($0, 2) }
      /^n/ { at = substr($0, 2); if (at == root || index(at, root "/") == 1) print pid }')
done

if $list || [[ ${#found[@]} -eq 0 ]]; then exit 0; fi
kill "${found[@]}" 2>/dev/null || true
sleep 2
kill -9 "${found[@]}" 2>/dev/null || true
