#!/usr/bin/env bash
# Scan every skill under $SCAN_PATH with kungfu, annotate findings on the
# files and lines, write a job summary, and fail according to $FAIL_ON.
set -euo pipefail

case "${FAIL_ON:-critical}" in
  critical|warning|never) ;;
  *) echo "::error::fail-on must be critical, warning or never (got '$FAIL_ON')"; exit 1 ;;
esac
command -v jq >/dev/null || { echo "::error::jq is required (it is preinstalled on GitHub-hosted runners)"; exit 1; }

root="${SCAN_PATH:-.}"
root="${root%/}"
[ -e "$root" ] || { echo "::error::path '$root' does not exist"; exit 1; }

# Skill folders: the path itself if it is one, else every folder below it
# that holds a SKILL.md (skipping VCS and build output).
skills=()
if [ -f "$root/SKILL.md" ]; then
  skills=("$root")
else
  while IFS= read -r file; do
    skills+=("$(dirname "$file")")
  done < <(find "$root" -name SKILL.md -type f \
             -not -path '*/.git/*' -not -path '*/node_modules/*' -not -path '*/target/*' 2>/dev/null | sort -u)
fi

report=$(mktemp "$RUNNER_TEMP/kungfu-scan-XXXXXX")  # one per run, so earlier outputs stay valid
echo "[]" > "$report"
total_critical=0
total_warnings=0
worst="none"
rank() { case "$1" in reject) echo 3 ;; review) echo 2 ;; accept) echo 1 ;; *) echo 0 ;; esac; }
failed=0

{
  echo "## kungfu skill scan"
  echo
} >> "$GITHUB_STEP_SUMMARY"

if [ "${#skills[@]}" -eq 0 ]; then
  echo "::notice title=kungfu::No skills (folders with a SKILL.md) found under '$root'."
  echo "No skills found under \`$root\`." >> "$GITHUB_STEP_SUMMARY"
else
  {
    echo "| Skill | Decision | Critical | Warnings |"
    echo "|---|---|---|---|"
  } >> "$GITHUB_STEP_SUMMARY"
fi

for dir in ${skills[@]+"${skills[@]}"}; do
  rel="${dir#./}"
  set +e
  out=$("$KUNGFU" scan "$dir" --json --fail-on never)
  code=$?
  set -e
  if [ $code -ne 0 ] || ! jq -e . >/dev/null 2>&1 <<<"$out"; then
    msg=$(jq -r '.error.message // empty' <<<"$out" 2>/dev/null || true)
    echo "::error title=kungfu::could not scan $rel: ${msg:-exit code $code}"
    echo "| \`$rel\` | error | - | - |" >> "$GITHUB_STEP_SUMMARY"
    failed=1
    continue
  fi

  decision=$(jq -r .decision <<<"$out")
  critical=$(jq -r .counts.critical <<<"$out")
  warnings=$(jq -r .counts.warning <<<"$out")
  total_critical=$((total_critical + critical))
  total_warnings=$((total_warnings + warnings))
  [ "$(rank "$decision")" -gt "$(rank "$worst")" ] && worst="$decision"

  # One annotation per finding, on the file and line (workflow-command escaping)
  jq -r --arg dir "$rel" '
    def esc: gsub("%"; "%25") | gsub("\r"; "%0D") | gsub("\n"; "%0A");
    def prop: esc | gsub(":"; "%3A") | gsub(","; "%2C");
    .issues[]
    | (.rule // "") as $r
    | (if .severity == "Critical" then "error" elif .severity == "Warning" then "warning" else "notice" end) as $level
    | "::\($level) file=\(($dir + "/" + (.file // "SKILL.md")) | prop),line=\(.line // 1),title=\(("kungfu: " + (.rule // .category)) | prop)::\(((.message | ltrimstr($r + ": ")) + (if .recommendation then " | " + .recommendation else "" end)) | esc)"
  ' <<<"$out"

  case "$decision" in
    reject) icon="❌" ;; review) icon="⚠️" ;; *) icon="✅" ;;
  esac
  echo "| \`$rel\` | $icon $decision | $critical | $warnings |" >> "$GITHUB_STEP_SUMMARY"

  jq --argjson r "$out" --arg dir "$rel" '. + [$r + {dir: $dir}]' "$report" > "$report.tmp" && mv "$report.tmp" "$report"

  case "$FAIL_ON" in
    critical) [ "$decision" = reject ] && failed=1 ;;
    warning) [ "$decision" = reject ] || [ "$decision" = review ] && failed=1 ;;
  esac
done

{
  echo "decision=$worst"
  echo "skills=${#skills[@]}"
  echo "critical=$total_critical"
  echo "warnings=$total_warnings"
  echo "report=$report"
} >> "$GITHUB_OUTPUT"

if [ "$failed" -ne 0 ]; then
  echo >> "$GITHUB_STEP_SUMMARY"
  echo "Failed: findings at or above \`fail-on: $FAIL_ON\` (or a skill could not be scanned). The annotations show each finding." >> "$GITHUB_STEP_SUMMARY"
  echo "::error title=kungfu::skills with findings at or above '$FAIL_ON' — see the annotations and job summary"
  exit 1
fi
echo "kungfu: ${#skills[@]} skill(s) scanned, worst decision: $worst"
