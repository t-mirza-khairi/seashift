# Menjalankan dan deploy

## Lokal

```bash
docker compose up --build
```

App di http://localhost:8080, health di http://localhost:8080/health.

Untuk pengembangan tanpa membangun image app:

```bash
docker compose up -d db   # port 5432 bentrok? pakai DB_PORT=5434
cp .env.example .env   # lalu export isinya, atau pakai direnv
cargo run              # server Rust di :8080
cd web && npm run dev  # Vite di :5173, /api diteruskan ke :8080
```

Tes integrasi butuh Postgres (`#[sqlx::test]` membuat database baru per tes):

```bash
DATABASE_URL=postgres://seashift:seashift@localhost:5432/seashift cargo test
```

## VPS (vpsindonesia)

Sekali saja, di VPS yang sudah terpasang Docker:

```bash
git clone https://github.com/t-mirza-khairi/seashift.git && cd seashift
printf 'POSTGRES_PASSWORD=%s\nAPP_PORT=80\n' "$(openssl rand -hex 16)" > .env
docker compose up -d --build
curl -f http://localhost/health
```

Setiap rilis:

```bash
cd seashift && git pull && docker compose up -d --build
```

Data Postgres ada di volume `seashift_pgdata` dan tidak hilang saat `up --build`. HTTPS dan backup harian belum diatur di sini.
