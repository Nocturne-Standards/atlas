#!/usr/bin/env bash
# Leak checks the public-ci workflow runs on every pull request.
#   1. no absolute local path (/Users/<name>, /home/<name>) in a tracked text file;
#   2. no private key block, cloud access key or long credential-looking assignment;
#   3. no AI co-author trailer or "Generated with" footer in the commit messages of the change.
# Secrets in history are gitleaks' job (the workflow runs it). Usage: scripts/check-public-ci.sh [<base-ref>]
set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1
fail=0
self="scripts/check-public-ci.sh"

# /home/runner is the hosted runners' home, not a machine path.
hits="$(git grep -nIP '/(Users|home)/(?!runner(?![A-Za-z0-9_-]))[a-zA-Z]' -- . ":!$self" ':!Cargo.lock' ':!*.lock' || true)"
if [[ -n "$hits" ]]; then echo "BLOCKED: absolute local path"; printf '%s\n' "$hits"; fail=1; fi

hits="$(git grep -nIP -e '-----BEGIN [A-Z ]*PRIVATE KEY-----' -e 'AKIA[0-9A-Z]{16}' \
  -e '(PASSWORD|PWD|SECRET|API_KEY) *= *(['\''"][^'\''".][^'\''"]{7,})' -- . ":!$self" || true)"
if [[ -n "$hits" ]]; then echo "BLOCKED: credential pattern"; printf '%s\n' "$hits"; fail=1; fi

base="${1:-}"
if [[ -n "$base" ]] && git rev-parse -q --verify "$base" >/dev/null; then
  msgs="$(git log --format=%B "$base..HEAD")"
  hits="$(printf '%s\n' "$msgs" | grep -vE '^[[:space:]]*#' | grep -iE \
    -e '^[[:space:]]*co-authored-by:.*(claude|anthropic|copilot|openai|chatgpt|codex|gemini|cursor|antigravity)' \
    -e '^[[:space:]]*co-authored-by:.*@([[:alnum:].-]+\.)?anthropic\.com' \
    -e 'generated with.*claude' || true)"
  if [[ -n "$hits" ]]; then echo "BLOCKED: AI attribution in a commit message"; printf '%s\n' "$hits"; fail=1; fi
fi
[[ "$fail" -eq 0 ]] && echo "ok: check-public-ci"
exit "$fail"
