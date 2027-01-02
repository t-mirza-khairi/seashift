#!/bin/sh
# Dump harian Postgres, simpan 14 hari, lalu ping healthchecks.io kalau HC_BACKUP_URL diisi.
set -eu
umask 077
cd "$(dirname "$0")/.."
mkdir -p backups
chmod 700 backups
f="backups/seashift-$(date +%F).dump"
trap 'rm -f "$f.tmp"' EXIT
# Tulis ke .tmp dulu agar dump yang gagal di tengah tidak dianggap backup sah.
docker compose exec -T db pg_dump -U seashift -Fc seashift > "$f.tmp"
chmod 600 "$f.tmp"
mv "$f.tmp" "$f"
find backups -name 'seashift-*.dump' -mtime +14 -delete
if [ -n "${HC_BACKUP_URL:-}" ]; then curl -fsS -m 10 --retry 3 "$HC_BACKUP_URL" > /dev/null; fi
echo "backup: $f"
