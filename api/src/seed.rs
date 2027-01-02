//! Data seed: 2 Operator di Sabang dan 2 Operator demo untuk juri (Sabang dan Kepulauan Seribu).
//!
//! Tiap Operator seed punya UUID tetap. Mengisi ulang berarti menghapus data milik UUID itu saja,
//! lalu menulisnya lagi dengan tanggal relatif terhadap hari ini. Akunnya dipertahankan,
//! jadi sesi login juri tidak putus saat reset malam.

use std::{collections::HashMap, error::Error, sync::Arc, time::Duration};

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use sqlx::{PgConnection, PgPool, types::Uuid};
use tokio::time::{MissedTickBehavior, interval};

use crate::{
    auth,
    clock::Clock,
    reschedule::{WIB_OFFSET_HOURS, wib_date},
    tenant::Role,
};

pub const CHECK_INTERVAL: Duration = Duration::from_secs(60);
/// Jam WIB, setelah backup Postgres pukul 02.00 (docs/deploy.md).
const RESET_HOUR_WIB: i64 = 3;
/// Jeda minimal antar reset lewat tombol "Ulangi demo", dihitung bersama untuk semua juri.
pub const DEMO_RESET_COOLDOWN: TimeDelta = TimeDelta::seconds(60);

/// Kode dan nama Perairan, persis seperti di data BMKG.
type SeaAreaSeed = (&'static str, &'static str);
const SABANG_AREA: SeaAreaSeed = ("P.A.04", "Perairan Sabang Banda Aceh");
const SERIBU_UTARA: SeaAreaSeed = ("P.J.01", "Perairan Kep. Seribu Bagian Utara");
const SERIBU_SELATAN: SeaAreaSeed = ("P.J.02", "Perairan Kep. Seribu Bagian Selatan");

pub type SeedError = Box<dyn Error + Send + Sync>;

pub struct OperatorSeed {
    pub id: Uuid,
    name: &'static str,
    pub owner_email: &'static str,
    pub admin_email: &'static str,
    destinations: &'static [(&'static str, SeaAreaSeed)],
    vessels: &'static [VesselSeed],
    routes: &'static [RouteSeed],
    trips: &'static [TripSeed],
}

struct VesselSeed {
    name: &'static str,
    vessel_type: &'static str,
    capacity: i32,
    max_wave_m: f64,
}

struct RouteSeed {
    name: &'static str,
    destinations: &'static [&'static str],
    extra_cost: i64,
}

/// `day` dihitung dari hari seed dijalankan (WIB); 1 berarti besok.
struct TripSeed {
    route: &'static str,
    vessel: &'static str,
    day: i64,
    hour: i64,
    participants: &'static [ParticipantSeed],
    vendor_costs: &'static [VendorCostSeed],
}

/// Nama, Jumlah Dibayar, dan hari pulang.
type ParticipantSeed = (&'static str, i64, Option<i64>);
/// Nama, jumlah, dan apakah bisa ditarik.
type VendorCostSeed = (&'static str, i64, bool);

/// Trip tanpa Peserta yang hanya membuat Kapalnya terpakai pada hari itu.
const fn booked(route: &'static str, vessel: &'static str, day: i64) -> TripSeed {
    TripSeed { route, vessel, day, hour: 8, participants: &[], vendor_costs: &[] }
}

/// Skenario PRD. Jalankan Simulasi Badai "sedang" (2,5 m), lalu konfirmasi Maklumat
/// yang menutup Pulau Rondo untuk kapal open deck.
pub const DEMO: OperatorSeed = OperatorSeed {
    id: Uuid::from_u128(0x5ea5_81f7_0000_4000_8000_0000_0000_0001),
    name: "Demo Sabang Trip",
    owner_email: "owner@demo.seashift.test",
    admin_email: "ops@demo.seashift.test",
    destinations: &[
        ("Pulau Rubiah", SABANG_AREA),
        ("Iboih", SABANG_AREA),
        ("Pulau Rondo", SABANG_AREA),
    ],
    vessels: &[
        VesselSeed { name: "KM Rubiah Kecil", vessel_type: "open_deck", capacity: 8, max_wave_m: 1.5 },
        // Cadangan untuk Trip A; kapasitasnya sengaja kurang untuk Trip C.
        VesselSeed { name: "KM Weh Jaya", vessel_type: "cabin", capacity: 12, max_wave_m: 3.0 },
        VesselSeed { name: "KM Rondo Diver", vessel_type: "cabin", capacity: 10, max_wave_m: 3.0 },
        VesselSeed { name: "KM Iboih Ceria", vessel_type: "open_deck", capacity: 16, max_wave_m: 1.5 },
    ],
    routes: &[
        RouteSeed { name: "Snorkeling Rubiah", destinations: &["Pulau Rubiah"], extra_cost: 0 },
        RouteSeed { name: "Diving Rondo", destinations: &["Pulau Rondo"], extra_cost: 0 },
        RouteSeed { name: "Rubiah–Iboih", destinations: &["Pulau Rubiah", "Iboih"], extra_cost: 150_000 },
        RouteSeed { name: "Pantai Iboih", destinations: &["Iboih"], extra_cost: 50_000 },
    ],
    trips: &[
        // Trip A: batas 1,5 m, KM Weh Jaya kosong pada hari yang sama → ganti kapal.
        TripSeed {
            route: "Snorkeling Rubiah",
            vessel: "KM Rubiah Kecil",
            day: 1,
            hour: 8,
            participants: &[
                ("Rina Putri", 750_000, None),
                ("Budi Santoso", 750_000, Some(4)),
                ("Siti Rahma", 300_000, None),
                ("Andi Wijaya", 750_000, Some(2)),
            ],
            vendor_costs: &[("Katering", 400_000, false), ("Sewa alat snorkeling", 300_000, true)],
        },
        // Trip B: tahan 2,5 m, jadi hanya terdampak Maklumat Pulau Rondo → alih rute.
        TripSeed {
            route: "Diving Rondo",
            vessel: "KM Rondo Diver",
            day: 2,
            hour: 7,
            participants: &[
                ("Dewi Lestari", 1_500_000, Some(5)),
                ("Fajar Nugroho", 1_500_000, None),
                ("Maya Sari", 500_000, None),
            ],
            vendor_costs: &[("Dive master", 900_000, false), ("Sewa tabung", 600_000, true)],
        },
        // Trip C: tidak ada Kapal cadangan yang cukup, Kapalnya terpakai sampai hari ke-14,
        // dan sebagian Peserta segera pulang → batal.
        TripSeed {
            route: "Pantai Iboih",
            vessel: "KM Iboih Ceria",
            day: 2,
            hour: 8,
            participants: &[
                ("Agus Salim", 450_000, Some(3)),
                ("Bella Anggraini", 450_000, Some(3)),
                ("Cahyo Pratama", 200_000, Some(3)),
                ("Dina Marlina", 450_000, Some(3)),
                ("Eko Saputra", 450_000, Some(3)),
                ("Fitri Handayani", 450_000, Some(3)),
                ("Gilang Ramadhan", 200_000, Some(3)),
                ("Hana Pertiwi", 450_000, Some(3)),
                ("Irfan Hakim", 450_000, None),
                ("Julia Kartika", 450_000, None),
                ("Kiki Amalia", 200_000, None),
                ("Lukman Hadi", 450_000, None),
                ("Mira Oktavia", 450_000, None),
                ("Naufal Rizki", 450_000, None),
            ],
            vendor_costs: &[("Katering", 1_050_000, false), ("Pemandu", 500_000, true)],
        },
        // Mulai hari ke-4 supaya selalu di luar horizon 72 jam dan tidak ikut masuk Kasus.
        booked("Pantai Iboih", "KM Iboih Ceria", 4),
        booked("Pantai Iboih", "KM Iboih Ceria", 5),
        booked("Pantai Iboih", "KM Iboih Ceria", 6),
        booked("Pantai Iboih", "KM Iboih Ceria", 7),
        booked("Pantai Iboih", "KM Iboih Ceria", 8),
        booked("Pantai Iboih", "KM Iboih Ceria", 9),
        booked("Pantai Iboih", "KM Iboih Ceria", 10),
        booked("Pantai Iboih", "KM Iboih Ceria", 11),
        booked("Pantai Iboih", "KM Iboih Ceria", 12),
        booked("Pantai Iboih", "KM Iboih Ceria", 13),
        booked("Pantai Iboih", "KM Iboih Ceria", 14),
        // Kapal tahan 3,0 m: tetap berangkat saat badai "sedang", pembanding untuk Trip A dan C.
        TripSeed {
            route: "Rubiah–Iboih",
            vessel: "KM Weh Jaya",
            day: 3,
            hour: 8,
            participants: &[
                ("Oki Setiawan", 900_000, Some(6)),
                ("Putu Ariani", 900_000, None),
                ("Qori Maulida", 400_000, None),
                ("Rizal Mahendra", 900_000, Some(5)),
                ("Salsabila Nur", 900_000, None),
            ],
            vendor_costs: &[("Katering", 450_000, false), ("Pemandu", 350_000, true)],
        },
        // Trip berikutnya di luar horizon 72 jam: hanya mengisi jadwal, tidak ikut masuk Kasus.
        TripSeed {
            route: "Snorkeling Rubiah",
            vessel: "KM Rubiah Kecil",
            day: 5,
            hour: 8,
            participants: &[
                ("Taufik Hidayat", 750_000, None),
                ("Ulfa Khairani", 750_000, Some(8)),
                ("Vino Aditya", 300_000, None),
            ],
            vendor_costs: &[("Katering", 300_000, false), ("Sewa alat snorkeling", 225_000, true)],
        },
        TripSeed {
            route: "Diving Rondo",
            vessel: "KM Rondo Diver",
            day: 6,
            hour: 7,
            participants: &[
                ("Winda Astuti", 1_500_000, Some(9)),
                ("Yoga Pranata", 1_500_000, None),
                ("Zahra Aulia", 750_000, None),
                ("Arif Budiman", 1_500_000, Some(8)),
            ],
            vendor_costs: &[("Dive master", 900_000, false), ("Sewa tabung", 800_000, true)],
        },
        TripSeed {
            route: "Rubiah–Iboih",
            vessel: "KM Weh Jaya",
            day: 9,
            hour: 8,
            participants: &[
                ("Bayu Kurniawan", 900_000, None),
                ("Citra Lestari", 450_000, None),
                ("Doni Saputra", 900_000, None),
            ],
            vendor_costs: &[("Katering", 300_000, true)],
        },
    ],
};

/// Operator terpisah karena tool agen mencari Rute dan Kapal di seluruh Operator tanpa melihat wilayah.
/// Jalankan Simulasi Badai "sedang" di Kep. Seribu Bagian Utara.
pub const DEMO_SERIBU: OperatorSeed = OperatorSeed {
    id: Uuid::from_u128(0x5ea5_81f7_0000_4000_8000_0000_0000_0004),
    name: "Demo Seribu Trip",
    owner_email: "owner@demo-seribu.seashift.test",
    admin_email: "ops@demo-seribu.seashift.test",
    destinations: &[
        ("Pulau Harapan", SERIBU_UTARA),
        ("Pulau Pramuka", SERIBU_UTARA),
        ("Pulau Pari", SERIBU_SELATAN),
        ("Pulau Tidung", SERIBU_SELATAN),
    ],
    vessels: &[
        VesselSeed { name: "KM Harapan Kecil", vessel_type: "open_deck", capacity: 10, max_wave_m: 1.5 },
        VesselSeed { name: "KM Elang Pramuka", vessel_type: "open_deck", capacity: 12, max_wave_m: 1.5 },
        VesselSeed { name: "KM Pari Ceria", vessel_type: "open_deck", capacity: 20, max_wave_m: 1.5 },
        // Satu-satunya cadangan yang tahan 2,5 m; terpakai besok, kosong lusa.
        VesselSeed { name: "KM Seribu Jaya", vessel_type: "cabin", capacity: 24, max_wave_m: 3.0 },
    ],
    routes: &[
        RouteSeed { name: "Snorkeling Harapan", destinations: &["Pulau Harapan"], extra_cost: 0 },
        RouteSeed { name: "Penangkaran Penyu Pramuka", destinations: &["Pulau Pramuka"], extra_cost: 0 },
        RouteSeed { name: "Pantai Pasir Perawan Pari", destinations: &["Pulau Pari"], extra_cost: 50_000 },
        RouteSeed { name: "Jembatan Cinta Tidung", destinations: &["Pulau Tidung"], extra_cost: 75_000 },
    ],
    trips: &[
        // Trip D: tidak ada Kapal cadangan besok, tetapi bagian selatan aman → alih rute.
        TripSeed {
            route: "Snorkeling Harapan",
            vessel: "KM Harapan Kecil",
            day: 1,
            hour: 8,
            participants: &[
                ("Aditya Nugraha", 450_000, Some(2)),
                ("Bunga Maharani", 450_000, Some(2)),
                ("Dimas Prakoso", 200_000, None),
                ("Elsa Safitri", 450_000, None),
                ("Farhan Maulana", 450_000, Some(3)),
                ("Gita Permata", 200_000, None),
            ],
            vendor_costs: &[("Katering", 420_000, false), ("Sewa alat snorkeling", 240_000, true)],
        },
        // Di bagian selatan, jadi tidak terdampak badai utara.
        TripSeed {
            route: "Jembatan Cinta Tidung",
            vessel: "KM Seribu Jaya",
            day: 1,
            hour: 7,
            participants: &[
                ("Hendra Gunawan", 400_000, Some(2)),
                ("Intan Permatasari", 400_000, Some(2)),
                ("Joko Susilo", 400_000, None),
                ("Kartika Dewi", 200_000, None),
            ],
            vendor_costs: &[("Homestay", 600_000, false), ("Sewa sepeda", 120_000, true)],
        },
        // Trip E: KM Seribu Jaya kosong pada hari yang sama → ganti kapal.
        TripSeed {
            route: "Penangkaran Penyu Pramuka",
            vessel: "KM Elang Pramuka",
            day: 2,
            hour: 8,
            participants: &[
                ("Laras Wulandari", 500_000, Some(3)),
                ("Muhammad Iqbal", 500_000, Some(3)),
                ("Nabila Azzahra", 500_000, None),
                ("Oscar Simanjuntak", 250_000, None),
                ("Prita Anjani", 500_000, None),
            ],
            vendor_costs: &[("Homestay", 750_000, false), ("Pemandu", 300_000, true)],
        },
        TripSeed {
            route: "Pantai Pasir Perawan Pari",
            vessel: "KM Pari Ceria",
            day: 2,
            hour: 7,
            participants: &[
                ("Rangga Saputra", 350_000, None),
                ("Sekar Ayu", 350_000, Some(3)),
                ("Tio Firmansyah", 150_000, None),
            ],
            vendor_costs: &[("Katering", 210_000, false)],
        },
        // Di luar horizon 72 jam: hanya mengisi jadwal.
        TripSeed {
            route: "Snorkeling Harapan",
            vessel: "KM Harapan Kecil",
            day: 6,
            hour: 8,
            participants: &[("Umi Kalsum", 450_000, None), ("Viktor Siregar", 450_000, Some(7))],
            vendor_costs: &[("Katering", 140_000, true)],
        },
        TripSeed {
            route: "Jembatan Cinta Tidung",
            vessel: "KM Seribu Jaya",
            day: 8,
            hour: 7,
            participants: &[("Wulan Sari", 400_000, None), ("Yusuf Ibrahim", 200_000, None)],
            vendor_costs: &[("Homestay", 300_000, true)],
        },
    ],
};

/// Nama usaha dan Peserta rekaan.
pub const SABANG: [OperatorSeed; 2] = [
    OperatorSeed {
        id: Uuid::from_u128(0x5ea5_81f7_0000_4000_8000_0000_0000_0002),
        name: "Pulau Weh Bahari",
        owner_email: "owner@wehbahari.seashift.test",
        admin_email: "ops@wehbahari.seashift.test",
        destinations: &[("Pulau Rubiah", SABANG_AREA), ("Iboih", SABANG_AREA)],
        vessels: &[
            VesselSeed { name: "KM Teupin Layeu", vessel_type: "open_deck", capacity: 12, max_wave_m: 1.5 },
            VesselSeed { name: "KM Sabang Raya", vessel_type: "cabin", capacity: 20, max_wave_m: 3.0 },
        ],
        routes: &[
            RouteSeed { name: "Snorkeling Rubiah", destinations: &["Pulau Rubiah"], extra_cost: 0 },
            RouteSeed { name: "Rubiah–Iboih", destinations: &["Pulau Rubiah", "Iboih"], extra_cost: 100_000 },
        ],
        trips: &[
            TripSeed {
                route: "Snorkeling Rubiah",
                vessel: "KM Teupin Layeu",
                day: 2,
                hour: 8,
                participants: &[("Putri Ayu", 600_000, None), ("Reza Firmansyah", 600_000, Some(4))],
                vendor_costs: &[("Katering", 250_000, false)],
            },
            TripSeed {
                route: "Rubiah–Iboih",
                vessel: "KM Sabang Raya",
                day: 6,
                hour: 8,
                participants: &[("Sari Wulandari", 700_000, None), ("Teguh Prasetyo", 350_000, None)],
                vendor_costs: &[("Katering", 300_000, true)],
            },
        ],
    },
    OperatorSeed {
        id: Uuid::from_u128(0x5ea5_81f7_0000_4000_8000_0000_0000_0003),
        name: "Rondo Selam Sabang",
        owner_email: "owner@rondoselam.seashift.test",
        admin_email: "ops@rondoselam.seashift.test",
        destinations: &[("Pulau Rondo", SABANG_AREA), ("Pulau Rubiah", SABANG_AREA)],
        vessels: &[
            VesselSeed { name: "KM Batee Tokong", vessel_type: "speedboat", capacity: 8, max_wave_m: 2.0 },
            VesselSeed { name: "KM Selam Aceh", vessel_type: "cabin", capacity: 14, max_wave_m: 3.0 },
        ],
        routes: &[
            RouteSeed { name: "Diving Rondo", destinations: &["Pulau Rondo"], extra_cost: 0 },
            RouteSeed { name: "Diving Rubiah", destinations: &["Pulau Rubiah"], extra_cost: 75_000 },
        ],
        trips: &[
            TripSeed {
                route: "Diving Rondo",
                vessel: "KM Batee Tokong",
                day: 2,
                hour: 7,
                participants: &[("Umar Fadli", 1_400_000, Some(5)), ("Vina Melati", 700_000, None)],
                vendor_costs: &[("Dive master", 800_000, false)],
            },
            TripSeed {
                route: "Diving Rubiah",
                vessel: "KM Selam Aceh",
                day: 5,
                hour: 9,
                participants: &[("Wahyu Hidayat", 1_200_000, None)],
                vendor_costs: &[("Sewa tabung", 400_000, true)],
            },
        ],
    },
];

/// Urutan anak ke induk, mengikuti foreign key.
const BUSINESS_TABLES: [&str; 17] = [
    "outbox_messages",
    "refund_obligations",
    "vouchers",
    "option_links",
    "agent_messages",
    "trip_options",
    "case_trips",
    "cases",
    "triggers",
    "sailing_notices",
    "participants",
    "vendor_costs",
    "trips",
    "routes",
    "destinations",
    "vessels",
    "cancellation_policies",
];

/// Kembalikan satu Operator seed ke data awal, dalam satu transaksi. Aman diulang.
pub async fn reset_operator(
    pool: &PgPool,
    seed: &OperatorSeed,
    password: &str,
    now: DateTime<Utc>,
) -> Result<(), SeedError> {
    let password_hash = auth::hash_new_password(password.to_string())
        .await
        .map_err(|_| "kata sandi seed gagal di-hash (minimal 8 karakter, atau server sibuk)")?;

    let mut tx = pool.begin().await?;
    // created_at mencatat waktu isi ulang terakhir; dibaca reset_demo_if_due.
    sqlx::query(
        "INSERT INTO operators (id, name, created_at) VALUES ($1, $2, $3)
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, created_at = EXCLUDED.created_at,
             invite_token_hash = NULL, invite_expires_at = NULL",
    )
    .bind(seed.id)
    .bind(seed.name)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    clear_business_data(&mut tx, seed.id).await?;
    sync_users(&mut tx, seed, &password_hash).await?;
    insert_business_data(&mut tx, seed, wib_date(now)).await?;
    tx.commit().await?;
    Ok(())
}

pub enum DemoReset {
    Done,
    TooSoon { retry_after_secs: i64 },
}

/// Kembalikan data `DEMO` ke awal atas permintaan juri. Akun tidak disentuh, jadi semua sesi tetap masuk.
/// Jeda dihitung dari `created_at` di baris yang dikunci, jadi dua klik bersamaan hanya me-reset sekali.
pub async fn reset_demo_on_request(pool: &PgPool, now: DateTime<Utc>) -> Result<DemoReset, SeedError> {
    let mut tx = pool.begin().await?;
    let last: DateTime<Utc> =
        sqlx::query_scalar("SELECT created_at FROM operators WHERE id = $1 FOR NO KEY UPDATE")
            .bind(DEMO.id)
            .fetch_one(&mut *tx)
            .await?;
    let wait = last + DEMO_RESET_COOLDOWN - now;
    if wait > TimeDelta::zero() {
        return Ok(DemoReset::TooSoon { retry_after_secs: wait.num_seconds().max(1) });
    }
    sqlx::query("UPDATE operators SET created_at = $2 WHERE id = $1")
        .bind(DEMO.id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    clear_business_data(&mut tx, DEMO.id).await?;
    insert_business_data(&mut tx, &DEMO, wib_date(now)).await?;
    tx.commit().await?;
    Ok(DemoReset::Done)
}

async fn clear_business_data(conn: &mut PgConnection, operator_id: Uuid) -> Result<(), sqlx::Error> {
    // Agen yang masih bekerja menunggu kunci ini, lalu tulisannya ditolak foreign key ke cases.
    sqlx::query("SELECT id FROM cases WHERE operator_id = $1 ORDER BY created_at, id FOR UPDATE")
        .bind(operator_id)
        .execute(&mut *conn)
        .await?;
    // case_trips dan trip_options saling merujuk, jadi satu arah dilepas dulu.
    sqlx::query("UPDATE case_trips SET decision_option_id = NULL WHERE operator_id = $1")
        .bind(operator_id)
        .execute(&mut *conn)
        .await?;
    for table in BUSINESS_TABLES {
        sqlx::query(&format!("DELETE FROM {table} WHERE operator_id = $1"))
            .bind(operator_id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

async fn sync_users(
    conn: &mut PgConnection,
    seed: &OperatorSeed,
    password_hash: &str,
) -> Result<(), SeedError> {
    let accounts = [(seed.owner_email, Role::Owner), (seed.admin_email, Role::AdminOps)];

    // Admin Ops yang bergabung lewat undangan sejak reset terakhir ikut dihapus.
    sqlx::query("DELETE FROM users WHERE operator_id = $1 AND email <> ALL($2)")
        .bind(seed.id)
        .bind(accounts.map(|(email, _)| email))
        .execute(&mut *conn)
        .await?;

    for (email, role) in accounts {
        let saved = sqlx::query(
            "INSERT INTO users (operator_id, email, password_hash, role) VALUES ($1, $2, $3, $4)
             ON CONFLICT (email) DO UPDATE
             SET password_hash = EXCLUDED.password_hash, role = EXCLUDED.role, google_sub = NULL
             WHERE users.operator_id = EXCLUDED.operator_id",
        )
        .bind(seed.id)
        .bind(email)
        .bind(password_hash)
        .bind(role)
        .execute(&mut *conn)
        .await?;
        if saved.rows_affected() == 0 {
            return Err(format!("email seed {email} sudah dipakai Operator lain").into());
        }
    }
    Ok(())
}

fn wib_time(today: NaiveDate, day: i64, hour: i64) -> DateTime<Utc> {
    today.and_time(Default::default()).and_utc() + TimeDelta::days(day)
        + TimeDelta::hours(hour - WIB_OFFSET_HOURS)
}

fn lookup(ids: &HashMap<&str, Uuid>, name: &str) -> Result<Uuid, SeedError> {
    ids.get(name).copied().ok_or_else(|| format!("seed merujuk {name} yang tidak ada").into())
}

async fn insert_business_data(
    conn: &mut PgConnection,
    seed: &OperatorSeed,
    today: NaiveDate,
) -> Result<(), SeedError> {
    sqlx::query("INSERT INTO cancellation_policies (operator_id) VALUES ($1)")
        .bind(seed.id)
        .execute(&mut *conn)
        .await?;

    let mut destinations = HashMap::new();
    for &(name, (area_code, area_name)) in seed.destinations {
        // Perairan bisa sudah terdaftar dengan kode lain lewat menu Destinasi, jadi cari lewat nama.
        sqlx::query("INSERT INTO sea_areas (code, name) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(area_code)
            .bind(area_name)
            .execute(&mut *conn)
            .await?;
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO destinations (operator_id, name, sea_area_code)
             VALUES ($1, $2, (SELECT code FROM sea_areas WHERE name = $3)) RETURNING id",
        )
        .bind(seed.id)
        .bind(name)
        .bind(area_name)
        .fetch_one(&mut *conn)
        .await?;
        destinations.insert(name, id);
    }

    let mut vessels = HashMap::new();
    for vessel in seed.vessels {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO vessels (operator_id, name, vessel_type, capacity, max_wave_m)
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(seed.id)
        .bind(vessel.name)
        .bind(vessel.vessel_type)
        .bind(vessel.capacity)
        .bind(vessel.max_wave_m)
        .fetch_one(&mut *conn)
        .await?;
        vessels.insert(vessel.name, id);
    }

    let mut routes = HashMap::new();
    for route in seed.routes {
        let destination_ids = route
            .destinations
            .iter()
            .map(|name| lookup(&destinations, name))
            .collect::<Result<Vec<_>, _>>()?;
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO routes (operator_id, name, destination_ids, extra_cost)
             VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(seed.id)
        .bind(route.name)
        .bind(destination_ids)
        .bind(route.extra_cost)
        .fetch_one(&mut *conn)
        .await?;
        routes.insert(route.name, id);
    }

    let mut phone = 0;
    for trip in seed.trips {
        let trip_id: Uuid = sqlx::query_scalar(
            "INSERT INTO trips (operator_id, route_id, vessel_id, departure_at)
             VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(seed.id)
        .bind(lookup(&routes, trip.route)?)
        .bind(lookup(&vessels, trip.vessel)?)
        .bind(wib_time(today, trip.day, trip.hour))
        .fetch_one(&mut *conn)
        .await?;

        for &(name, amount_paid, return_day) in trip.participants {
            phone += 1;
            sqlx::query(
                "INSERT INTO participants (operator_id, trip_id, name, whatsapp, amount_paid, return_date)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(seed.id)
            .bind(trip_id)
            .bind(name)
            // 0800 bukan awalan ponsel, jadi tombol wa.me tidak pernah menghubungi orang sungguhan.
            .bind(format!("62800{phone:08}"))
            .bind(amount_paid)
            .bind(return_day.map(|day| today + TimeDelta::days(day)))
            .execute(&mut *conn)
            .await?;
        }

        for &(name, amount, refundable) in trip.vendor_costs {
            sqlx::query(
                "INSERT INTO vendor_costs (operator_id, trip_id, name, amount, refundable)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(seed.id)
            .bind(trip_id)
            .bind(name)
            .bind(amount)
            .bind(refundable)
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(())
}

/// Jadwal reset terakhir yang sudah lewat.
fn last_reset_time(now: DateTime<Utc>) -> DateTime<Utc> {
    let day = wib_date(now - TimeDelta::hours(RESET_HOUR_WIB));
    wib_time(day, 0, RESET_HOUR_WIB)
}

/// Reset Operator demo bila belum ada atau jadwal malamnya terlewat, termasuk saat server mati.
pub async fn reset_demo_if_due(
    pool: &PgPool,
    password: &str,
    now: DateTime<Utc>,
) -> Result<bool, SeedError> {
    let mut reset = false;
    for operator in [&DEMO, &DEMO_SERIBU] {
        let last: Option<DateTime<Utc>> =
            sqlx::query_scalar("SELECT created_at FROM operators WHERE id = $1")
                .bind(operator.id)
                .fetch_optional(pool)
                .await?;
        if last.is_some_and(|at| at >= last_reset_time(now)) {
            continue;
        }
        reset_operator(pool, operator, password, now).await?;
        reset = true;
    }
    Ok(reset)
}

pub async fn run_worker(pool: PgPool, password: String, clock: Arc<dyn Clock>, period: Duration) {
    let mut ticker = interval(period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        match reset_demo_if_due(&pool, &password, clock.now()).await {
            Ok(true) => println!("Operator demo di-reset"),
            Ok(false) => {}
            Err(e) => eprintln!("reset Operator demo gagal: {e}"),
        }
    }
}
