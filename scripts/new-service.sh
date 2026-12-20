#!/bin/sh
# Creates services/<name> and contracts/<name>/v1 from templates/service.
# Usage: scripts/new-service.sh <name>
set -eu

name=${1:-}
case $name in
  "" | [!a-z]* | *[!a-z0-9_]*)
    echo "usage: make new-service NAME=<name>  (lower-case letters, digits and underscores, starting with a letter)" >&2
    exit 2
    ;;
esac
if [ -e "services/$name" ] || [ -e "contracts/$name" ]; then
  echo "services/$name or contracts/$name already exists" >&2
  exit 1
fi

pascal=$(printf '%s' "$name" | awk -F_ '{ for (i = 1; i <= NF; i++) printf "%s%s", toupper(substr($i, 1, 1)), substr($i, 2) }')
upper=$(printf '%s' "$name" | tr '[:lower:]' '[:upper:]')

# Each service gets its own port, one above the highest in use, starting at 7101.
highest=$(cat services/*/src/lib.rs 2>/dev/null | sed -n 's/.*DEFAULT_PORT: u16 = \([0-9][0-9]*\);.*/\1/p' | sort -n | tail -1)
port=$(( ${highest:-7100} + 1 ))

template=templates/service
(cd "$template" && find . -type f) | while IFS= read -r file; do
  target=$(printf '%s' "${file#./}" | sed "s/__name__/$name/g")
  mkdir -p "$(dirname "$target")"
  sed -e "s/__Name__/$pascal/g" -e "s/__NAME__/$upper/g" -e "s/__name__/$name/g" -e "s/__port__/$port/g" "$template/$file" > "$target"
done

echo "created services/$name (port $port) and contracts/$name/v1"
echo "next: make dev SERVICE=$name"
