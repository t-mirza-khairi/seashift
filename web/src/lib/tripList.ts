import { getCaseDetail, listCases, type CaseStatus } from "./api/cases";
import { listParticipants } from "./api/master";

export type ActiveCase = { id: string; status: CaseStatus };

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

const tripDate = new Intl.DateTimeFormat("id-ID", {
  timeZone: "Asia/Jakarta",
  weekday: "short",
  day: "numeric",
  month: "short",
  year: "numeric",
});

const longTripDate = new Intl.DateTimeFormat("id-ID", { timeZone: "Asia/Jakarta", dateStyle: "full" });

const tripTime = new Intl.DateTimeFormat("id-ID", {
  timeZone: "Asia/Jakarta",
  hour: "2-digit",
  minute: "2-digit",
  hour12: false,
});

/** "Kam, 31 Des 2026" */
export function formatTripDate(iso: string): string {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return "—";
  return tripDate.format(ms).replace(/[\u00A0\u202F]/g, " ");
}

/** "08.00 WIB" */
export function formatTripTime(iso: string): string {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return "—";
  return `${tripTime.format(ms).replace(/[\u00A0\u202F]/g, " ").replace(":", ".")} WIB`;
}

/** Cocokkan kata kunci dengan nama Rute dan Kapal, atau dengan waktu berangkat ("31 Des", "kamis 31"). */
export function matchesTripSearch(query: string, names: string[], departureAt: string): boolean {
  const normalize = (text: string) => text.toLowerCase().replace(/[\s,]+/g, " ").trim();
  const q = normalize(query);
  if (!q || names.some((name) => normalize(name).includes(q))) return true;
  const ms = Date.parse(departureAt);
  if (Number.isNaN(ms)) return false;
  // Harus di awal kata, supaya "1 Des" tidak ikut menampilkan 31 Des.
  return [formatTripDate(departureAt), longTripDate.format(ms), formatTripTime(departureAt)].some((text) =>
    ` ${normalize(text)}`.includes(` ${q}`),
  );
}
