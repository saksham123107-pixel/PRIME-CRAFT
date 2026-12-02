#!/usr/bin/env bash
# Turns a failed Gradle log into check-run annotations.
#
#   annotate-gradle-failure.sh <log> <abi>
#
# Why this exists: the job log and the artifact both live on GitHub's blob
# storage, which is not reachable from every environment (and the run page is
# not always to hand). Annotations come from api.github.com, so the parts of
# the log that say what broke are copied into them verbatim.
#
# It looks for, in this order:
#   - Gradle's own "* What went wrong:" block;
#   - rustc diagnostics (error[E0308]: ..., with the --> location and snippet);
#   - Kotlin/Java compiler errors (e: file://..., error: ...);
#   - the AAR metadata lines, which name the compileSdk a dependency demands;
#   - and failing all of those, the last 6 KB of the log.
#
# A single annotation is capped at 64 KB; each part is capped well below that,
# and % is escaped first because the annotation syntax uses it for newlines.
set -euo pipefail

log=${1:?the failed Gradle log}
abi=${2:-app}
[ -f "$log" ] || { echo "::error title=Gradle log missing::no log at $log"; exit 0; }

# cargo colours its output when Gradle asks for it, and the escape codes break
# every pattern below. Work from a plain copy.
plain=$(mktemp)
trap 'rm -f "$plain"' EXIT
sed -E 's/\x1b\[[0-9;]*[A-Za-z]//g; s/\^\[\[[0-9;]*[A-Za-z]//g' "$log" > "$plain"
log=$plain

emit() { # emit <title> <body-from-stdin>
  local title=$1 body
  body=$(head -c 3600 | sed 's/%/%25/g' | sed ':a;N;$!ba;s/\n/%0A/g')
  [ -n "${body// /}" ] || return 0
  echo "::error title=$title::${body}"
}

# 1. Gradle's account of the failure, with its Caused by chain.
awk '/^\* What went wrong:/{f=1} /^\* Try:/{f=0} f' "$log" | head -n 40 | cut -c1-300 \
  | emit "Gradle ($abi): what went wrong" || true

# 2. rustc diagnostics: tolerate indentation, since Gradle may prefix process
#    output. Each error line, then the lines that locate and explain it.
grep -nE '^[[:space:]]*error(\[E[0-9]+\])?: ' "$log" | head -n 10 | cut -d: -f1 \
  | while IFS= read -r n; do
      sed -n "${n},$((n + 7))p" "$log"
      echo
    done | cut -c1-300 | head -c 15000 | emit "Rust ($abi): compile errors" || true

# 3. cargo's own words: exit 101 is not always a compiler error (a build script,
#    a linker, an ndk lookup). Take the region after the last cargo invocation,
#    drop Gradle's stack frames, and keep what is left.
awk '/cargoBuildRelease|cargo.?ndk/{last = NR} END {print last + 0}' "$log" > /dev/null 2>&1 || true
start=$(grep -nE "cargoBuildRelease|cargo.?ndk|Compiling " "$log" | tail -n 1 | cut -d: -f1 || true)
if [ -n "${start:-}" ]; then
  total=$(wc -l < "$log")
  from=$((start - (total > 400 ? 400 : start) + 1))
  [ "$from" -lt 1 ] && from=1
  sed -n "${from},$((start + 120))p" "$log" \
    | grep -vE '^[[:space:]]+at |^> Task |^Caused by: org\.gradle|^[[:space:]]*$|Download |^Note: |^Observed ' \
    | tail -n 40 | cut -c1-300 | head -c 15000 | emit "cargo ($abi): the failing region" || true
fi

# Linker diagnostics must be emitted separately: rustc's preceding link command
# can be thousands of characters and otherwise hide the actual ld.lld message.
grep -E 'ld\.lld: error|undefined symbol|unable to find library|>>> referenced' "$log" \
  | cut -c1-240 | head -n 30 \
  | emit "Linker ($abi): diagnostics" || true

# 4. Kotlin/Java compiler errors.
grep -E '^(e: |[^ ]*\.(kt|java):[0-9]+: (error|warning):)' "$log" | head -n 40 \
  | emit "Kotlin/Java ($abi): compile errors" || true

# 5. Which dependency demands which compileSdk.
grep -E "requires libraries and applications|minCompileSdk|dependency '[^']+' requires" "$log" \
  | sort -u | head -n 20 | emit "AAR metadata ($abi)" || true

# 6. Nothing matched above: the tail, so the annotation is not silently empty.
if ! grep -qE '^(\* What went wrong:|error)' "$log"; then
  tail -c 6000 "$log" | emit "Gradle ($abi): log tail" || true
fi

# Reporting is best-effort: never fail the job because the summary did.
exit 0
