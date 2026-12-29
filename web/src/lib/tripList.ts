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
