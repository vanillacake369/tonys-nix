#!/usr/bin/env bash
set -euo pipefail

zellij=$1
switcher=$2
notifier=$3

cache_dir=$(
  { "$zellij" setup --check 2>/dev/null || true; } |
    awk '/\[CACHE DIR\]/ && !found {
      sub(/^.*\[CACHE DIR\]:[[:space:]]*/, "")
      sub(/^"/, "")
      sub(/"$/, "")
      print
      found = 1
    }'
)
if [[ -z "$cache_dir" ]]; then
  exit 0
fi

mkdir -p "$cache_dir"
permission_file="$cache_dir/permissions.kdl"
tmp_file=$(mktemp "$cache_dir/.permissions.XXXXXX")
trap 'rm -f "$tmp_file"' EXIT

if [[ -f "$permission_file" ]]; then
  # 환경 변수로 전달해 AWK가 경로 안의 역슬래시를 재해석하지 않게 한다.
  ZELLIJ_SWITCHER_PATH="$switcher" ZELLIJ_NOTIFIER_PATH="$notifier" awk '
    BEGIN {
      switcher = ENVIRON["ZELLIJ_SWITCHER_PATH"]
      notifier = ENVIRON["ZELLIJ_NOTIFIER_PATH"]
    }
    $0 == "\"" switcher "\" {" || $0 == "\"file:" switcher "\" {" ||
    $0 == "\"" notifier "\" {" || $0 == "\"file:" notifier "\" {" { skip = 1; next }
    skip {
      if ($0 ~ /^[[:space:]]*}/) { skip = 0 }
      next
    }
    { print }
  ' "$permission_file" > "$tmp_file"
fi

for prefix in "" "file:"; do
  printf '"%s" {\n' "$prefix$switcher"
  printf '    ChangeApplicationState\n    ReadApplicationState\n    ReadCliPipes\n    RunCommands\n'
  printf '}\n"%s" {\n' "$prefix$notifier"
  printf '    ReadApplicationState\n    RunCommands\n'
  printf '}\n'
done >> "$tmp_file"

mv "$tmp_file" "$permission_file"
