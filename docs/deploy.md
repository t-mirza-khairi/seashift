# Menjalankan dan deploy

## Lokal

```bash
docker compose up --build
```

Ada tiga container:

- `web` (Caddy): menyajikan SPA dan meneruskan `/api` serta `/health` ke `api`. Hanya container ini yang dibuka ke luar.
- `api` (Rust): hanya melayani JSON.
- `db` (Postgres).
- `garage` (object storage S3-compatible): menyimpan foto/PDF Maklumat Pelayaran. Setup sekali: lihat [Garage](#garage-berkas-maklumat-pelayaran).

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
printf 'POSTGRES_PASSWORD=%s\nAPP_PORT=8081\nAPP_URL=http://HOST:8081\n' "$(openssl rand -hex 16)" > .env
```

`APP_URL` adalah alamat yang dibuka pengguna di browser; ganti `HOST` dengan IP atau domain VPS. Tanpa itu, tautan undangan Admin Ops mengarah ke `localhost`.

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

Port `8081` mengikuti `APP_PORT` di `.env`. `0 19` UTC sama dengan 02.00 WIB. Polling BMKG (`api/src/triggers.rs`) membaca env `HC_BMKG_URL` (diteruskan di `docker-compose.yml`) dan melakukan GET ke URL itu setelah tiap polling sukses.

## Data seed dan Operator demo

Kode ada di `api/src/seed.rs`. Isi `DEMO_PASSWORD` dan `SEED_PASSWORD` di `.env` (minimal 8 karakter, jangan sama).

| Operator | Akun Owner | Akun Admin Ops | Kata sandi |
| --- | --- | --- | --- |
| Demo Sabang Trip | `owner@demo.seashift.test` | `ops@demo.seashift.test` | `DEMO_PASSWORD` |
| Demo Seribu Trip | `owner@demo-seribu.seashift.test` | `ops@demo-seribu.seashift.test` | `DEMO_PASSWORD` |
| Pulau Weh Bahari | `owner@wehbahari.seashift.test` | `ops@wehbahari.seashift.test` | `SEED_PASSWORD` |
| Rondo Selam Sabang | `owner@rondoselam.seashift.test` | `ops@rondoselam.seashift.test` | `SEED_PASSWORD` |

**Kedua Operator demo** dibuat otomatis saat `api` berjalan dengan `DEMO_PASSWORD` terisi, lalu di-reset setiap pukul 03.00 WIB. Reset yang terlewat karena server mati dijalankan saat server hidup lagi. Akun dan sesi login tetap ada; kata sandi baru berlaku setelah reset malam berikutnya. Tombol "Ulangi demo" di bar demo me-reset Demo Sabang Trip kapan saja, paling cepat 60 detik setelah reset sebelumnya.

**Isi ulang keempatnya sekarang juga.** Perintah ini membuang semua perubahan di keempat Operator seed, tetapi tidak menyentuh Operator lain:

```bash
docker compose run --rm api /usr/local/bin/seashift seed   # atau di api/: cargo run -- seed
```

Tombol login demo selalu masuk ke Demo Sabang Trip. Untuk Demo Seribu Trip, masuk dengan email dan kata sandi.

Urutan demo Sabang:

1. Simulasi Badai kategori "sedang" di Perairan Sabang Banda Aceh membuka Kasus berisi Trip A dan Trip C.
2. Owner menyetujui: Trip A ganti kapal ke KM Weh Jaya, Trip C batal.
3. Maklumat yang menutup Pulau Rondo untuk kapal open deck membuka Kasus kedua berisi Trip B, yang dialihkan ke Rubiah–Iboih.

Urutan demo Kepulauan Seribu:

1. Simulasi Badai kategori "sedang" di Perairan Kep. Seribu Bagian Utara membuka Kasus berisi Trip Pulau Harapan dan Pulau Pramuka. Trip Pulau Pari dan Pulau Tidung di bagian selatan tidak terdampak.
2. Opsi yang tersedia: Trip Harapan alih rute ke Pulau Pari atau Tidung karena tidak ada Kapal cadangan, Trip Pramuka ganti kapal ke KM Seribu Jaya.

## Garage: berkas Maklumat Pelayaran

Foto dan PDF Maklumat Pelayaran yang diunggah Operator disimpan di Garage dengan key `notices/<operator_id>/<id>.<ext>`. Key itu akan dicatat di `sailing_notices.file_path` setelah tabelnya dibuat di #28. Saat ini belum ada endpoint unggah yang memakai klien ini. Kode klien ada di `api/src/storage.rs`. Tes memakai `object_store::memory::InMemory`, jadi tidak butuh container Garage.

### Sekali saja: layout, bucket, dan key

Berlaku di laptop maupun VPS. Di VPS, isi dulu `GARAGE_RPC_SECRET` di `.env` (`openssl rand -hex 32`) sebelum `garage` pertama kali dijalankan. Nilai dari `.env.example` hanya untuk lokal.

```bash
docker compose up -d garage
alias garage='docker compose exec garage /garage'
garage status                                   # salin ID node
garage layout assign -z dc1 -c 10G <ID_NODE>
garage layout apply --version 1
garage bucket create seashift-notices
```

Lalu buat key untuk `api`. Di **laptop**, daftarkan kredensial dummy dari `.env.example`. Dengan begitu `.env` hasil `cp .env.example .env` langsung cocok:

```bash
set -a; . ./.env; set +a
garage key import --yes -n seashift-api "$GARAGE_ACCESS_KEY_ID" "$GARAGE_SECRET_ACCESS_KEY"
garage bucket allow --read --write seashift-notices --key seashift-api
```

Di **VPS**, jangan pakai kredensial dummy. Buat key baru:

```bash
garage key create seashift-api                  # catat Key ID dan Secret key
garage bucket allow --read --write seashift-notices --key seashift-api
```

Isi `GARAGE_ACCESS_KEY_ID` dan `GARAGE_SECRET_ACCESS_KEY` di `.env` VPS dengan Key ID dan Secret key tadi, lalu `docker compose up -d api`. Secret key hanya tampil sekali. Kalau hilang, buat key baru dan beri izin bucket lagi.

Untuk `cargo run` di laptop, `.env.example` sudah mengarah ke `http://localhost:3900`. Port berbeda bisa diatur lewat `GARAGE_PORT`.

### Backup Garage

Data ada di volume `seashift_garage_meta` dan `seashift_garage_data`. `scripts/backup.sh` hanya membackup Postgres, jadi Garage dibackup terpisah. Hentikan `garage` sebentar agar metadata konsisten:

```bash
docker compose stop garage
docker run --rm -v seashift_garage_meta:/meta:ro -v seashift_garage_data:/data:ro -v "$PWD/backups:/b" alpine \
  tar czf /b/garage-$(date +%F).tgz /meta /data
docker compose start garage
```

Pulihkan dengan langkah kebalikannya. Hentikan `garage`, ekstrak arsip ke kedua volume, lalu jalankan lagi:

```bash
docker compose stop garage
docker run --rm -v seashift_garage_meta:/meta -v seashift_garage_data:/data -v "$PWD/backups:/b" alpine \
  sh -c 'rm -rf /meta/* /data/* && tar xzf /b/garage-YYYY-MM-DD.tgz -C /'
docker compose start garage
```

Backup dan restore Garage belum dicoba langsung.
