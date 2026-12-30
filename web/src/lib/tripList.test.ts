import { beforeEach, expect, it, vi } from "vitest";
import { ApiError } from "./api/client";
import type { CaseStatus } from "./api/cases";
import { formatTripDate, formatTripTime } from "./format";
import {
  caseLocksTrip,
  isTripCompleted,
  loadActiveCases,
  loadParticipantCounts,
  matchesTripSearch,
  sortTripsForSchedule,
} from "./tripList";

const { responses } = vi.hoisted(() => ({ responses: {} as Record<string, unknown> }));

vi.mock("./api/client", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./api/client")>()),
  apiRequest: async (path: string) => {
    const response = responses[path];
    if (response instanceof Error) throw response;
    return response;
  },
}));

const summary = (id: string, status: string, trip_count = 1) => ({ id, status, trip_count });
const detail = (...tripIds: string[]) => ({ trips: tripIds.map((trip_id) => ({ trip_id })) });

beforeEach(() => {
  for (const path of Object.keys(responses)) delete responses[path];
});

it("memetakan setiap Trip ke Kasus aktifnya dan melewati Kasus selesai", async () => {
  responses["/api/cases"] = [summary("k1", "draft", 2), summary("k2", "done")];
  responses["/api/cases/k1"] = detail("t1", "t2");
  responses["/api/cases/k2"] = detail("t3");

  expect(await loadActiveCases()).toEqual({
    byTrip: { t1: { id: "k1", status: "draft" }, t2: { id: "k1", status: "draft" } },
    incomplete: false,
  });
});

it("tetap menampilkan Kasus lain saat satu detail Kasus gagal dimuat", async () => {
  responses["/api/cases"] = [summary("k1", "draft"), summary("k2", "rejected")];
  responses["/api/cases/k1"] = new ApiError(500, "internal", "gagal");
  responses["/api/cases/k2"] = detail("t2");

  expect(await loadActiveCases()).toEqual({ byTrip: { t2: { id: "k2", status: "rejected" } }, incomplete: true });
});

it("tidak memakai Kasus contoh saat endpoint Kasus belum ada", async () => {
  responses["/api/cases"] = new ApiError(404, "request_failed", "tidak ada");

  expect(await loadActiveCases()).toEqual({ byTrip: {}, incomplete: false });
});

it("membedakan nol Peserta dari jumlah yang gagal dimuat", async () => {
  responses["/api/trips/t1/participants"] = [{ id: "p1" }, { id: "p2" }];
  responses["/api/trips/t2/participants"] = [];
  responses["/api/trips/t3/participants"] = new ApiError(500, "internal", "gagal");

  expect(await loadParticipantCounts(["t1", "t2", "t3"])).toEqual({ t1: 2, t2: 0 });
});

it("menulis waktu berangkat dalam WIB dan menahan tanggal rusak", () => {
  expect(formatTripDate("2026-12-31T01:00:00Z")).toBe("Kam, 31 Des 2026");
  expect(formatTripTime("2026-12-31T01:00:00Z")).toBe("08.00 WIB");
  expect(formatTripDate("rusak")).toBe("—");
});

it.each([
  ["", true],
  ["iboih", true],
  ["31 Des", true],
  ["31 desember 2026", true],
  ["31 des 2026", true],
  ["kamis 31", true],
  ["Kam, 31 Des", true],
  ["08.00", true],
  ["31 Des, 08.00 WIB", true],
  // Awal kata, supaya "1 Des" tidak ikut menampilkan 31 Des.
  ["1 Des", false],
  ["30 Des", false],
])("mencari Trip dengan %j", (query, expected) => {
  expect(matchesTripSearch(query, ["Pantai Iboih", "KM Iboih Ceria"], "2026-12-31T01:00:00Z")).toBe(expected);
});

it.each(["5 Agustus", "5 Agu", "kamis, 5 agustus 2027"])("menemukan tanggal satu angka lewat %j", (query) => {
  expect(matchesTripSearch(query, [], "2027-08-05T01:00:00Z")).toBe(true);
});

it.each<[CaseStatus, boolean]>([
  ["draft", true],
  ["submitted", true],
  ["rejected", true],
  ["approved", true],
  ["awaiting_responses", true],
  ["needs_manual_handling", false],
  ["done", false],
])("mengunci perubahan Trip pada status Kasus %s => %s", (status, expected) => {
  expect(caseLocksTrip(status)).toBe(expected);
});

it("mengurutkan Trip hari ini lebih dulu, lalu hari selanjutnya, dan Trip selesai paling bawah", () => {
  const nowMs = Date.parse("2026-12-30T09:00:00+07:00");
  const sample = [
    { id: "kemarin", departure_at: "2026-12-29T08:00:00+07:00" },
    { id: "besok", departure_at: "2026-12-31T07:00:00+07:00" },
    { id: "hari-ini-sore", departure_at: "2026-12-30T15:00:00+07:00" },
    { id: "hari-ini-pagi-lewat", departure_at: "2026-12-30T07:00:00+07:00" },
    { id: "hari-ini-siang", departure_at: "2026-12-30T11:00:00+07:00" },
    { id: "lusa", departure_at: "2027-01-01T08:00:00+07:00" },
  ];

  expect(isTripCompleted(sample[3].departure_at, nowMs)).toBe(true);
  expect(isTripCompleted(sample[4].departure_at, nowMs)).toBe(false);
  expect(sortTripsForSchedule(sample, nowMs).map((t) => t.id)).toEqual([
    "hari-ini-siang",
    "hari-ini-sore",
    "besok",
    "lusa",
    "hari-ini-pagi-lewat",
    "kemarin",
  ]);
});
