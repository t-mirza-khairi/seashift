# Kontrak bersama: skema DB, endpoint API, event SSE, daftar tools

Issue: https://github.com/t-mirza-khairi/seashift/issues/5

Status: **disetujui keempat role**. Istilah mengikuti `GLOSSARY.md`. Diagram skema ada di `docs/erd.mmd`.

## 0. Konvensi

- Uang: **integer rupiah** (`bigint`), tidak pakai float, supaya refund dan voucher tidak selisih karena pembulatan.
- Waktu: ISO 8601 dengan zona (`2027-01-10T07:00:00+07:00`); kolom DB `timestamptz`.
- ID: `uuid`.
- Error: `{"error": {"code": "case_not_submittable", "message": "..."}}` dengan status HTTP yang sesuai.
- Setiap tabel bisnis punya `operator_id`, dan setiap query difilter dengan `operator_id` dari sesi. Tabel global hanya `sea_areas`, `weather_snapshots`, dan `weather_warnings`, karena data BMKG sama untuk semua Operator.

## 1. Skema DB

| Tabel | Kolom utama |
|---|---|
| `operators` | id, name, created_at |
| `users` | id, **operator_id**, email (unique), password_hash, role (`owner`/`admin_ops`) |
| `sessions` | token_hash (pk), user_id, **operator_id**, expires_at |
| `invitations` | id, **operator_id**, token_hash, created_by, expires_at, used_at |
| `sea_areas` *(global)* | code (pk, mis. `P.A.04`), name |
| `vessels` | id, **operator_id**, name, vessel_type (`open_deck`/…), capacity, max_wave_m |
| `destinations` | id, **operator_id**, name, sea_area_code |
| `routes` | id, **operator_id**, name, extra_cost |
| `route_destinations` | route_id, **operator_id**, position, destination_id |
| `trips` | id, **operator_id**, route_id, vessel_id, departure_at, status (`scheduled`/`postponed`/`cancelled`) |
| `vendor_costs` | id, **operator_id**, trip_id, name, amount, refundable (bool) |
| `participants` | id, **operator_id**, trip_id, name, whatsapp, amount_paid, return_date (nullable) |
| `cancellation_policies` | **operator_id** (pk), weather_refund_pct, voucher_value_pct (boleh >100), voucher_valid_days, cancel_default_choice (`voucher`) |
| `weather_snapshots` *(global)* | id, fetched_at, ok (bool), raw (jsonb) |
| `weather_warnings` *(global)* | snapshot_id, sea_area_code, category, wave_max_m, valid_from, valid_until |
| `sailing_notices` | id, **operator_id**, file_path, status (`read`/`confirmed`), closed_destination_ids, closed_vessel_types, valid_from, valid_until, confirmed_by |
| `triggers` | id, **operator_id**, kind (`bmkg_warning`/`sailing_notice`/`storm_simulation`), snapshot_id, notice_id, created_at |
| `cases` | id, **operator_id**, trigger_id, status, rejection_count, rejection_note, response_deadline, submitted_by, approved_by, approved_at |
| `case_trips` | case_id, trip_id, **operator_id**, active (bool); **unique index (trip_id) WHERE active** |
| `trip_options` | id, **operator_id**, case_id, trip_id, kind (`postpone`/`swap_vessel`/`reroute`/`cancel`), new_departure_at, new_vessel_id, new_route_id, cash_simulation (jsonb), summary |
| `trip_decisions` | case_id, trip_id, **operator_id**, trip_option_id, decided_by, decided_at |
| `option_links` | token_hash (pk), **operator_id**, case_id, participant_id, allowed_choices, refund_amount, voucher_amount, default_choice, expires_at |
| `participant_choices` | case_id + participant_id (pk), **operator_id**, choice (`join`/`voucher`/`refund`), is_default, chosen_at |
| `refund_obligations` | id, **operator_id**, case_id, participant_id, amount, paid_at, paid_by |
| `vouchers` | id, **operator_id**, case_id, participant_id, code (unique), amount, valid_until |
| `outbox_messages` | id, **operator_id**, case_id, participant_id, kind (`initial`/`reminder`), whatsapp, body, sent_at, sent_by |
| `agent_messages` | id, **operator_id**, case_id, seq, role, content (jsonb) |
| `agent_trace_events` | id, **operator_id**, case_id, seq, tool, args_summary, result_summary, reason, created_at |

`cases.status`: `draft`, `submitted`, `approved`, `awaiting_responses`, `done`, `rejected`, `needs_manual_handling`.

Alasan:

- **`case_trips` dengan partial unique index**: DB sendiri yang menjamin satu Trip hanya di satu Kasus aktif, tidak hanya kode.
- **Nominal terkunci di `option_links`**: diisi saat approval, dan tidak ada endpoint yang mengubahnya. Satu tabel menyimpan token, nominal, dan Pilihan Bawaan per Peserta.
- **Token disimpan sebagai hash**: kalau DB bocor, Tautan Opsi dan sesi tidak bisa dipakai.
- **`agent_messages`** menyimpan riwayat sesi agen supaya tahan restart (ADR 0001). **`agent_trace_events`** menyimpan trace supaya SSE bisa diputar ulang setelah reconnect.
- **Batas pemakaian tanpa tabel tambahan**: hitung `cases.created_at` hari ini (maks 20) dan `triggers` jenis `storm_simulation` di menit terakhir.

## 2. Endpoint API

Semua di bawah `/api` memakai cookie sesi HttpOnly, kecuali `auth/*` dan `opsi/*`.

### Auth

- `POST /api/auth/register` `{"email":"a@x.id","password":"…","operator_name":"Weh Dive"}` → `201 {"user":{"id":"…","role":"owner"},"operator":{"id":"…","name":"Weh Dive"}}`
- `POST /api/auth/login` `{"email","password"}` → `200`, mengirim Set-Cookie
- `POST /api/auth/logout` → `204`
- `GET /api/me` → `{"user":{"id","email","role"},"operator":{"id","name"}}`
- `POST /api/invitations` (Owner) → `201 {"url":"https://…/gabung/9f3k…","expires_at":"…"}`
- `POST /api/auth/join` `{"token":"9f3k…","email","password"}` → `201 {"user":{"role":"admin_ops"}}`

### Data master

Pola CRUD sama: `GET/POST /api/vessels`, `PUT/DELETE /api/vessels/{id}`; begitu juga `destinations`, `routes`, `trips`, `trips/{id}/participants`, `participants/{id}`.

- `POST /api/trips` `{"route_id":"…","vessel_id":"…","departure_at":"2027-01-10T07:00:00+07:00","vendor_costs":[{"name":"Dermaga","amount":300000,"refundable":false}]}` → `201 {"id":"…",…}`
- `POST /api/trips/{id}/participants` `{"name":"Rina Putri","whatsapp":"6281234567890","amount_paid":750000,"return_date":"2027-01-12"}` → `201`
- `POST /api/import/csv` (multipart, `kind=trips|participants`) → `200 {"imported":18,"failed":[{"row":7,"reason":"nomor WA tidak valid"}]}`
- `GET /api/cancellation-policy`, `PUT` (Owner) `{"weather_refund_pct":100,"voucher_value_pct":110,"voucher_valid_days":365,"cancel_default_choice":"voucher"}`

### Pemicu

- `GET /api/weather/latest` → `{"fetched_at":"…","stale":true,"warnings":[{"sea_area_code":"P.A.04","category":"sedang","wave_max_m":2.5}]}` (`stale` untuk label "data per jam X")
- `POST /api/storm-simulations` `{"sea_area_code":"P.A.04","category":"sedang"}` → `202 {"case_id":"…"}`; kena batas → `429`
- `POST /api/sailing-notices` (multipart file) → `201 {"id":"…","status":"read","parsed":{"closed_destination_ids":["…"],"closed_vessel_types":["open_deck"],"valid_from":"…","valid_until":"…"}}`
- `POST /api/sailing-notices/{id}/confirm` (body `parsed` hasil koreksi) → `202 {"case_id":"…"}`

### Kasus

- `GET /api/cases` → `[{"id","status","trigger_kind","trip_count","created_at"}]`
- `GET /api/cases/{id}` → `{"id","status","response_deadline","trips":[{"trip_id","departure_at","options":[{"id","kind","summary","cash_simulation":{"all_join":{"held":…,"out":…},"all_refund":{…},"mixed":{…}}}],"decision":null}],"messages":[…]}`
- `GET /api/cases/{id}/events` → SSE (lihat §3)
- `POST /api/cases/{id}/submit` (Admin Ops/Owner) → `200 {"status":"submitted"}`
- `POST /api/cases/{id}/approve` (**Owner saja**; Admin Ops → `403`) `{"decisions":[{"trip_id":"…","trip_option_id":"…"}],"response_deadline":"…","message_template":"Halo {nama}, …"}` → `200 {"status":"awaiting_responses"}`. Body tidak menerima nominal apa pun.
- `POST /api/cases/{id}/reject` (Owner) `{"note":"Trip C coba tunda dulu"}` → `200 {"status":"draft"}`, atau `{"status":"needs_manual_handling"}` pada penolakan kedua

### Outbox dan uang

- `GET /api/outbox?case_id=…` → `[{"id","participant_name","kind","body","wa_url":"https://wa.me/62812…?text=…","sent_at":null}]`
- `POST /api/outbox/{id}/sent` → `200`
- `GET /api/refund-obligations`, `POST /api/refund-obligations/{id}/paid` (Owner)
- `GET /api/vouchers` → `[{"code":"WEH-7K2P","amount":825000,"valid_until":"2028-01-10"}]`

### Publik (tanpa login)

- `GET /api/opsi/{token}` → `{"first_name":"Rina","decision":{"kind":"postpone","new_departure_at":"…"},"allowed_choices":["join","voucher","refund"],"refund_amount":750000,"voucher_amount":825000,"deadline":"…","current_choice":null}`
- `PUT /api/opsi/{token}/choice` `{"choice":"refund"}` → `200`; tenggat lewat → `410`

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
- `id` = `seq`. Saat reconnect, browser mengirim `Last-Event-ID`, lalu server memutar ulang `agent_trace_events` dengan `seq` yang lebih besar.

## 4. Tools agen

Semua angka dihitung kode. Semua query dibatasi `operator_id` Kasus; agen tidak bisa menyebut Operator lain.

| Tool | Input | Output |
|---|---|---|
| `find_affected_trips` | `{"horizon_hours":72}` | `{"trips":[{"trip_id","departure_at","vessel_id","reason":"wave"\|"notice_destination"\|"notice_vessel_type","wave_max_m":2.5,"vessel_max_wave_m":1.5}]}` |
| `find_weather_window` | `{"trip_id","search_days":7}` | `{"windows":[{"date":"2027-01-12","wave_max_m":1.25}]}` (kosong kalau tidak ada) |
| `check_spare_vessels` | `{"date":"2027-01-10","min_wave_m":2.5,"min_capacity":12}` | `{"vessels":[{"vessel_id","name","max_wave_m":3.0,"capacity":20}]}` |
| `list_alternative_routes` | `{"trip_id"}` | `{"routes":[{"route_id","name":"Rubiah–Iboih","extra_cost":150000}]}` (hanya Rute yang tidak terdampak) |
| `simulate_cash` | `{"trip_id","option":{"kind":"postpone","new_departure_at":"…"}}` | `{"all_join":{"held":…,"out":…,"vendor_lost":…},"all_refund":{…},"mixed":{…},"per_participant":[{"participant_id","allowed_choices","refund_amount","voucher_amount"}]}` |
| `submit_for_approval` | `{"options":[{"trip_id","kind","new_departure_at?","new_vessel_id?","new_route_id?","summary"}]}` | `{"case_status":"draft","option_ids":[…]}` |
| `read_notice` | `{"notice_id"}` | `{"closed_destination_ids":[…],"closed_vessel_types":[…],"valid_from","valid_until","confidence":"low"\|"high"}` |

Argumen tidak valid menghasilkan hasil tool `{"error":"…"}`. Error berulang atau lebih dari ~15 langkah membuat Kasus menjadi `needs_manual_handling`.

## 5. Perlu disepakati keempat role

- Uang sebagai integer rupiah.
- Nominal terkunci disimpan di `option_links`.
- `approved` langsung berpindah ke `awaiting_responses` begitu Outbox dibuat.
- `submit_for_approval` tetap menjadi tool (ada di PRD, tidak ada di daftar core `AGENTS.md`).

- [x] Role 1
- [x] Role 2
- [x] Role 3
- [x] Role 4
