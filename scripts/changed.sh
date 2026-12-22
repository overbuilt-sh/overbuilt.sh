#!/usr/bin/env bash
# Says which parts of the repository changed since a commit, so CI and deploys
# can skip the rest: scripts/changed.sh <base>, or no base for everything.
#
# Prints lines for $GITHUB_OUTPUT: api=true|false, cdn=true|false, and
# web=["sso",…], the apps to build. A file this doesn't know counts as a change
# to everything, so a new directory is never skipped by mistake.
set -euo pipefail

api=false cdn=false sso=false tasks=false www=false
web() { sso=true tasks=true www=true; }
everything() { api=true cdn=true; web; }

base="${1:-}"
if [ -z "$base" ] || ! git cat-file -e "$base^{commit}" 2>/dev/null; then
  everything
else
  files="$(git diff --name-only --no-renames "$base" HEAD)"
  while IFS= read -r file; do
    case "$file" in
      "" | *.md | docs/* | LICENSE) ;;
      services/* | crates/* | templates/* | Cargo.toml | Cargo.lock | Dockerfile | .dockerignore) api=true ;;
      apps/sso/*) sso=true ;;
      apps/tasks/*) tasks=true ;;
      apps/www/*) www=true ;;
      packages/*) web ;;
      cdn/* | scripts/cdn-sync.sh) cdn=true ;;
      *) everything ;; # contracts, lockfiles, workflows and anything new
    esac
  done <<<"$files"
fi

apps=""
for app in sso tasks www; do
  if [ "${!app}" = true ]; then apps="$apps${apps:+,}\"$app\""; fi
done
echo "api=$api"
echo "cdn=$cdn"
echo "web=[$apps]"
