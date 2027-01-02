# Kontrak bersama: skema DB, endpoint API, event SSE, daftar tools

Issue: https://github.com/t-mirza-khairi/seashift/issues/5

Status: **revisi 3, menunggu persetujuan keempat role** (revisi 2 sudah disetujui). Versi 1 ada di PR #37; perubahannya dirangkum di §5, dan perubahan revisi 3 di §6. Istilah mengikuti `GLOSSARY.md`. Diagram skema ada di `docs/erd.mmd`.

## 0. Konvensi

- Uang: **integer rupiah** (`bigint`), tidak pakai float, supaya refund dan voucher tidak selisih karena pembulatan.
- Waktu: ISO 8601 dengan zona (`2027-01-10T07:00:00+07:00`); kolom DB `timestamptz`.
- ID: `uuid`.
- Error: `{"error": {"code": "case_not_submittable", "message": "..."}}` dengan status HTTP yang sesuai.
- Setiap tabel bisnis punya `operator_id`, dan setiap query difilter dengan `operator_id` dari sesi. Tabel global hanya `sea_areas`, `weather_snapshots`, dan `weather_warnings`, karena data BMKG sama untuk semua Operator.

## 1. Skema DB

| Tabel | Kolom utama |
|---|---|
| `operators` | id, name, invite_token_hash (nullable), invite_expires_at (nullable), created_at |
| `users` | id, **operator_id**, email (unique), display_name (nullable, 1–80 karakter), password_hash, role (`owner`/`admin_ops`), session_version |
| `sea_areas` *(global)* | code (pk, mis. `P.A.04`), name (persis seperti nama BMKG) |
| `vessels` | id, **operator_id**, name, vessel_type (`open_deck`/…), capacity, max_wave_m |
| `destinations` | id, **operator_id**, name, sea_area_code |
| `routes` | id, **operator_id**, name, destination_ids (`uuid[]`, urutan = urutan kunjungan), extra_cost |
| `trips` | id, **operator_id**, route_id, vessel_id, departure_at, status (`scheduled`/`postponed`/`cancelled`) |
| `vendor_costs` | id, **operator_id**, trip_id, name, amount, refundable (bool) |
| `participants` | id, **operator_id**, trip_id, name, whatsapp, amount_paid, return_date (nullable) |
| `cancellation_policies` | **operator_id** (pk), weather_refund_pct, voucher_value_pct (boleh >100), voucher_valid_days, cancel_default_choice (`voucher`) |
| `weather_snapshots` *(global)* | id, fetched_at, ok (bool), raw (jsonb) |
| `weather_warnings` *(global)* | snapshot_id, sea_area_name, category (`sedang`/`tinggi`/`sangat_tinggi`/`ekstrem`), wave_max_m, valid_from, valid_until |
| `sailing_notices` | id, **operator_id**, file_path, status (`read`/`confirmed`), closed_destination_ids, closed_vessel_types, valid_from, valid_until, confirmed_by |
| `triggers` | id, **operator_id**, kind (`bmkg_warning`/`sailing_notice`/`storm_simulation`), snapshot_id, notice_id, simulated_warnings (jsonb), created_at |
| `cases` | id, **operator_id**, trigger_id, status, rejection_count, rejection_note, response_deadline, submitted_by, approved_by, approved_at, message_template (nullable) |
| `case_previous_triggers` | **operator_id**, case_id, trigger_id; Pemicu Kasus sebelum `cases.trigger_id` |
| `case_trips` | case_id, trip_id, **operator_id**, active (bool), original_vessel_id, original_route_id, affected_reasons (jsonb), decision_option_id (nullable), decided_by, decided_at; **unique index (trip_id) WHERE active** |
| `trip_options` | id, **operator_id**, case_id, trip_id, kind (`postpone`/`swap_vessel`/`reroute`/`cancel`), new_departure_at, new_vessel_id, new_route_id, cash_simulation (jsonb), summary |
| `option_links` | token_hash (pk), **operator_id**, case_id, participant_id, allowed_choices, refund_amount, voucher_amount, voucher_valid_until, default_choice, expires_at, choice (`join`/`voucher`/`refund`, nullable), is_default, chosen_at; **unique (case_id, participant_id)** |
| `refund_obligations` | id, **operator_id**, case_id, participant_id, amount, paid_at, paid_by |
| `vouchers` | id, **operator_id**, case_id, participant_id, code (unique), amount, valid_until |
| `outbox_messages` | id, **operator_id**, case_id, participant_id, kind (`initial`/`reminder`), whatsapp, body, sent_at, sent_by |
| `agent_messages` | id, **operator_id**, case_id, seq, role, content (jsonb), created_at |

Sesi login tidak punya tabel buatan sendiri: dipakai library `tower-sessions` dengan store Postgres, yang membuat tabelnya sendiri. Data sesi berisi `user_id`, `operator_id`, `role`, dan `session_version`. Setiap request mencocokkan versi itu dengan `users.session_version`, yang naik saat kata sandi atau email diganti, sehingga semua sesi lama langsung ditolak.

`cases.status`: `draft`, `submitted`, `approved`, `awaiting_responses`, `done`, `rejected`, `needs_manual_handling`.

Alasan:

- **`case_trips` dengan partial unique index**: DB sendiri yang menjamin satu Trip hanya di satu Kasus aktif, tidak hanya kode.
- **Semua Pemicu Kasus dihitung bersama** (#187): `cases.trigger_id` adalah Pemicu terakhir, yang sebelumnya ada di `case_previous_triggers`. Snapshot BMKG terbaru menggantikan yang lama, Simulasi Badai baru menggantikan simulasi lama di Perairan yang sama, dan semua Maklumat ikut dihitung.
- **View `case_participants`** (#189): Peserta Trip aktif di Kasus, tanpa yang sudah memilih refund atau Voucher di Kasus lain. Dipakai untuk tautan, Simulasi Kas, jumlah Peserta, dan kapasitas.
- **Kapal diperiksa ulang saat approval** (#188): transaksi approval mengunci baris Operator, menerapkan keputusan, lalu memeriksa bentrok, kapasitas, dan dampak Pemicu. Trip dengan Rute dan jam yang sama boleh berbagi Kapal selama total Pesertanya muat. Trip lain di hari WIB yang sama dianggap bentrok karena durasi Trip tidak tersimpan. Pencarian Kapal cadangan tetap hanya menawarkan Kapal yang kosong seharian.
- **Nominal terkunci dan Pilihan Peserta di `option_links`**: satu baris per Peserta per Kasus. Nominal diisi saat approval dan tidak ada endpoint yang mengubahnya; `choice` diisi Peserta sampai tenggat, atau Pilihan Bawaan (`is_default = true`) saat tenggat lewat.
- **Kapal asal, Rute asal, dan alasan terdampak di `case_trips`**: persetujuan menimpa Kapal dan Rute di `trips`, jadi keadaan saat Kasus dibuka dicatat terpisah.
- **Keputusan Trip di `case_trips`**: sudah satu baris per Trip per Kasus, jadi cukup kolom `decision_option_id`.
- **Undangan di `operators`**: satu undangan aktif per Operator; membuat undangan baru menimpa yang lama, dan token dikosongkan setelah dipakai.
- **`routes.destination_ids` sebagai array**: Postgres tidak bisa memasang foreign key pada isi array, jadi kode wajib mengecek setiap Destinasi milik Operator yang sama saat menyimpan Rute.
- **Token disimpan sebagai hash** di `option_links`. Pengecualian: `outbox_messages.body` memuat Tautan Opsi utuh karena pesannya dikirim manual. Jadi kalau DB bocor, tautan yang belum lewat Tenggat Jawaban masih bisa dipakai.
- **`voucher_valid_until` dikunci saat approval** (#25): Tenggat Jawaban ditambah `voucher_valid_days`, jadi masa berlaku tidak bergantung pada kapan Peserta memilih atau kebijakan diubah.
- **Tenggat tanpa tabel atau timer tambahan** (#26): pekerja latar mengecek `cases` tiap menit. Pengingat dibuat 12 jam sebelum tenggat dengan menyalin pesan awal, kecuali tenggatnya kurang dari 12 jam sejak approval. Saat tenggat lewat, Pilihan Bawaan dan status `done` disimpan dalam satu transaksi. Trip yang sudah pindah ke Kasus baru (`active = false`) dilewati.
- **`agent_messages`** menyimpan riwayat sesi agen supaya tahan restart (ADR 0001). Pesan `role = tool` juga menyimpan `args_summary`, `result_summary`, dan `reason` di `content`, jadi trace SSE diputar ulang dari tabel ini tanpa tabel terpisah.
- **`weather_warnings.sea_area_name`, bukan kode**: respons peringatan BMKG hanya berisi nama Perairan, tanpa kode. Peringatan disimpan dengan nama aslinya tanpa FK, lalu dicocokkan lewat `sea_areas.name`, jadi nama di seed wajib disalin persis dari respons BMKG. Setiap polling dicatat di `weather_snapshots`, termasuk yang gagal (`ok = false`), dan `valid_from`/`valid_until` disimpan dalam UTC (BMKG memakai WIB/WITA/WIT).
- **Batas pemakaian tanpa tabel tambahan**: hitung `cases.created_at` hari ini (maks 20) dan `triggers` jenis `storm_simulation` di menit terakhir.

## 2. Endpoint API

Satu-satunya sumber kebenaran untuk endpoint adalah `docs/openapi.yml`. Semua di bawah `/api` memakai cookie sesi HttpOnly, kecuali `auth/*` dan `opsi/*`.

## 3. Event SSE reasoning trace

```
event: step
id: 7
data: {"case_id":"…","seq":7,"tool":"check_spare_vessels","args_summary":"Trip A, 10 Jan, butuh batas ≥ 2,5 m","result_summary":"1 Kapal kosong: KM Weh Jaya (3,0 m)","reason":"Kapal Trip A open deck, jadi saya mencari kapal lebih besar yang kosong.","at":"…"}

event: status
data: {"case_id":"…","status":"draft"}
```

- `step`: satu per pemanggilan tool. Berisi nama tool, ringkasan argumen, ringkasan hasil, dan satu kalimat alasan. Rantai pikir mentah tidak dikirim.
- `status`: setiap perubahan status Kasus, termasuk `needs_manual_handling` (dengan field `"reason"`).
- `id` = `seq`. Saat reconnect, browser mengirim `Last-Event-ID`, lalu server memutar ulang pesan `role = tool` di `agent_messages` dengan `seq` yang lebih besar.

## 4. Tools agen

Semua angka dihitung kode. Semua query dibatasi `operator_id` Kasus; agen tidak bisa menyebut Operator lain.

| Tool | Input | Output |
|---|---|---|
| `find_affected_trips` | `{"horizon_hours":72}` | `{"trips":[{"trip_id","departure_at","vessel_id","reason":"wave"\|"notice_destination"\|"notice_vessel_type","reasons":["wave","notice_destination"],"wave_max_m":2.5,"vessel_max_wave_m":1.5,"participant_count":12}]}` (`participant_count` dipakai sebagai `min_capacity`; minimal 1) |
| `find_weather_window` | `{"trip_id","search_days":7}` | `{"windows":[{"date":"2027-01-12","wave_max_m":1.25}]}` (hanya tanggal saat Kapal Trip kosong dan muat semua Peserta; `[]` kalau tidak ada) |
| `check_spare_vessels` | `{"date":"2027-01-10","min_wave_m":2.5,"min_capacity":12}` | `{"vessels":[{"vessel_id","name","max_wave_m":3.0,"capacity":20}]}` |
| `list_alternative_routes` | `{"trip_id"}` | `{"routes":[{"route_id","name":"Rubiah–Iboih","extra_cost":150000}]}` (hanya Rute yang tidak terdampak) |
| `simulate_cash` | `{"trip_id","option":{"kind":"postpone","new_departure_at":"…"}}` | `{"all_join":{"held":…,"out":…,"vendor_lost":…},"all_refund":{…},"mixed":{…},"per_participant":[{"participant_id","allowed_choices","refund_amount","voucher_amount"}]}` |
| `submit_for_approval` | `{"options":[{"trip_id","kind","new_departure_at?","new_vessel_id?","new_route_id?","summary"}]}` | `{"case_status":"draft","option_ids":[…]}` |
| `read_notice` | `{"notice_id"}` | `{"closed_destination_ids":[…],"closed_vessel_types":[…],"valid_from","valid_until","confidence":"low"\|"high"}` |

Argumen tidak valid menghasilkan hasil tool `{"error":"…"}`. Error berulang atau lebih dari ~15 langkah membuat Kasus menjadi `needs_manual_handling`. Panggilan LLM yang gagal dicoba lagi setelah 2 detik, lalu 5 detik; kegagalan ketiga berturut-turut juga menghentikan agen. Kasus itu bisa disusun ulang lewat `POST /cases/{id}/redraft`.

## 5. Perubahan dari versi 1

Keputusan versi 1 tetap: uang integer rupiah, nominal terkunci di `option_links`, `approved` langsung ke `awaiting_responses`, dan `submit_for_approval` tetap tool.

Yang berubah, 28 tabel menjadi 22:

| Dihapus | Pindah ke |
|---|---|
| `trip_decisions` | `case_trips.decision_option_id`, `decided_by`, `decided_at` |
| `participant_choices` | `option_links.choice`, `is_default`, `chosen_at` |
| `route_destinations` | `routes.destination_ids` |
| `agent_trace_events` | `agent_messages` (pesan `role = tool`) |
| `sessions` | tabel milik library `tower-sessions` |
| `invitations` | `operators.invite_token_hash`, `invite_expires_at` |

Endpoint tidak lagi ditulis di dokumen ini, hanya di `docs/openapi.yml`. Akibatnya: sebagian contoh JSON dari versi 1 belum ada sebagai `example` di `openapi.yml`; tambahkan bila frontend membutuhkannya.

- [x] Role 1
- [x] Role 2
- [x] Role 3
- [x] Role 4

## 6. Perubahan revisi 3 (issue #16)

Respons peringatan BMKG (`dataweb.bmkg.go.id/maritim/fisp/multi-api/wave-warning.json`, sebelumnya `maritim.bmkg.go.id/api/data/warnings`) menyimpan nama Perairan di field `id` (field `code` masih bisa `null`) dan waktunya ditulis tanpa offset dengan zona terpisah (`WIB`/`WITA`/`WIT`).

| Bagian | Revisi 2 | Revisi 3 |
|---|---|---|
| `weather_warnings` | `sea_area_code` (FK ke `sea_areas`) | `sea_area_name` tanpa FK, dicocokkan lewat `sea_areas.name` |
| `sea_areas.name` | bebas | wajib persis sama dengan nama di respons BMKG (berlaku untuk seed #9/#35) |
| `GET /weather/latest` | `warnings[].sea_area_code` | `warnings[].sea_area_name` |
| `weather_warnings.valid_from`/`valid_until` | tidak diatur | disimpan dalam UTC |

Yang tidak berubah: `destinations.sea_area_code` dan `POST /storm-simulations` tetap memakai kode (`P.A.04`); #18 mencari nama Perairannya lewat `sea_areas`.

`wave_max_m` adalah nilai atas kategori gelombang BMKG:

| `category` | Rentang BMKG | `wave_max_m` |
|---|---|---|
| `sedang` | 1,25–2,5 m | 2,5 |
| `tinggi` | 2,5–4 m | 4,0 |
| `sangat_tinggi` | 4–6 m | 6,0 |
| `ekstrem` | 6–9 m | 9,0 |

Respons dengan kategori lain ditolak seluruhnya dan dicatat sebagai snapshot gagal (`ok = false`); sistem memakai snapshot valid terakhir. Kategori di atas `ekstrem` belum ada di respons peringatan; kalau BMKG menambahkannya, kategori dan nilainya ditambah di sini dulu.

- [ ] Role 1
- [ ] Role 2
- [ ] Role 3
- [ ] Role 4

## 7. Hasil Kasus (issue #161 dan #162)

Status: **draf dari Role 2**, menunggu persetujuan Role 4 yang menulis query #161.

Endpoint baru `GET /cases/{id}/outcome`; bentuk lengkapnya ada di skema `CaseOutcome` di `docs/openapi.yml`. Endpoint hanya membaca data: agen, approval, dan skema DB tidak berubah.

| Field | Sumber | Catatan |
|---|---|---|
| `answers.join`, `voucher`, `refund` | `option_links.choice` | Dihitung per Peserta |
| `answers.pending` | `option_links.choice IS NULL` | Lebih dari 0 berarti `provisional = true` |
| `answers.defaulted` | `option_links.is_default` | Bagian dari tiga jumlah di atas, bukan tambahan |
| `money.simulated_mixed_out` | `cash_simulation.mixed.out` Opsi Trip yang dipilih | Dijumlah untuk semua Trip aktif di Kasus |
| `money.actual_out` | `refund_obligations.amount` + `cash_simulation.all_join.out` | Biaya tambahan Rute hanya untuk Trip yang punya minimal satu Peserta ikut |
| `refund.total`, `refund.paid` | `refund_obligations.amount`, `paid_at` | `paid` hanya yang sudah ditandai lunas |
| `voucher_total` | `vouchers.amount` | Ditampilkan terpisah, tidak dijumlahkan ke uang keluar |
| `opened_at`, `approved_at` | `cases.created_at`, `cases.approved_at` | Frontend menghitung durasinya |

| Kondisi | Jawaban |
|---|---|
| Kasus tidak ada atau milik Operator lain | 404 `not_found` |
| Kasus belum disetujui | 409 `not_approved`, bukan hasil berisi nol |

Trip yang sudah pindah ke Kasus lain (`case_trips.active = false`) tidak ikut dihitung. Selisih uang nyata terhadap perkiraan campuran dihitung di frontend dan tidak disebut sebagai penghematan.

- [ ] Role 1
- [x] Role 2
- [ ] Role 3
- [ ] Role 4
