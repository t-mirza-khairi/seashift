#!/bin/sh
# Pulihkan satu dump ke database seashift. Menimpa data yang ada.
set -eu
[ $# -eq 1 ] || { echo "pakai: scripts/restore.sh backups/seashift-YYYY-MM-DD.dump" >&2; exit 1; }
[ -f "$1" ] || { echo "file tidak ada: $1" >&2; exit 1; }
dump=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."
docker compose stop api
# api dinyalakan lagi walau pg_restore gagal, supaya restore gagal tidak jadi downtime.
trap 'docker compose start api' EXIT
docker compose exec -T db pg_restore -U seashift -d seashift --clean --if-exists --no-owner < "$dump"
echo "restore selesai dari $dump"
