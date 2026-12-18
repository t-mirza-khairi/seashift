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

PR hanya membangun image tanpa push dan tanpa deploy.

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

Data Postgres ada di volume `seashift_pgdata` dan tidak hilang saat image diganti. HTTPS dan backup harian belum diatur di sini.
