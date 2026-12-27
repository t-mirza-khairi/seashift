import type { DashboardIconName } from "../icons/DashboardIcon.svelte";

export interface NavItem {
  id: string;
  label: string;
  icon: DashboardIconName;
  badge?: number;
  children?: { id: string; label: string }[];
}

export interface NavGroup {
  label: string;
  items: NavItem[];
}

export interface WeatherSnapshot {
  seaArea: string;
  statusLabel: string;
  statusTone: "warning" | "danger" | "normal";
  waveHeight: string;
  windSpeed: string;
  updatedAt: string;
  source: string;
}

export interface MetricItem {
  id: string;
  label: string;
  value: number;
  caption: string;
  icon: DashboardIconName;
  tone: "neutral" | "danger" | "info" | "warning";
}

export interface CaseItem {
  id: string;
  title: string;
  tripCount: number;
  dateLabel: string;
  statusLabel: string;
  statusTone: "warning" | "info" | "success";
  icon: DashboardIconName;
}

export interface ActivityItem {
  id: string;
  title: string;
  detail: string;
  time: string;
}

export const SIDEBAR_GROUPS: NavGroup[] = [
  {
    label: "Pemulihan AI",
    items: [
      { id: "pusat-ai", label: "PakCek AI AI", icon: "agent", badge: 2 },
      { id: "persetujuan", label: "Persetujuan", icon: "approval", badge: 1 },
    ],
  },
  {
    label: "Operasional",
    items: [
      {
        id: "kelola-trip",
        label: "Kelola Trip",
        icon: "ship",
        children: [
          { id: "daftar-trip", label: "Daftar Trip" },
          { id: "daftar-peserta", label: "Daftar Peserta" },
        ],
      },
      {
        id: "data-master",
        label: "Data Master",
        icon: "layers",
        children: [
          { id: "kapal", label: "Kapal" },
          { id: "destinasi", label: "Destinasi" },
          { id: "rute", label: "Rute" },
        ],
      },
      { id: "cuaca-maklumat", label: "Cuaca & Maklumat", icon: "weather" },
    ],
  },
  {
    label: "Tindak Lanjut",
    items: [
      { id: "outbox", label: "Outbox", icon: "outbox", badge: 5 },
      {
        id: "keuangan",
        label: "Keuangan",
        icon: "finance",
        children: [
          { id: "kewajiban-refund", label: "Kewajiban Refund" },
          { id: "voucher", label: "Voucher" },
        ],
      },
    ],
  },
];

export const WEATHER_SNAPSHOT: WeatherSnapshot = {
  seaArea: "Perairan Sabang Banda Aceh",
  statusLabel: "Gelombang sedang",
  statusTone: "warning",
  waveHeight: "1,25–2,5 m",
  windSpeed: "14 knot",
  updatedAt: "Data per 08.00 WIB",
  source: "Simulasi BMKG",
};

export const DASHBOARD_METRICS: MetricItem[] = [
  {
    id: "trip-mendatang",
    label: "Trip mendatang",
    value: 8,
    caption: "7 hari ke depan",
    icon: "ship",
    tone: "neutral",
  },
  {
    id: "trip-terdampak",
    label: "Trip Terdampak",
    value: 3,
    caption: "Melewati batas Kapal",
    icon: "alert",
    tone: "danger",
  },
  {
    id: "peserta-terdampak",
    label: "Peserta terdampak",
    value: 32,
    caption: "Di 3 Trip aktif",
    icon: "users",
    tone: "info",
  },
  {
    id: "perlu-keputusan",
    label: "Perlu keputusan",
    value: 1,
    caption: "Menunggu Owner",
    icon: "approval",
    tone: "warning",
  },
];

export const RECENT_CASES: CaseItem[] = [
  {
    id: "KAS-042",
    title: "Gangguan Pelayaran Sabang",
    tripCount: 3,
    dateLabel: "21 Des",
    statusLabel: "Menunggu persetujuan",
    statusTone: "warning",
    icon: "storm",
  },
  {
    id: "KAS-041",
    title: "Maklumat Pelabuhan Balohan",
    tripCount: 1,
    dateLabel: "19 Des",
    statusLabel: "Menunggu jawaban",
    statusTone: "info",
    icon: "document",
  },
  {
    id: "KAS-040",
    title: "Gelombang Tinggi Perairan Sabang",
    tripCount: 2,
    dateLabel: "15 Des",
    statusLabel: "Selesai",
    statusTone: "success",
    icon: "waves",
  },
];

export const AGENT_ACTIVITIES: ActivityItem[] = [
  {
    id: "act-1",
    title: "Mencari Rute alternatif",
    detail: "Rute Iboih tersedia untuk Diving Rondo",
    time: "08.03",
  },
  {
    id: "act-2",
    title: "Menghitung Simulasi Kas",
    detail: "Tiga skenario untuk setiap Opsi Trip",
    time: "08.04",
  },
  {
    id: "act-3",
    title: "Menyusun draf pesan Outbox",
    detail: "32 Peserta siap dikabari lewat WhatsApp",
    time: "08.05",
  },
];
