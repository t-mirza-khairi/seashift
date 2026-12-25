import { RECENT_CASES, WEATHER_SNAPSHOT } from "../../components/dashboard/dashboardData";
import { dashboardTrips } from "./dashboardTrips";
import type { OverviewData, CaseSummary } from "../types/dashboard";

// Kode KAS/TRP hanya untuk simulasi. Saat integrasi, gunakan ID dari API.
const statuses: Record<string, CaseSummary["status"]> = {
  "KAS-042": "submitted",
  "KAS-041": "awaiting_responses",
  "KAS-040": "done",
};

export const dashboardDemo: OverviewData = {
  trips: dashboardTrips,
  cases: RECENT_CASES.map(item => ({ ...item, status: statuses[item.id] })),
  weather: {
    ...WEATHER_SNAPSHOT,
    fetched_at: "2026-12-21T08:00:00+07:00",
    stale: false,
    warnings: [{ sea_area_name: WEATHER_SNAPSHOT.seaArea, category: "sedang", wave_max_m: 2.5 }],
  },
  activities: [
    {
      case_id: "KAS-042", seq: 1, at: "2026-12-21T08:03:00+07:00",
      title: "Mencari rute alternatif", result_summary: "Rute Iboih tersedia untuk Diving Rondo",
    },
    {
      case_id: "KAS-042", seq: 2, at: "2026-12-21T08:04:00+07:00",
      title: "Menghitung Simulasi Kas", result_summary: "Tiga skenario untuk setiap Opsi Trip",
    },
    {
      case_id: "KAS-042", seq: 3, at: "2026-12-21T08:05:00+07:00",
      title: "Menyusun draf pesan Outbox", result_summary: "Draf untuk 32 peserta siap ditinjau",
    },
  ],
};
