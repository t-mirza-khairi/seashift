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

export const SIDEBAR_GROUPS: NavGroup[] = [
  {
    label: "Pemulihan AI",
    items: [
      { id: "pusat-ai", label: "Kasus", icon: "agent", badge: 2 },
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
