# PRD: Agen reschedule trip bahari (MVP Tech League 2026)

Issue: https://github.com/t-mirza-khairi/seashift/issues/1

## Ringkasan

Seashift adalah agen AI untuk Operator open trip bahari skala kecil–menengah. Saat ada Peringatan Gelombang BMKG atau Maklumat Pelayaran KSOP, agen menyusun Opsi Trip untuk setiap Trip Terdampak beserta Simulasi Kasnya. Owner menyetujui, lalu Peserta memilih lewat Tautan Opsi tanpa login. Seashift **mencatat** uang dan pesan, tetapi **tidak mengeksekusinya**.

Untuk Tech League 2026 (GDGoC IPB), cabang Software Development. Tenggat karya 6 Januari 2027, deploy paling lambat 4 Januari 2027, Final 17 Januari 2027.

Istilah mengikuti `GLOSSARY.md`. Keputusan arsitektur ada di `docs/adr/0001-satu-layanan-rust-tanpa-adk.md` dan `docs/adr/0002-mencatat-bukan-mengeksekusi.md`.

## Pengguna

- **Owner**: menyetujui Kasus dan mengatur Kebijakan Pembatalan.
- **Admin Ops**: mengelola Trip, Peserta, dan Kapal, lalu mengajukan Kasus.
- **Peserta**: tidak punya akun, hanya memakai Tautan Opsi.

## Alur inti

1. **Pemicu** membuka Kasus:
   - polling BMKG `dataweb.bmkg.go.id/maritim/fisp/multi-api/wave-warning.json` **setiap 60 menit**;
   - unggahan Maklumat Pelayaran, dibaca dengan vision lalu **dikonfirmasi pengguna** sebelum menjadi Pemicu;
   - tombol Simulasi Badai, yang memanggil fungsi yang sama dengan polling.
2. Kode menentukan Trip Terdampak dalam 72 jam ke depan: **nilai atas** kategori BMKG dibandingkan dengan batas gelombang Kapal, ditambah penutupan dari Maklumat (per Destinasi atau per jenis Kapal). Sistem tidak pernah menyebut trip "aman".
3. Satu Kasus mencakup satu Pemicu untuk satu Operator dan semua Trip Terdampaknya. Satu Trip hanya boleh berada di satu Kasus aktif.
4. Agen menyusun Opsi Trip per Trip: **tunda / ganti kapal / alih rute / batal**, dengan Simulasi Kas tiga skenario (semua ikut, semua refund, campuran).
5. Draf Kasus diajukan oleh Admin Ops atau langsung oleh Owner. Owner memilih Keputusan Trip di antara Opsi Trip dan boleh mengedit teks pesan. **Nominal terkunci**, karena dihitung dari Kebijakan Pembatalan.
6. Setelah disetujui, pesan per Peserta masuk **Outbox** (dikirim manual lewat `wa.me`). Setiap Peserta mendapat Tautan Opsi.
7. Peserta memilih ikut / voucher / refund sampai Tenggat Jawaban dan boleh mengganti pilihannya selama tenggat belum lewat. Pengingat masuk Outbox 12 jam sebelum tenggat. Peserta yang tidak menjawab mendapat Pilihan Bawaan.
8. Pilihan "refund" langsung membuat Kewajiban Refund tanpa approval kedua. Owner mentransfer di luar sistem lalu menandainya lunas. Voucher hanya dicatat (kode, nilai, masa berlaku).

## Aturan domain

- **Siklus hidup Kasus**: Draf → Diajukan → Disetujui → Menunggu Jawaban → Selesai.
  - Kalau Ditolak (dengan catatan), agen menyusun ulang **sekali**. Kalau ditolak lagi, Kasus menjadi Perlu Penanganan Manual.
- **Pemicu baru saat Kasus masih terbuka**:
  - Kasus belum disetujui: Kasus diperbarui dan agen menyusun ulang.
  - Kasus sudah disetujui: Trip yang sudah ditangani dilewati, kecuali tanggal tundanya ikut terdampak. Dalam hal itu dibuka Kasus baru.
- **Alih rute** hanya ke Rute lain milik Operator yang tidak terdampak. Agen tidak merancang rute.
- **Ganti kapal / tunda** hanya memakai Kapal milik Operator yang kosong pada tanggal tersebut. Homestay dan kapal sewaan tidak masuk.
- **Tanggal pulang Peserta** (opsional): kalau tanggal Trip yang ditunda jatuh setelahnya, Peserta itu hanya ditawari voucher/refund.
- **Kebijakan Pembatalan** (satu per Operator, dengan template bawaan):
  - % refund untuk pembatalan karena cuaca;
  - % nilai voucher (boleh > 100%) dan masa berlakunya;
  - Pilihan Bawaan: tunda/ganti kapal/alih rute → ikut; batal → voucher.
- **Refund dan voucher** dihitung dari **Jumlah Dibayar** Peserta, bukan dari harga paket.
- **Simulasi Kas** memuat:
  - uang tertahan vs. keluar;
  - Biaya Vendor per Trip (bisa ditarik / hangus);
  - biaya tambahan tetap per Rute.

## Agen

- Satu layanan Rust (axum + sqlx + Postgres). Agent loop ditulis sendiri ke `deepseek-flash` lewat endpoint yang kompatibel OpenAI; model ini mendukung tool calling dan vision.
- Riwayat sesi disimpan per Kasus di Postgres, dan harus tahan restart saat menunggu approval.
- **Toolset tetap**: `find_affected_trips`, `find_weather_window`, `check_spare_vessels`, `list_alternative_routes`, `simulate_cash`, `submit_for_approval`, `read_notice`.
- Semua angka dihitung kode. LLM hanya memilih urutan pemanggilan tool dan menulis alasan.
- Semua argumen tool divalidasi. Kalau agen gagal (error berulang, argumen tidak valid, atau lebih dari ~15 langkah), Kasus menjadi Perlu Penanganan Manual dan Owner diberi tahu.
- **Reasoning trace** lewat SSE: setiap pemanggilan tool (nama, argumen ringkas, hasil ringkas) ditambah satu kalimat alasan per langkah. Rantai pikir mentah model tidak ditampilkan.
- **Batas pemakaian**: 20 Kasus per hari per Operator; Simulasi Badai 1 kali per menit per Operator.

## Platform

- Frontend React SPA (Vite), file statisnya disajikan Caddy di layanan `web` yang juga meneruskan `/api` ke server Rust (ADR 0003). Halaman `/opsi/{token}` ringan untuk HP.
- **Auth**: cookie sesi HttpOnly untuk dashboard dan SSE.
- **Onboarding sederhana**:
  - Owner mendaftar dengan email dan kata sandi, yang sekaligus membuat Operator;
  - Admin Ops diundang lewat tautan yang disalin manual;
  - tidak ada reset password lewat email, tidak ada SSO.
- **Multi-tenant**: setiap data terikat ke Operator. Peran hanya Owner dan Admin Ops.
- **Tautan Opsi**: token acak per Peserta per Kasus, berlaku sampai Tenggat Jawaban. Halaman hanya menampilkan nama depan, Keputusan Trip, dan nominal milik Peserta itu.
- **Input data**: form manual dan impor CSV. Kontak Peserta berupa nomor WA.
- **Deploy**: VPS di vpsindonesia dengan Docker Compose. Scheduler memakai `tokio` interval di dalam proses. Backup Postgres harian.
- **Data BMKG**: setiap *snapshot* disimpan. Kalau polling gagal, sistem memakai snapshot terakhir dan menampilkan "data per jam X". Endpoint BMKG tidak resmi dan dilindungi Cloudflare, jadi kami juga meminta akses API resmi lewat cc196@bmkg.go.id.
- **Bahasa**: UI berbahasa Indonesia. Identifier di kode berbahasa Inggris sesuai kolom _Kode_ di `GLOSSARY.md`.

## Demo dan seed

- **Seed**: 2 Operator di Sabang, ditambah dua Operator demo terpisah untuk juri (Sabang dan Kepulauan Seribu) yang di-reset setiap malam.
- **Skenario demo**:
  - Simulasi Badai menaikkan Perairan Sabang Banda Aceh ke "sedang", lalu Maklumat diunggah yang menutup Pulau Rondo untuk kapal open deck;
  - **Trip A** (perahu kecil ke Rubiah) menjadi **ganti kapal**;
  - **Trip B** (diving ke Rondo) menjadi **alih rute** ke Rubiah–Iboih;
  - **Trip C** **batal**, karena tidak ada weather window dan sebagian Peserta tanggal pulangnya mepet.
- Catatan data: seluruh Pulau Weh, termasuk Rondo, berada di satu Perairan BMKG (`P.A.04`). Karena itu di Sabang alih rute hanya bisa dipicu Maklumat.
- **Proposal**: Labuan Bajo dipakai sebagai bukti bahwa masalah ini nasional dan sering terjadi; wawancara operator Sabang menjadi validasi utama.

## Di luar lingkup

- Payment gateway dan WhatsApp Business API (roadmap tier Pro).
- Penukaran voucher.
- Homestay atau kapal cadangan sewaan.
- Pemberhentian feri Balohan–Ulee Lheue sebagai Pemicu.
- Membaca rekap dari chat WA.
- Manajemen peran lanjutan, SSO, dan reset password lewat email.
- Rute karangan agen, dan rekomendasi "aman berlayar".

## Masih terbuka (menunggu wawancara operator Sabang)

- [ ] Apakah KSOP/Syahbandar Sabang pernah menutup sebagian (Destinasi atau jenis Kapal tertentu)? Kalau tidak pernah, **alih rute dikeluarkan dari MVP**.
- [ ] Apakah operator pernah mengganti ke kapal yang lebih besar saat cuaca sedang (validasi opsi ganti kapal)?
- [ ] Angka template Kebijakan Pembatalan: % refund/voucher yang dipakai sekarang, dan apakah Peserta biasanya baru membayar DP.
- [ ] Metrik dampak (klaim "4 jam → 30 menit") berdasarkan angka nyata.

## Uji yang wajib ada

- Simulasi Kas dan penentuan Trip Terdampak diuji dengan unit test.
- Dua krisis bersamaan di Operator yang berbeda.
- Dua Trip terdampak di Operator yang sama.
- Server restart saat Kasus berstatus Diajukan atau Menunggu Jawaban.
- Pemicu baru saat Kasus masih terbuka.

