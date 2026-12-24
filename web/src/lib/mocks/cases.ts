import type { CaseDetail, CaseListItem, CashSimulation, TraceStep } from "../types/cases";

// Kasus contoh berbentuk kontrak OpenAPI. ID-nya sengaja bukan UUID
// sehingga isUuid() menolaknya dan ID ini tidak pernah terkirim ke API.
export type DemoCase = {
  item: CaseListItem;
  detail: CaseDetail;
  /** Nama Trip per trip_id. CaseDetail hanya membawa trip_id. */
  tripNames: Record<string, string>;
  /** Alasan dari event status needs_manual_handling. */
  manualReason?: string;
};

// [held, out, vendor_lost] untuk semua ikut, semua refund, campuran.
type Row = [number, number, number];
function cash(allJoin: Row, allRefund: Row, mixed: Row): CashSimulation {
  const scenario = ([held, out, vendor_lost]: Row) => ({ held, out, vendor_lost });
  return { all_join: scenario(allJoin), all_refund: scenario(allRefund), mixed: scenario(mixed) };
}

const tripNames = {
  "demo-trip-01": "Snorkeling Rubiah",
  "demo-trip-02": "Diving Rondo",
  "demo-trip-03": "Sabang Explorer",
  "demo-trip-04": "Jelajah Iboih",
};

// Skenario demo PRD: Trip A ganti kapal, Trip B alih rute Rubiah–Iboih, Trip C batal.
const stormCase: CaseDetail = {
  id: "KAS-042",
  status: "submitted",
  response_deadline: "2026-12-21T20:00:00+07:00",
  trips: [
    {
      trip_id: "demo-trip-01",
      departure_at: "2026-12-22T08:00:00+07:00",
      decision: null,
      options: [
        {
          id: "demo-opsi-01a",
          kind: "swap_vessel",
          summary: "Pindah dari perahu open deck ke KM Weh Express berkabin. Jadwal dan Rute tetap.",
          new_departure_at: null,
          new_vessel_id: "demo-kapal-weh-express",
          new_route_id: null,
          cash_simulation: cash([9_000_000, 0, 0], [0, 9_000_000, 300_000], [4_500_000, 4_500_000, 0]),
        },
        {
          id: "demo-opsi-01b",
          kind: "postpone",
          summary: "Tunda dua hari ke jendela cuaca berikutnya menurut data BMKG.",
          new_departure_at: "2026-12-24T08:00:00+07:00",
          new_vessel_id: null,
          new_route_id: null,
          cash_simulation: cash([9_000_000, 0, 300_000], [0, 9_000_000, 300_000], [4_500_000, 4_500_000, 300_000]),
        },
      ],
    },
    {
      trip_id: "demo-trip-02",
      departure_at: "2026-12-22T09:00:00+07:00",
      decision: null,
      options: [
        {
          id: "demo-opsi-02a",
          kind: "reroute",
          summary: "Alih Rute ke Rubiah–Iboih karena Maklumat menutup Pulau Rondo untuk kapal open deck.",
          new_departure_at: null,
          new_vessel_id: null,
          new_route_id: "demo-rute-rubiah-iboih",
          cash_simulation: cash([10_000_000, 400_000, 0], [0, 10_000_000, 600_000], [5_000_000, 5_400_000, 0]),
        },
      ],
    },
    {
      trip_id: "demo-trip-03",
      departure_at: "2026-12-23T07:00:00+07:00",
      decision: null,
      options: [
        {
          id: "demo-opsi-03a",
          kind: "cancel",
          summary: "Batal. Tidak ada jendela cuaca sebelum tanggal pulang sebagian Peserta.",
          new_departure_at: null,
          new_vessel_id: null,
          new_route_id: null,
          cash_simulation: cash([7_200_000, 0, 450_000], [0, 7_200_000, 450_000], [3_600_000, 3_600_000, 450_000]),
        },
      ],
    },
  ],
  messages: [],
};

export const demoCases: DemoCase[] = [
  {
    item: { id: "KAS-042", status: "submitted", trigger_kind: "storm_simulation", trip_count: 3, created_at: "2026-12-21T08:02:00+07:00" },
    detail: stormCase,
    tripNames,
  },
  {
    item: { id: "KAS-041", status: "awaiting_responses", trigger_kind: "sailing_notice", trip_count: 1, created_at: "2026-12-19T10:15:00+07:00" },
    detail: {
      id: "KAS-041",
      status: "awaiting_responses",
      response_deadline: "2026-12-20T18:00:00+07:00",
      trips: [{
        trip_id: "demo-trip-04",
        departure_at: "2026-12-20T10:00:00+07:00",
        decision: "demo-opsi-04a",
        options: [{
          id: "demo-opsi-04a",
          kind: "postpone",
          summary: "Tunda satu hari sampai Maklumat berakhir.",
          new_departure_at: "2026-12-21T10:00:00+07:00",
          new_vessel_id: null,
          new_route_id: null,
          cash_simulation: cash([6_750_000, 0, 200_000], [0, 6_750_000, 200_000], [3_375_000, 3_375_000, 200_000]),
        }],
      }],
      messages: [],
    },
    tripNames,
  },
  {
    item: { id: "KAS-040", status: "done", trigger_kind: "bmkg_warning", trip_count: 2, created_at: "2026-12-15T05:30:00+07:00" },
    detail: {
      id: "KAS-040",
      status: "done",
      response_deadline: "2026-12-15T18:00:00+07:00",
      trips: [
        {
          trip_id: "demo-trip-01",
          departure_at: "2026-12-16T08:00:00+07:00",
          decision: "demo-opsi-05a",
          options: [{
            id: "demo-opsi-05a",
            kind: "postpone",
            summary: "Tunda satu hari ke jendela cuaca berikutnya menurut data BMKG.",
            new_departure_at: "2026-12-17T08:00:00+07:00",
            new_vessel_id: null,
            new_route_id: null,
            cash_simulation: cash([9_000_000, 0, 300_000], [0, 9_000_000, 300_000], [4_500_000, 4_500_000, 300_000]),
          }],
        },
        {
          trip_id: "demo-trip-02",
          departure_at: "2026-12-16T09:00:00+07:00",
          decision: "demo-opsi-06a",
          options: [{
            id: "demo-opsi-06a",
            kind: "cancel",
            summary: "Batal. Tidak ada jendela cuaca selama tiga hari ke depan menurut data BMKG.",
            new_departure_at: null,
            new_vessel_id: null,
            new_route_id: null,
            cash_simulation: cash([10_000_000, 0, 600_000], [0, 10_000_000, 600_000], [5_000_000, 5_000_000, 600_000]),
          }],
        },
      ],
      messages: [],
    },
    tripNames,
  },
  {
    item: { id: "KAS-039", status: "needs_manual_handling", trigger_kind: "bmkg_warning", trip_count: 1, created_at: "2026-12-14T06:40:00+07:00" },
    detail: {
      id: "KAS-039",
      status: "needs_manual_handling",
      response_deadline: null,
      trips: [{ trip_id: "demo-trip-03", departure_at: "2026-12-15T07:00:00+07:00", decision: null, options: [] }],
      messages: [],
    },
    tripNames,
    manualReason: "Agen tidak menemukan Kapal kosong maupun Rute alternatif, dan Owner menolak draf dua kali.",
  },
];

export function findDemoCase(id: string): DemoCase | undefined {
  return demoCases.find(entry => entry.item.id === id);
}

// Langkah agen contoh untuk KAS-042, diputar bertahap di mode demo.
const t = (seq: number, minute: string, tool: TraceStep["tool"], args_summary: string, result_summary: string, reason: string): TraceStep =>
  ({ case_id: "KAS-042", seq, tool, args_summary, result_summary, reason, at: `2026-12-21T08:${minute}:00+07:00` });

export const demoTrace: Record<string, TraceStep[]> = {
  "KAS-042": [
    t(1, "02", "find_affected_trips", "Perairan P.A.04, kategori sedang, 72 jam", "3 Trip Terdampak: Snorkeling Rubiah, Diving Rondo, Sabang Explorer", "Gelombang maks. 2,5 m melewati batas Kapal open deck."),
    t(2, "02", "read_notice", "Maklumat Pelabuhan Sabang", "Pulau Rondo ditutup untuk kapal open deck", "Maklumat sudah dikonfirmasi pengguna."),
    t(3, "03", "check_spare_vessels", "22 Des, kapasitas ≥ 12", "KM Weh Express berkabin tersedia", "Kapal berkabin punya batas gelombang lebih tinggi."),
    t(4, "03", "list_alternative_routes", "Diving Rondo, tanpa Pulau Rondo", "Rute Rubiah–Iboih tersedia, biaya tambahan Rp400.000", "Hanya Rute milik Operator yang dipertimbangkan."),
    t(5, "04", "find_weather_window", "Sabang Explorer, sampai 26 Des", "Tidak ada jendela cuaca sebelum tanggal pulang sebagian Peserta", "Tunda tidak bisa ditawarkan untuk Trip ini."),
    t(6, "04", "simulate_cash", "4 Opsi Trip, 3 skenario", "Simulasi Kas lengkap untuk setiap Opsi Trip", "Nominal dihitung dari Kebijakan Pembatalan."),
    t(7, "05", "submit_for_approval", "KAS-042, 3 Trip", "Draf diajukan ke Owner", "Semua Trip Terdampak sudah punya Opsi Trip."),
  ],
};
