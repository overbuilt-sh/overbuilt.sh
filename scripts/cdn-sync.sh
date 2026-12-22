#!/usr/bin/env bash
# Publishes cdn/ to the overbuilt-cdn R2 bucket, served at https://cdn.overbuilt.sh.
# Paths are kept: cdn/fonts/v1/font.css is https://cdn.overbuilt.sh/fonts/v1/font.css.
#
# Files under a version directory (…/v1/…) never change once published, so
# they're cached for a year; publish changes in a new version directory.
# Everything else is cached for an hour.
#
# Needs R2_ACCESS_KEY_ID and R2_SECRET_ACCESS_KEY (an R2 token for the bucket),
# R2_ENDPOINT and the aws CLI. Files added to tasks are elsewhere (the private
# overbuilt-uploads bucket).
set -euo pipefail

: "${R2_ACCESS_KEY_ID:?set R2_ACCESS_KEY_ID}" "${R2_SECRET_ACCESS_KEY:?set R2_SECRET_ACCESS_KEY}" \
  "${R2_ENDPOINT:?set R2_ENDPOINT, https://<account id>.r2.cloudflarestorage.com}"
endpoint="$R2_ENDPOINT"
bucket="${R2_BUCKET:-overbuilt-cdn}"
root="$(cd "$(dirname "$0")/.." && pwd)/cdn"

content_type() {
  case "$1" in
    *.woff2) echo font/woff2 ;;
    *.woff) echo font/woff ;;
    *.ttf) echo font/ttf ;;
    *.otf) echo font/otf ;;
    *.css) echo "text/css; charset=utf-8" ;;
    *.js) echo "text/javascript; charset=utf-8" ;;
    *.json) echo application/json ;;
    *.svg) echo image/svg+xml ;;
    *.png) echo image/png ;;
    *.jpg | *.jpeg) echo image/jpeg ;;
    *.webp) echo image/webp ;;
    *.ico) echo image/x-icon ;;
    *.txt | *.md) echo "text/plain; charset=utf-8" ;;
    *) echo application/octet-stream ;;
  esac
}

export AWS_ACCESS_KEY_ID="$R2_ACCESS_KEY_ID" AWS_SECRET_ACCESS_KEY="$R2_SECRET_ACCESS_KEY"
unset AWS_SESSION_TOKEN AWS_PROFILE

cd "$root"
find . -type f ! -name .DS_Store | sed 's|^\./||' | sort | while read -r key; do
  case "$key" in
    */v[0-9]*/*) cache="public, max-age=31536000, immutable" ;;
    *) cache="public, max-age=3600" ;;
  esac
  aws s3api put-object --endpoint-url "$endpoint" --region auto --no-cli-pager >/dev/null \
    --bucket "$bucket" --key "$key" --body "$key" \
    --content-type "$(content_type "$key")" --cache-control "$cache"
  echo "https://cdn.overbuilt.sh/$key"
done
