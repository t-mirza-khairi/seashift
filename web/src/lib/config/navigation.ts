import { SIDEBAR_GROUPS, type NavItem } from "../../components/dashboard/dashboardData";
import type { UserRole } from "../api/auth";

export const home = "/dashboard";
export const routes: Record<string, string> = {
  dashboard: home,
  "pusat-ai": home + "/kasus",
  persetujuan: home + "/persetujuan",
  "daftar-trip": home + "/trip",
  "daftar-peserta": home + "/peserta",
  jadwal: home + "/jadwal",
  kapal: home + "/kapal",
  rute: home + "/rute",
  destinasi: home + "/destinasi",
  "cuaca-maklumat": home + "/cuaca",
  outbox: home + "/outbox",
  "kewajiban-refund": home + "/refund",
  voucher: home + "/voucher",
  pengaturan: home + "/pengaturan",
};

export const dashboard: NavItem = { id: "dashboard", label: "Dashboard", icon: "dashboard" };
export const settings: NavItem = { id: "pengaturan", label: "Pengaturan", icon: "settings" };

// Salin item yang perlu dilengkapi agar konfigurasi asli tetap utuh.
export function navigation(role: UserRole) {
  return SIDEBAR_GROUPS.map(group => ({
    ...group,
    items: group.items.map((item): NavItem => {
      if (item.id === "kelola-trip") {
        return { ...item, children: [...(item.children ?? []), { id: "jadwal", label: "Jadwal" }] };
      }
      if (item.id === "persetujuan" && role === "admin_ops") {
        return { ...item, label: "Status pengajuan", badge: undefined };
      }
      return item;
    }),
  }));
}

export function activeRoute(path: string) {
  if (path.startsWith(routes["pusat-ai"] + "/")) return "pusat-ai";
  if (path.startsWith(routes["daftar-trip"] + "/")) return "daftar-trip";
  return Object.keys(routes).find(id => routes[id] === path) ?? "";
}

// Pertahankan perilaku bawaan tautan untuk Ctrl+klik dan tab baru.
export function follow(event: MouseEvent, navigate: (path: string) => void) {
  if (event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  navigate((event.currentTarget as HTMLAnchorElement).pathname);
}
