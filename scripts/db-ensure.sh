#!/bin/sh
# Creates a login role and a database of the same name for every service in
# services/, in the local Postgres from compose.yaml. Safe to run repeatedly.
set -eu

for dir in services/*/; do
  [ -f "$dir/Cargo.toml" ] || continue
  name=$(basename "$dir")
  docker compose exec -T postgres psql -U postgres -v ON_ERROR_STOP=1 -q <<SQL
SELECT 'CREATE ROLE "$name" LOGIN PASSWORD ''$name''' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = '$name')\gexec
SELECT 'CREATE DATABASE "$name" OWNER "$name"' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = '$name')\gexec
SQL
done
