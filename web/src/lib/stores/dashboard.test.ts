import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LatestWeatherResponse } from "../api/weather";
import { createDashboardResource } from "./dashboard.svelte";

const { responses } = vi.hoisted(() => ({ responses: {} as Record<string, unknown> }));

vi.mock("../api/client", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../api/client")>()),
  apiRequest: async (path: string) => responses[path] ?? [],
}));

const NOW = Date.parse("2027-01-07T00:00:00Z");
const HOUR = 60 * 60 * 1000;

const weather: LatestWeatherResponse = {
  fetched_at: "2027-01-07T00:00:00Z",
  stale: false,
  warnings: [{ sea_area_name: "Perairan Sabang Banda Aceh", category: "sedang", wave_max_m: 2.5 }],
};

async function isAffected(msFromNow: number, maxWaveM = 1.25) {
  responses["/api/vessels"] = [
    { id: "v1", name: "KM Uji", vessel_type: "open_deck", capacity: 20, max_wave_m: maxWaveM },
  ];
  responses["/api/destinations"] = [{ id: "d1", name: "Pulau Rubiah", sea_area_code: "P.A.04" }];
  responses["/api/routes"] = [
    { id: "r1", name: "Snorkeling Rubiah", destination_ids: ["d1"], extra_cost: 0 },
  ];
  responses["/api/trips"] = [
    {
      id: "t1",
      route_id: "r1",
      vessel_id: "v1",
      departure_at: new Date(NOW + msFromNow).toISOString(),
      status: "scheduled",
      vendor_costs: [],
    },
  ];
  const dashboard = createDashboardResource();
  await dashboard.load();
  const rows = dashboard.buildTripRows(weather);
  expect(rows).toHaveLength(1);
  return rows[0].affected;
}

describe("label Terdampak pada buildTripRows", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it.each([
    ["sudah berangkat", -1, false],
    ["berangkat sekarang", 0, true],
    ["tepat 72 jam lagi", 72 * HOUR, true],
    ["lewat 72 jam", 72 * HOUR + 1, false],
  ])("Trip %s", async (_label, msFromNow, expected) => {
    expect(await isAffected(msFromNow)).toBe(expected);
  });

  it("Kapal yang tahan gelombang tidak terdampak walau dalam 72 jam", async () => {
    expect(await isAffected(24 * HOUR, 2.5)).toBe(false);
  });
});

it("menyertakan Trip batal hanya bila diminta, tanpa label Terdampak", async () => {
  await isAffected(HOUR);
  const [trip] = responses["/api/trips"] as { status: string; departure_at: string }[];
  trip.status = "cancelled";
  trip.departure_at = new Date(Date.now() + HOUR).toISOString();
  const dashboard = createDashboardResource();
  await dashboard.load();

  expect(dashboard.buildTripRows(weather)).toEqual([]);
  expect(dashboard.buildTripRows(weather, true)).toMatchObject([{ id: "t1", affected: false }]);
});
