import { ApiError } from "./api/client";
import type { CaseStatus } from "./api/cases";
import { formatRupiah } from "./format";

/** Kartu Hasil Kasus hanya berarti setelah Kasus disetujui dan tautan terkirim. */
export function isOutcomeVisible(status: CaseStatus): boolean {
  return status === "awaiting_responses" || status === "done";
}

/**
 * Lama dari Kasus dibuka sampai disetujui, dalam dua satuan terbesar.
 * Hanya durasi terukur; tidak dibandingkan dengan proses manual.
 */
export function formatDecisionDuration(openedAt: string, approvedAt: string): string {
  const ms = new Date(approvedAt).getTime() - new Date(openedAt).getTime();
  if (!Number.isFinite(ms) || ms < 0) return "—";
  const totalMinutes = Math.floor(ms / 60_000);
  if (totalMinutes < 1) return "kurang dari 1 menit";

  const days = Math.floor(totalMinutes / 1440);
  const hours = Math.floor((totalMinutes % 1440) / 60);
  const minutes = totalMinutes % 60;
  const parts: Array<[number, string]> =
    days > 0
      ? [[days, "hari"], [hours, "jam"]]
      : hours > 0
        ? [[hours, "jam"], [minutes, "menit"]]
        : [[minutes, "menit"]];
  return parts
    .filter(([value]) => value > 0)
    .map(([value, unit]) => `${value} ${unit}`)
    .join(" ");
}

export type MoneyDifference = {
  direction: "above" | "below" | "equal";
  text: string;
};

/** Selisih uang keluar nyata terhadap perkiraan campuran, tanpa klaim penghematan. */
export function describeMoneyDifference(actual: number, simulated: number): MoneyDifference {
  const diff = actual - simulated;
  if (diff === 0) return { direction: "equal", text: "Sama dengan perkiraan campuran" };
  const amount = formatRupiah(Math.abs(diff));
  return diff > 0
    ? { direction: "above", text: `${amount} di atas perkiraan campuran` }
    : { direction: "below", text: `${amount} di bawah perkiraan campuran` };
}

export function outcomeErrorMessage(error: unknown): string {
  if (!(error instanceof ApiError)) return "Hasil Kasus gagal dimuat.";
  if (error.code === "not_found") return "Hasil Kasus tidak ditemukan untuk Operator ini.";
  if (error.code === "not_approved") return "Hasil tersedia setelah Kasus disetujui Owner.";
  // Rute belum ada di server: 404/405/501 tanpa kode error dari backend.
  if ([404, 405, 501].includes(error.status)) {
    return "Hasil Kasus belum tersedia di server. Tunggu pembaruan backend.";
  }
  return error.message || "Hasil Kasus gagal dimuat.";
}
