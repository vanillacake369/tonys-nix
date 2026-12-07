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
    function manage(path) {
      managed["\"" path "\" {"] = managed["\"file:" path "\" {"] = 1
    }
    BEGIN {
      manage(ENVIRON["ZELLIJ_SWITCHER_PATH"])
      manage(ENVIRON["ZELLIJ_NOTIFIER_PATH"])
    }
    $0 in managed { skip = 1 }
    !skip
    /^[[:space:]]*}/ { skip = 0 }
  ' "$permission_file" > "$tmp_file"
fi

write_grant() {
  printf '"%s" {\n' "$1"
  shift
  printf '    %s\n' "$@"
  printf '}\n'
}

for prefix in "" "file:"; do
  write_grant "$prefix$switcher" ChangeApplicationState ReadApplicationState ReadCliPipes RunCommands
  write_grant "$prefix$notifier" ReadApplicationState RunCommands
done >> "$tmp_file"

mv "$tmp_file" "$permission_file"
