import { getCaseDetail, listCases, type CaseStatus } from "./api/cases";
import { listParticipants } from "./api/master";
import { formatTripDate, formatWib } from "./format";

export type ActiveCase = { id: string; status: CaseStatus };

/** Status Kasus yang membuat server menolak perubahan Trip (selaras dengan `case_locks_trip` di API). */
export function caseLocksTrip(status: CaseStatus): boolean {
  switch (status) {
    case "draft":
    case "submitted":
    case "rejected":
    case "approved":
    case "awaiting_responses":
      return true;
    case "needs_manual_handling":
    case "done":
      return false;
  }
}

/** Kasus aktif per ID Trip. `incomplete` berarti ada detail Kasus yang gagal dimuat. */
export async function loadActiveCases(
  signal?: AbortSignal,
): Promise<{ byTrip: Record<string, ActiveCase>; incomplete: boolean }> {
  const { data, source } = await listCases(signal);
  const byTrip: Record<string, ActiveCase> = {};
  let incomplete = false;
  if (source === "mock") return { byTrip, incomplete };

  await Promise.all(
    data
      .filter((item) => item.status !== "done" && item.trip_count > 0)
      .map(async ({ id, status }) => {
        const detail = await getCaseDetail(id, signal).catch(() => null);
        if (!detail) incomplete = true;
        for (const trip of detail?.data.trips ?? []) byTrip[trip.trip_id] = { id, status };
      }),
  );
  return { byTrip, incomplete };
}

/** Jumlah Peserta per ID Trip. Trip yang gagal dimuat tidak punya entri, supaya tidak terbaca nol. */
export async function loadParticipantCounts(
  tripIds: string[],
  signal?: AbortSignal,
): Promise<Record<string, number>> {
  const counts: Record<string, number> = {};
  await Promise.all(
    tripIds.map(async (id) => {
      const list = await listParticipants(id, signal).catch(() => null);
      if (list) counts[id] = list.length;
    }),
  );
  return counts;
}

// Bukan dateStyle "full", karena itu menulis "05 Agustus", sehingga "5 Agustus" tidak ditemukan.
const longTripDate = new Intl.DateTimeFormat("id-ID", {
  timeZone: "Asia/Jakarta",
  weekday: "long",
  day: "numeric",
  month: "long",
  year: "numeric",
});

/** Cocokkan kata kunci dengan nama Rute dan Kapal, atau dengan waktu berangkat ("31 Des", "kamis 31"). */
export function matchesTripSearch(query: string, names: string[], departureAt: string): boolean {
  const normalize = (text: string) => text.toLowerCase().replace(/[\s,]+/g, " ").trim();
  const q = normalize(query);
  if (!q || names.some((name) => normalize(name).includes(q))) return true;
  const ms = Date.parse(departureAt);
  if (Number.isNaN(ms)) return false;
  // Harus di awal kata, supaya "1 Des" tidak ikut menampilkan 31 Des.
  return [formatTripDate(departureAt), longTripDate.format(ms), formatWib(departureAt)].some((text) =>
    ` ${normalize(text)}`.includes(` ${q}`),
  );
}

/** True jika waktu berangkat Trip sudah lewat dari waktu saat ini. */
export function isTripCompleted(departureAt: string, nowMs: number = Date.now()): boolean {
  const ms = Date.parse(departureAt);
  return !Number.isNaN(ms) && ms < nowMs;
}

/**
 * Urutkan Trip untuk tampilan jadwal:
 * 1. Hari ini & hari selanjutnya (belum selesai) paling atas, urut paling dekat dulu.
 * 2. Trip yang sudah selesai diletakkan paling bawah, urut dari yang paling baru selesai.
 */
export function sortTripsForSchedule<T extends { departure_at: string }>(
  list: readonly T[],
  nowMs: number = Date.now(),
): T[] {
  return [...list].sort((a, b) => {
    const msA = Date.parse(a.departure_at);
    const msB = Date.parse(b.departure_at);
    const validA = !Number.isNaN(msA);
    const validB = !Number.isNaN(msB);
    if (validA !== validB) return validA ? -1 : 1;
    if (!validA) return 0;

    const pastA = msA < nowMs;
    const pastB = msB < nowMs;
    if (pastA !== pastB) return pastA ? 1 : -1;
    return pastA ? msB - msA : msA - msB;
  });
}
