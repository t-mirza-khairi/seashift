# Menjalankan dan deploy

## Lokal

```bash
docker compose up --build
```

Ada tiga container:

- `web` (Caddy): menyajikan SPA dan meneruskan `/api` serta `/health` ke `api`. Hanya container ini yang dibuka ke luar.
- `api` (Rust): hanya melayani JSON.
- `db` (Postgres).

App di http://localhost:8080, health di http://localhost:8080/health.

Untuk pengembangan tanpa membangun image:

```bash
docker compose up -d db   # port 5432 bentrok? pakai DB_PORT=5434
cp .env.example .env   # lalu export isinya, atau pakai direnv
(cd api && cargo run)  # server Rust di :8080
cd web && npm run dev  # Vite di :5173, /api diteruskan ke :8080
```

Tes integrasi butuh Postgres (`#[sqlx::test]` membuat database baru per tes):

```bash
cd api && DATABASE_URL=postgres://seashift:seashift@localhost:5432/seashift cargo test
```

## VPS (vpsindonesia)

Image dibangun di GitHub Actions, bukan di VPS dan bukan di laptop: VPS amd64, laptop arm64. Setiap push ke `main` yang lolos tes, CI menjalankan tiga langkah:

1. build dua image, `ghcr.io/t-mirza-khairi/seashift-api` dan `ghcr.io/t-mirza-khairi/seashift-web`, lalu push dengan tag `latest` dan SHA commit;
2. SSH ke VPS;
3. di VPS: `git pull`, `docker compose pull api web`, `docker compose up -d --remove-orphans`.

PR dan branch selain `main` hanya menjalankan CI (tes server dan build web), tanpa build image dan tanpa deploy.

### Sekali saja: siapkan VPS

Di VPS yang sudah terpasang Docker, sebagai user yang dipakai deploy:

```bash
git clone https://github.com/t-mirza-khairi/seashift.git ~/seashift && cd ~/seashift
printf 'POSTGRES_PASSWORD=%s\nAPP_PORT=8081\n' "$(openssl rand -hex 16)" > .env
```

Buat kunci SSH khusus deploy di laptop, lalu pasang kunci publiknya di VPS:

```bash
ssh-keygen -t ed25519 -N '' -f ~/.ssh/seashift_deploy
ssh-copy-id -i ~/.ssh/seashift_deploy.pub USER@HOST
```

### Sekali saja: secrets GitHub

Isi di repo, Settings → Secrets and variables → Actions:

| Secret | Isi |
| --- | --- |
| `VPS_HOST` | IP atau domain VPS |
| `VPS_USER` | user SSH di VPS |
| `VPS_SSH_KEY` | isi `~/.ssh/seashift_deploy` (kunci privat) |
| `VPS_KNOWN_HOSTS` | keluaran `ssh-keyscan HOST`, dicocokkan dengan fingerprint dari panel vpsindonesia |

Token GHCR tidak perlu dibuat. CI memakai `GITHUB_TOKEN` yang hanya berlaku selama job, lalu langsung logout di VPS.

### Rilis

Merge ke `main`. Pantau job `deploy` di tab Actions, lalu cek:

```bash
curl -f http://HOST/health
```

Deploy manual tanpa CI (darurat), di VPS: `cd ~/seashift && git pull && docker compose pull api web && docker compose up -d --remove-orphans`. Kalau image di GHCR privat, jalankan `docker login ghcr.io` dulu dengan token `read:packages`.

Data Postgres ada di volume `seashift_pgdata` dan tidak hilang saat image diganti. HTTPS belum diatur di sini.

### Backup harian

`scripts/backup.sh` membuat `backups/seashift-YYYY-MM-DD.dump` (format `pg_dump -Fc`) dan menghapus dump yang lebih tua dari 14 hari. Backup tinggal di disk VPS yang sama, jadi tidak melindungi dari VPS yang hilang; sesekali salin ke laptop:

```bash
scp USER@HOST:seashift/backups/seashift-*.dump .
```

Pulihkan satu dump (menimpa data, `api` dihentikan sebentar):

```bash
scripts/restore.sh backups/seashift-2026-12-19.dump
```

Restore sudah dicoba di Docker lokal dengan compose yang sama: dump dari database berisi data, data dihapus, lalu `restore.sh` mengembalikannya.

### Monitoring

Pemberitahuan memakai [healthchecks.io](https://healthchecks.io) (gratis) sebagai *dead-man switch*: tiap check menunggu ping, dan kalau ping tidak datang tepat waktu, healthchecks.io mengirim email (atau Telegram, atur di sana). VPS mati total juga tertangkap, karena ping berhenti.

Buat tiga check di healthchecks.io:

| Check | Period | Grace | Yang mengirim ping |
| --- | --- | --- | --- |
| `seashift-app` | 5 menit | 10 menit | cron VPS, hanya kalau `/health` menjawab 200 |
| `seashift-backup` | 1 hari | 2 jam | `scripts/backup.sh` setelah dump berhasil |
| `seashift-bmkg` | 60 menit | 30 menit | polling BMKG setelah tiap polling sukses |

Di VPS, `crontab -e`, isi URL ping dari masing-masing check:

```cron
*/5 * * * * curl -fsS -m 10 http://localhost:8081/health >/dev/null && curl -fsS -m 10 --retry 3 https://hc-ping.com/UUID-APP >/dev/null
0 19 * * * HC_BACKUP_URL=https://hc-ping.com/UUID-BACKUP ~/seashift/scripts/backup.sh >> ~/seashift-backup.log 2>&1
```

Port `8081` mengikuti `APP_PORT` di `.env`. `0 19` UTC sama dengan 02.00 WIB. Kode polling BMKG belum ada; saat dibuat, ia membaca env `HC_BMKG_URL` dan melakukan GET ke URL itu setelah tiap polling sukses. Teruskan `HC_BMKG_URL` dari `.env` ke service `api` di `docker-compose.yml` pada PR yang sama.
