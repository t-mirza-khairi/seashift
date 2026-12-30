import type { CaseStatus, TriggerKind, TripOptionKind } from "./types/cases";
import { routes } from "./config/navigation";
import type { BadgeGlyph } from "../components/ui/Badge.svelte";

type Tone = "neutral" | "info" | "success" | "warning" | "danger";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** ID Kasus dari backend selalu UUID; ID contoh (KAS-042, demo-…) tidak boleh dikirim ke API. */
export function isUuid(id: string): boolean {
  return UUID.test(id);
}

/** Kode ringkas Kasus untuk tampilan dan pencarian, konsisten di semua layar. */
export function caseCode(id: string): string {
  const clean = id.trim();
  if (/^KAS-/i.test(clean)) {
    const suffix = clean.slice(4);
    return suffix ? `KAS-${suffix.toUpperCase()}` : "KAS-—";
  }
  return clean ? `KAS-${clean.slice(-4).toUpperCase()}` : "KAS-—";
}

const STATUS: Record<CaseStatus, { label: string; tone: Tone }> = {
  draft: { label: "Draf", tone: "neutral" },
  submitted: { label: "Diajukan", tone: "warning" },
  approved: { label: "Disetujui", tone: "info" },
  awaiting_responses: { label: "Menunggu Jawaban", tone: "info" },
  done: { label: "Selesai", tone: "success" },
  rejected: { label: "Ditolak", tone: "neutral" },
  needs_manual_handling: { label: "Perlu Penanganan Manual", tone: "danger" },
};

export function caseStatusLabel(status: CaseStatus): string {
  return STATUS[status].label;
}

export function caseStatusTone(status: CaseStatus): Tone {
  return STATUS[status].tone;
}

// Isi lingkaran bertambah mengikuti siklus hidup Kasus; dua status akhir yang tidak normal punya bentuk sendiri.
const GLYPH: Record<CaseStatus, BadgeGlyph> = {
  draft: "draft",
  submitted: "quarter",
  approved: "half",
  awaiting_responses: "three-quarter",
  done: "done",
  rejected: "rejected",
  needs_manual_handling: "alert",
};

export function caseStatusGlyph(status: CaseStatus): BadgeGlyph {
  return GLYPH[status];
}

const OPTION_KIND: Record<TripOptionKind, string> = {
  postpone: "Tunda",
  swap_vessel: "Ganti Kapal",
  reroute: "Alih Rute",
  cancel: "Batal",
};

export function tripOptionKindLabel(kind: TripOptionKind): string {
  return OPTION_KIND[kind];
}

const TRIGGER: Record<TriggerKind, string> = {
  bmkg_warning: "Peringatan Gelombang BMKG",
  sailing_notice: "Maklumat Pelayaran",
  storm_simulation: "Simulasi Badai",
};

export function triggerKindLabel(kind: TriggerKind): string {
  return TRIGGER[kind];
}

/** Ringkas nama Trip aktif untuk satu baris daftar Kasus; tampilkan maksimal dua nama lalu +N Trip. */
export function summarizeCaseTrips(
  tripNames: readonly string[] | undefined,
  tripCount: number,
): string {
  const names = (tripNames ?? []).map((name) => name.trim()).filter(Boolean);
  if (names.length === 0) {
    return tripCount > 0 ? `${tripCount} Trip` : "Belum ada Trip aktif";
  }
  const shown = names.slice(0, 2);
  const remaining = Math.max(names.length, tripCount) - shown.length;
  return remaining > 0 ? `${shown.join(", ")}, +${remaining} Trip` : shown.join(", ");
}

const CASE_PREFIX = routes["pusat-ai"] + "/";

/** ID Kasus dari path /dashboard/kasus/{id}; URL rusak dikembalikan apa adanya, bukan error. */
export function caseIdFromPath(path: string): string | null {
  if (!path.startsWith(CASE_PREFIX)) return null;
  const raw = path.slice(CASE_PREFIX.length);
  try {
    return decodeURIComponent(raw);
  } catch {
    return raw;
  }
}
