#!/usr/bin/env bash
# Stub cast/forge. Checks the resume path:
# a matching resolve is not scheduled again;
# an existing pending row is not scheduled again;
# a row still waiting does not exit 0;
# the warden's code is compared with forge's build before initGuardian;
# the guardian slot is taken by the warden's acceptance and read back.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SCRIPT="${ROOT}/script/deploy.sh"
FROM=0x1111111111111111111111111111111111111111
ATLAS=0x2222222222222222222222222222222222222222
WARDEN=0x3333333333333333333333333333333333333333
ADDR=0x4444444444444444444444444444444444444444
DATA=0x0000000000000000000000004444444444444444444444444444444444444444
ZERO=0x0000000000000000000000000000000000000000000000000000000000000000

fail() {
  echo "deploy_resume_test: $*" >&2
  exit 1
}

setup() {
  work="$(mktemp -d)"
  mkdir -p "${work}/home/.foundry/bin" "${work}/out"
  cat >"${work}/home/.foundry/bin/cast" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"${CAST_LOG}"
sig=""
for a in "$@"; do
  case "$a" in
    *'('*) sig="$a"; break ;;
  esac
done
case "$1" in
  chain-id) echo 745 ;;
  block-number) echo 100 ;;
  format-bytes32-string)
    python3 -c 'import sys; s=sys.argv[1].encode(); print("0x"+s.hex().ljust(64,"0"))' "$2"
    ;;
  parse-bytes32-string)
    python3 -c 'import sys; h=sys.argv[1][2:]; b=bytes.fromhex(h); print(b.split(b"\x00",1)[0].decode())' "$2"
    ;;
  code)
    if [[ -n "${CAST_NO_CODE:-}" && "$2" == "${CAST_NO_CODE}" ]]; then
      echo 0x
    elif [[ "$2" == "${FORGE_WARDEN}" ]]; then
      echo "${CAST_WARDEN_CODE:-${GOOD_CODE}}"
    else
      echo 0x6000
    fi
    ;;
  call)
    case "$sig" in
      guardianEpoch*) echo "${CAST_EPOCH:-2}" ;;
      guardian*)
        if grep -q 'acceptAtlasGuardian' "${CAST_LOG}"; then echo "${CAST_WARDEN_AFTER:-${CAST_WARDEN}}"; else echo "${CAST_WARDEN}"; fi
        ;;
      chainId*)
        if [[ "$2" == "${FORGE_WARDEN}" || "$2" == "${ATLAS_WARDEN:-}" ]]; then
          echo "${CAST_WARDEN_CHAIN:-745}"
        else
          echo "${CAST_ATLAS_CHAIN:-745}"
        fi
        ;;
      atlas*) echo "${CAST_WARDEN_ATLAS:-${FORGE_ATLAS}}" ;;
      scheduler*) echo "${CAST_WARDEN_SCHEDULER:-${ATLAS_SCHEDULER}}" ;;
      expiryBlocks*) echo "${CAST_EXPIRY:-${ATLAS_WARDEN_EXPIRY:-1296000}}" ;;
      delayBlocks*) echo "${CAST_DELAY:-${ATLAS_WARDEN_DELAY}}" ;;
      timelockBlocks*) echo "${CAST_TIMELOCK:-${ATLAS_TIMELOCK_BLOCKS}}" ;;
      deployer*) echo "${ATLAS_FROM}" ;;
      resolve*)
        if grep -q 'scheduleService' "${CAST_LOG}"; then
          echo "${CAST_RESOLVE_AFTER}"
        else
          echo "${CAST_RESOLVE_BEFORE}"
        fi
        ;;
      pendingServiceEpoch*) echo "${CAST_SVC_EPOCH:-2}" ;;
      pending\(*) echo "${CAST_ATLAS_PENDING:-[0, \"0x0000000000000000000000000000000000000000\", 0, 0]}" ;;
      pendingService*)
        if grep -q 'scheduleService' "${CAST_LOG}"; then
          echo "${CAST_PENDING_AFTER}"
        else
          echo "${CAST_PENDING_BEFORE}"
        fi
        ;;
      *) echo "cast stub: unknown call ${sig}" >&2; exit 1 ;;
    esac
    ;;
  send)
    case "$sig" in
      scheduleService*)
        if [[ "${CAST_SCHEDULE_RC:-0}" != 0 ]]; then exit "${CAST_SCHEDULE_RC}"; fi
        ;;
      executeService*)
        if [[ "${CAST_EXECUTE_RC:-0}" != 0 ]]; then exit "${CAST_EXECUTE_RC}"; fi
        ;;
      initGuardian*) ;;
      acceptAtlasGuardian*) ;;
      *) echo "cast stub: unknown send ${sig}" >&2; exit 1 ;;
    esac
    ;;
  *) echo "cast stub: unknown $1" >&2; exit 1 ;;
esac
EOF
  cat >"${work}/home/.foundry/bin/forge" <<'EOF'
#!/usr/bin/env bash
if [[ "$1" == build ]]; then exit 0; fi
printf '%s\n' "$*" >>"${FORGE_LOG}"
n="$(wc -l <"${FORGE_LOG}" | tr -d ' ')"
if [[ "$n" == 1 ]]; then
  echo "{\"deployedTo\":\"${FORGE_ATLAS}\"}"
else
  echo "{\"deployedTo\":\"${FORGE_WARDEN}\"}"
fi
EOF
  chmod +x "${work}/home/.foundry/bin/cast" "${work}/home/.foundry/bin/forge"
  export HOME="${work}/home"
  export CAST_LOG="${work}/cast.log"
  export FORGE_LOG="${work}/forge.log"
  export CAST_WARDEN="$WARDEN"
  export FORGE_ATLAS="$ATLAS"
  export FORGE_WARDEN="$WARDEN"
  # Forge's EvmWarden build: one immutable slot at byte 2 (32 bytes), masked.
  # GOOD_CODE is that code as deployed, with the slot filled in.
  export GOOD_CODE="0x6000$(printf '11%.0s' $(seq 1 32))5b"
  export ATLAS_WARDEN_ARTIFACT="${work}/EvmWarden.json"
  printf '{"deployedBytecode":{"object":"0x6000%s5b","immutableReferences":{"7":[{"start":2,"length":32}]}}}\n' \
    "$(printf '00%.0s' $(seq 1 32))" >"$ATLAS_WARDEN_ARTIFACT"
  unset CAST_WARDEN_AFTER CAST_ATLAS_PENDING CAST_WARDEN_CODE CAST_NO_CODE CAST_EXPIRY CAST_EPOCH CAST_SVC_EPOCH ATLAS_WARDEN ATLAS_WARDEN_EXPIRY || true
  export CAST_SCHEDULE_RC=0
  export CAST_EXECUTE_RC=0
  : >"$CAST_LOG"
  : >"$FORGE_LOG"
}

common_env() {
  export ATLAS_UNLOCKED=1
  export ATLAS_FROM="$FROM"
  export ATLAS_RPC_URL=http://127.0.0.1:1
  export ATLAS_SCHEDULER="$FROM"
  export ATLAS_CHAIN_ID=745
  export ATLAS_EXPORT="${work}/out/cache.json"
  export ATLAS_MANIFEST="${work}/manifest.json"
  unset ATLAS_ADDRESS || true
}

run_deploy() {
  set +e
  HOME="$HOME" bash "$SCRIPT" >"${work}/out/stdout" 2>"${work}/out/stderr"
  rc=$?
  set -e
}

assert_no_schedule() {
  if grep -q 'scheduleService' "$CAST_LOG"; then
    fail "$1 scheduled a row"
  fi
}

assert_scheduled_once() {
  n="$(grep -c 'scheduleService' "$CAST_LOG" || true)"
  [[ "$n" == 1 ]] || fail "$1 scheduleService count ${n}"
}

# Resume, resolve already matches. Must not send scheduleService. Exit 0.
setup
common_env
export ATLAS_ADDRESS="$ATLAS"
export ATLAS_WARDEN_DELAY=10
export ATLAS_TIMELOCK_BLOCKS=10
export CAST_RESOLVE_BEFORE="[1, \"${DATA}\"]"
export CAST_RESOLVE_AFTER="$CAST_RESOLVE_BEFORE"
export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
export CAST_SCHEDULE_RC=1
printf '%s\n' "{\"services\":[{\"name\":\"example-service\",\"kind\":1,\"address\":\"${ADDR}\"}]}" >"$ATLAS_MANIFEST"
run_deploy
[[ "$rc" == 0 ]] || fail "match resume exit ${rc}: $(cat "${work}/out/stderr")"
assert_no_schedule "match resume"
jq -e '.services | length == 1 and .[0].name == "example-service"' "$ATLAS_EXPORT" >/dev/null \
  || fail "match resume cache: $(cat "$ATLAS_EXPORT")"
echo "ok match resume"

# Resume, same locator already pending and too early. Must not schedule. Exit 1.
setup
common_env
export ATLAS_ADDRESS="$ATLAS"
export ATLAS_WARDEN_DELAY=10
export ATLAS_TIMELOCK_BLOCKS=10
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="$CAST_RESOLVE_BEFORE"
export CAST_PENDING_BEFORE="[true, 1, \"${DATA}\", 1000]"
export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
export CAST_SCHEDULE_RC=1
printf '%s\n' "{\"services\":[{\"name\":\"example-service\",\"kind\":1,\"address\":\"${ADDR}\"}]}" >"$ATLAS_MANIFEST"
run_deploy
[[ "$rc" == 1 ]] || fail "pending resume exit ${rc}"
assert_no_schedule "pending resume"
jq -e '.services | length == 0' "$ATLAS_EXPORT" >/dev/null \
  || fail "pending resume cache listed a row that has not landed"
echo "ok pending resume"

# First deploy, delay not elapsed. schedule once, do not exit 0.
setup
common_env
export ATLAS_WARDEN_DELAY=10
export ATLAS_TIMELOCK_BLOCKS=10
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="$CAST_RESOLVE_BEFORE"
export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
export CAST_PENDING_AFTER="[true, 1, \"${DATA}\", 1000]"
export CAST_EXECUTE_RC=1
printf '%s\n' "{\"services\":[{\"name\":\"example-service\",\"kind\":1,\"address\":\"${ADDR}\"}]}" >"$ATLAS_MANIFEST"
run_deploy
[[ "$rc" == 1 ]] || fail "fresh delay exit ${rc}"
assert_scheduled_once "fresh delay"
if grep -q 'executeService' "$CAST_LOG"; then
  fail "fresh delay sent executeService before the delay"
fi
jq -e '.services | length == 0' "$ATLAS_EXPORT" >/dev/null \
  || fail "fresh delay cache listed a row that has not landed"
echo "ok fresh delay"

# Delay 0 executes inside scheduleService. One schedule, cache records the row.
setup
common_env
export ATLAS_WARDEN_DELAY=0
export ATLAS_TIMELOCK_BLOCKS=1
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="[1, \"${DATA}\"]"
export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
printf '%s\n' "{\"services\":[{\"name\":\"example-service\",\"kind\":1,\"address\":\"${ADDR}\"}]}" >"$ATLAS_MANIFEST"
run_deploy
[[ "$rc" == 0 ]] || fail "delay 0 exit ${rc}: $(cat "${work}/out/stderr")"
assert_scheduled_once "delay 0"
if grep -q 'executeService' "$CAST_LOG"; then
  fail "delay 0 sent a second executeService"
fi
jq -e '.services | length == 1' "$ATLAS_EXPORT" >/dev/null || fail "delay 0 cache"
echo "ok delay 0"

manifest_one() {
  printf '%s\n' "{\"services\":[{\"name\":\"$1\",\"kind\":1,\"address\":\"${ADDR}\"}]}" >"$ATLAS_MANIFEST"
}

# A wrong ATLAS_WARDEN on resume: no code, another directory, another chain,
# another scheduler, delay or expiry, or code that is not forge's build (a
# lookalike whose getters answer right, or one of another length). Nothing is
# sent.
for mismatch in CAST_NO_CODE="$WARDEN" CAST_WARDEN_ATLAS=0x9999999999999999999999999999999999999999 \
  CAST_WARDEN_CHAIN=1 CAST_WARDEN_SCHEDULER=0x5555555555555555555555555555555555555555 CAST_DELAY=3 \
  CAST_EXPIRY=7 CAST_WARDEN_CODE=LOOKALIKE CAST_WARDEN_CODE=SHORT; do
  setup
  common_env
  export ATLAS_ADDRESS="$ATLAS"
  export ATLAS_WARDEN="$WARDEN"
  export ATLAS_WARDEN_DELAY=10
  export ATLAS_TIMELOCK_BLOCKS=10
  export CAST_WARDEN=0x0000000000000000000000000000000000000000
  export CAST_WARDEN_AFTER="$WARDEN"
  export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
  export CAST_RESOLVE_AFTER="$CAST_RESOLVE_BEFORE"
  export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
  export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
  export "$mismatch"
  # Same length and same immutable slot as forge's build, one opcode different.
  if [[ "${CAST_WARDEN_CODE:-}" == LOOKALIKE ]]; then export CAST_WARDEN_CODE="${GOOD_CODE%5b}5c"; fi
  if [[ "${CAST_WARDEN_CODE:-}" == SHORT ]]; then export CAST_WARDEN_CODE="${GOOD_CODE%5b}"; fi
  manifest_one example-service
  run_deploy
  [[ "$rc" == 1 ]] || fail "warden ${mismatch} exit ${rc}"
  if [[ -n "${CAST_WARDEN_CODE:-}" ]]; then
    grep -q "not forge's EvmWarden build" "${work}/out/stderr" || fail "warden ${mismatch}: code check did not fire: $(cat "${work}/out/stderr")"
  fi
  grep -q 'initGuardian not sent' "${work}/out/stderr" || fail "warden ${mismatch}: $(cat "${work}/out/stderr")"
  if grep -q 'initGuardian' "$CAST_LOG"; then fail "warden ${mismatch} sent initGuardian"; fi
  assert_no_schedule "warden ${mismatch}"
  [[ ! -f "$ATLAS_EXPORT" ]] || fail "warden ${mismatch} wrote a cache"
  unset CAST_NO_CODE CAST_WARDEN_ATLAS CAST_WARDEN_CHAIN CAST_WARDEN_SCHEDULER CAST_DELAY CAST_EXPIRY CAST_WARDEN_CODE ATLAS_WARDEN
done
echo "ok wrong ATLAS_WARDEN refused before initGuardian"

# The code differs from forge's build only inside the immutable slot: accepted.
# (GOOD_CODE fills the slot with 0x11 bytes; the build has zeros there.)
setup
common_env
export ATLAS_ADDRESS="$ATLAS"
export ATLAS_WARDEN="$WARDEN"
export ATLAS_WARDEN_DELAY=0
export ATLAS_TIMELOCK_BLOCKS=1
export CAST_WARDEN=0x0000000000000000000000000000000000000000
export CAST_WARDEN_AFTER="$WARDEN"
export CAST_WARDEN_CODE="0x6000$(printf '22%.0s' $(seq 1 32))5b"
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="[1, \"${DATA}\"]"
export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
manifest_one example-service
run_deploy
[[ "$rc" == 0 ]] || fail "other immutables exit ${rc}: $(cat "${work}/out/stderr")"
unset ATLAS_WARDEN CAST_WARDEN_CODE
echo "ok code compare masks the immutables"

# Resume where initGuardian never landed, no ATLAS_WARDEN: refuse, send nothing, keep the cache.
setup
common_env
export ATLAS_ADDRESS="$ATLAS"
export ATLAS_WARDEN_DELAY=10
export ATLAS_TIMELOCK_BLOCKS=10
export CAST_WARDEN=0x0000000000000000000000000000000000000000
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="$CAST_RESOLVE_BEFORE"
export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
manifest_one example-service
printf '%s\n' '{"sentinel":true}' >"$ATLAS_EXPORT"
run_deploy
[[ "$rc" == 1 ]] || fail "zero guardian resume exit ${rc}"
grep -q 'ATLAS_WARDEN' "${work}/out/stderr" || fail "zero guardian resume did not name ATLAS_WARDEN"
assert_no_schedule "zero guardian resume"
if grep -q 'initGuardian' "$CAST_LOG"; then fail "zero guardian resume sent initGuardian without ATLAS_WARDEN"; fi
jq -e '.sentinel == true' "$ATLAS_EXPORT" >/dev/null || fail "zero guardian resume overwrote the cache"
echo "ok zero guardian refuses"

# Same, with ATLAS_WARDEN and the deployer signing: initGuardian is sent, then the run completes.
setup
common_env
export ATLAS_ADDRESS="$ATLAS"
export ATLAS_WARDEN="$WARDEN"
export ATLAS_WARDEN_DELAY=0
export ATLAS_TIMELOCK_BLOCKS=1
export CAST_WARDEN=0x0000000000000000000000000000000000000000
export CAST_WARDEN_AFTER="$WARDEN"
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="[1, \"${DATA}\"]"
export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
manifest_one example-service
run_deploy
[[ "$rc" == 0 ]] || fail "finish initGuardian exit ${rc}: $(cat "${work}/out/stderr")"
grep -q 'initGuardian' "$CAST_LOG" || fail "initGuardian was not sent"
grep -q 'acceptAtlasGuardian' "$CAST_LOG" || fail "the warden's acceptance was not sent"
[[ "$(grep -n 'initGuardian' "$CAST_LOG" | head -1 | cut -d: -f1)" -lt "$(grep -n 'acceptAtlasGuardian' "$CAST_LOG" | head -1 | cut -d: -f1)" ]] \
  || fail "acceptance was sent before initGuardian"
jq -e --arg w "$WARDEN" '.warden == $w and (.services | length == 1)' "$ATLAS_EXPORT" >/dev/null \
  || fail "finish initGuardian cache: $(cat "$ATLAS_EXPORT")"
unset ATLAS_WARDEN
echo "ok finish initGuardian"

# initGuardian landed on an earlier run and the warden has not accepted: send
# only the acceptance.
setup
common_env
export ATLAS_ADDRESS="$ATLAS"
export ATLAS_WARDEN="$WARDEN"
export ATLAS_WARDEN_DELAY=0
export ATLAS_TIMELOCK_BLOCKS=1
export CAST_WARDEN=0x0000000000000000000000000000000000000000
export CAST_WARDEN_AFTER="$WARDEN"
export CAST_ATLAS_PENDING="[1, \"${WARDEN}\", 0, 99]"
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="[1, \"${DATA}\"]"
export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
manifest_one example-service
run_deploy
[[ "$rc" == 0 ]] || fail "accept only exit ${rc}: $(cat "${work}/out/stderr")"
if grep -q 'initGuardian' "$CAST_LOG"; then fail "accept only sent initGuardian again"; fi
grep -q 'acceptAtlasGuardian' "$CAST_LOG" || fail "accept only did not accept"
unset ATLAS_WARDEN CAST_ATLAS_PENDING
echo "ok accept only"

# The acceptance is sent and the directory still has no guardian: abort before
# any row is scheduled or cached.
setup
common_env
export ATLAS_ADDRESS="$ATLAS"
export ATLAS_WARDEN="$WARDEN"
export ATLAS_WARDEN_DELAY=0
export ATLAS_TIMELOCK_BLOCKS=1
export CAST_WARDEN=0x0000000000000000000000000000000000000000
export CAST_WARDEN_AFTER=0x0000000000000000000000000000000000000000
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="$CAST_RESOLVE_BEFORE"
export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
manifest_one example-service
run_deploy
[[ "$rc" == 1 ]] || fail "guardian read-back exit ${rc}"
grep -q 'after acceptAtlasGuardian' "${work}/out/stderr" || fail "guardian read-back: $(cat "${work}/out/stderr")"
assert_no_schedule "guardian read-back"
[[ ! -f "$ATLAS_EXPORT" ]] || fail "guardian read-back wrote a cache"
unset ATLAS_WARDEN
echo "ok guardian read back after acceptance"

# Fresh deploy: the warden is built with the expiry, then init, then accept.
setup
common_env
export ATLAS_WARDEN_DELAY=0
export ATLAS_TIMELOCK_BLOCKS=1
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="[1, \"${DATA}\"]"
export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
manifest_one example-service
run_deploy
[[ "$rc" == 0 ]] || fail "fresh deploy exit ${rc}: $(cat "${work}/out/stderr")"
grep -q -- '--constructor-args 745 .* 0x1111111111111111111111111111111111111111 0 1296000$' "$FORGE_LOG" \
  || fail "warden constructor did not get the default expiry: $(cat "$FORGE_LOG")"
[[ "$(grep -n 'initGuardian' "$CAST_LOG" | head -1 | cut -d: -f1)" -lt "$(grep -n 'acceptAtlasGuardian' "$CAST_LOG" | head -1 | cut -d: -f1)" ]] \
  || fail "fresh deploy: acceptance not after initGuardian"
echo "ok fresh deploy passes the expiry and accepts"

# ATLAS_WARDEN_EXPIRY is validated before anything is deployed.
for bad in 0 abc 3888001; do
  setup
  common_env
  export ATLAS_WARDEN_DELAY=10
  export ATLAS_TIMELOCK_BLOCKS=10
  export ATLAS_WARDEN_EXPIRY="$bad"
  manifest_one example-service
  run_deploy
  [[ "$rc" == 1 ]] || fail "expiry '${bad}' exit ${rc}"
  [[ ! -s "$FORGE_LOG" ]] || fail "expiry '${bad}' deployed contracts"
  unset ATLAS_WARDEN_EXPIRY
done
echo "ok expiry validated"

# A pending row whose window has closed is scheduled again, not executed.
setup
common_env
export ATLAS_ADDRESS="$ATLAS"
export ATLAS_WARDEN_DELAY=10
export ATLAS_TIMELOCK_BLOCKS=10
export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
export CAST_RESOLVE_AFTER="$CAST_RESOLVE_BEFORE"
export CAST_PENDING_BEFORE="[true, 1, \"${DATA}\", 10, 50]"
export CAST_PENDING_AFTER="[true, 1, \"${DATA}\", 1000, 2000]"
manifest_one example-service
run_deploy
[[ "$rc" == 1 ]] || fail "expired pending exit ${rc}"
assert_scheduled_once "expired pending"
if grep -q 'executeService' "$CAST_LOG"; then fail "expired pending sent executeService"; fi
echo "ok expired pending is rescheduled"

# A pending row from an earlier guardian epoch can never execute: scheduled
# again, not waited on or executed, and a different locator is replaced rather
# than reported as a mismatch.
for pend_data in "$DATA" "0x0000000000000000000000005555555555555555555555555555555555555555"; do
  setup
  common_env
  export ATLAS_ADDRESS="$ATLAS"
  export ATLAS_WARDEN_DELAY=10
  export ATLAS_TIMELOCK_BLOCKS=10
  export CAST_EPOCH=2
  export CAST_SVC_EPOCH=1
  export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
  export CAST_RESOLVE_AFTER="$CAST_RESOLVE_BEFORE"
  export CAST_PENDING_BEFORE="[true, 1, \"${pend_data}\", 10, 5000]"
  export CAST_PENDING_AFTER="[true, 1, \"${DATA}\", 1000, 2000]"
  manifest_one example-service
  run_deploy
  [[ "$rc" == 1 ]] || fail "stale pending exit ${rc}: $(cat "${work}/out/stderr")"
  assert_scheduled_once "stale pending"
  if grep -q 'executeService' "$CAST_LOG"; then fail "stale pending sent executeService"; fi
  if grep -q 'does not match the manifest' "${work}/out/stderr"; then fail "stale pending reported a mismatch"; fi
done
echo "ok stale-epoch pending is rescheduled"

# A directory on another chain, or paired with another scheduler, delay or timelock, is not cached or scheduled.
for mismatch in CAST_ATLAS_CHAIN=1 CAST_DELAY=3 CAST_TIMELOCK=3 CAST_WARDEN_ATLAS=0x9999999999999999999999999999999999999999; do
  setup
  common_env
  export ATLAS_ADDRESS="$ATLAS"
  export ATLAS_WARDEN_DELAY=10
  export ATLAS_TIMELOCK_BLOCKS=10
  export CAST_RESOLVE_BEFORE="[0, \"${ZERO}\"]"
  export CAST_RESOLVE_AFTER="$CAST_RESOLVE_BEFORE"
  export CAST_PENDING_BEFORE="[false, 0, \"${ZERO}\", 0]"
  export CAST_PENDING_AFTER="$CAST_PENDING_BEFORE"
  export "$mismatch"
  manifest_one example-service
  run_deploy
  [[ "$rc" == 1 ]] || fail "${mismatch} exit ${rc}"
  assert_no_schedule "$mismatch"
  [[ ! -f "$ATLAS_EXPORT" ]] || fail "${mismatch} wrote a cache"
  unset CAST_ATLAS_CHAIN CAST_DELAY CAST_TIMELOCK CAST_WARDEN_ATLAS
done
echo "ok pairing mismatches refused"

# Bad and duplicate names are refused before anything is deployed.
for bad in "-abc" "--help" "a b" "Abc" "caf$(printf '\303\251')" "$(printf 'x%.0s' $(seq 1 33))"; do
  setup
  common_env
  export ATLAS_WARDEN_DELAY=10
  export ATLAS_TIMELOCK_BLOCKS=10
  manifest_one "$bad"
  run_deploy
  [[ "$rc" == 1 ]] || fail "name '${bad}' exit ${rc}"
  [[ ! -s "$FORGE_LOG" ]] || fail "name '${bad}' deployed contracts"
done
setup
common_env
export ATLAS_WARDEN_DELAY=10
export ATLAS_TIMELOCK_BLOCKS=10
printf '%s\n' "{\"services\":[{\"name\":\"example-service\",\"kind\":1,\"address\":\"${ADDR}\"},{\"name\":\"example-service\",\"kind\":1,\"address\":\"${ADDR}\"}]}" >"$ATLAS_MANIFEST"
run_deploy
[[ "$rc" == 1 ]] || fail "duplicate names exit ${rc}"
[[ ! -s "$FORGE_LOG" ]] || fail "duplicate names deployed contracts"
echo "ok names"

# README must describe the non-zero wait and the skip.
readme="${ROOT}/README.md"
grep -q 'exits 1' "$readme" || fail "README does not say a waiting row exits 1"
grep -q 'not scheduled again' "$readme" || fail "README does not say a matching row is not scheduled again"
echo "ok readme"

echo "deploy_resume_test: ok"
