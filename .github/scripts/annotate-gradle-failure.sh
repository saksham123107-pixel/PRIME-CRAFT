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

emit() { # emit <title> <body-from-stdin>
  local title=$1 body
  body=$(head -c 20000 | sed 's/%/%25/g' | sed ':a;N;$!ba;s/\n/%0A/g')
  [ -n "${body// /}" ] || return 0
  echo "::error title=$title::${body}"
}

# 1. Gradle's account of the failure, with its Caused by chain.
awk '/^\* What went wrong:/{f=1} /^\* Try:/{f=0} f' "$log" | head -n 40 \
  | emit "Gradle ($abi): what went wrong" || true

# 2. rustc diagnostics: each error line, then the line that locates it and the
#    snippet under it, stopping at the next Gradle section.
awk '
  /^error(\[E[0-9]+\])?:/ { printing = 1; n = 0 }
  printing {
    if ($0 ~ /^(FAILURE:|\* What went wrong|> |e: )/) { printing = 0; next }
    if (n < 8) { print; n++ } else { printing = 0 }
  }' "$log" | head -c 15000 | emit "Rust ($abi): compile errors" || true

# 3. Kotlin/Java compiler errors.
grep -E '^(e: |[^ ]*\.(kt|java):[0-9]+: (error|warning):)' "$log" | head -n 40 \
  | emit "Kotlin/Java ($abi): compile errors" || true

# 4. Which dependency demands which compileSdk.
grep -E "requires libraries and applications|minCompileSdk|dependency '[^']+' requires" "$log" \
  | sort -u | head -n 20 | emit "AAR metadata ($abi)" || true

# 5. Nothing matched above: the tail, so the annotation is not silently empty.
if ! grep -qE '^(\* What went wrong:|error)' "$log"; then
  tail -c 6000 "$log" | emit "Gradle ($abi): log tail" || true
fi

# Reporting is best-effort: never fail the job because the summary did.
exit 0
