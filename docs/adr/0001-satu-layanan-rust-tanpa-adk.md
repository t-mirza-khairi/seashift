# Satu layanan Rust, agent loop ditulis sendiri (tanpa Google ADK)

Ringkasan awal menyarankan Google ADK (Python). Kami memilih satu layanan Rust (axum + sqlx + Postgres) karena kekuatan tim ada di Rust. Agent loop *tool calling* ditulis sendiri ke API DeepSeek yang kompatibel OpenAI, dan riwayat sesi tiap Kasus disimpan di Postgres supaya tahan restart. Satu bahasa dan satu deploy memudahkan *code ownership* saat sesi tanya jawab Final. Akibatnya, ringkasan, kompaksi riwayat, dan validasi argumen tool menjadi tanggung jawab kode kami sendiri.
