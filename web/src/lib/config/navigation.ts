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
  profil: home + "/profil",
};

export const dashboard: NavItem = { id: "dashboard", label: "Dashboard", icon: "dashboard" };
export const settings: NavItem = { id: "pengaturan", label: "Pengaturan", icon: "settings" };
/** Dibuka dari menu profil di topbar, tidak tampil di sidebar. */
export const profile: NavItem = { id: "profil", label: "Profil", icon: "users" };

export type NavBadges = {
  cases?: number;
  approvals?: number;
  outbox?: number;
};

// Salin item yang perlu dilengkapi agar konfigurasi asli tetap utuh; badge hanya dari data asli.
export function navigation(role: UserRole, badges: NavBadges = {}) {
  return SIDEBAR_GROUPS.map(group => ({
    ...group,
    items: group.items.map((item): NavItem => {
      if (item.id === "pusat-ai") {
        return { ...item, badge: badges.cases && badges.cases > 0 ? badges.cases : undefined };
      }
      if (item.id === "persetujuan") {
        return {
          ...item,
          label: role === "admin_ops" ? "Status pengajuan" : item.label,
          badge: badges.approvals && badges.approvals > 0 ? badges.approvals : undefined,
        };
      }
      if (item.id === "outbox") {
        return { ...item, badge: badges.outbox && badges.outbox > 0 ? badges.outbox : undefined };
      }
      if (item.id === "kelola-trip") {
        return { ...item, children: [...(item.children ?? []), { id: "jadwal", label: "Jadwal" }] };
      }
      return { ...item, badge: undefined };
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
